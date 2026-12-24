//! What: This file is responsible for the merge of an entry of another device with the changes that this
//! device did not send yet. It writes the rows of the entry, and keeps the changes of this device on top.
//! Why: only the device whose entry lost the number merges. It takes the entry, merges its unsent changes on
//! top, and sends the result as its next entry. The other devices copy it, thus the merge does not need to
//! give the same result from both sides. No change of either device may get lost.
//! How: a device with no unsent change that `meets` the rows only writes them. Else the merge reads all its
//! unsent changes, each with its agreed version, and compares them with the rows that came. `columns` merges
//! a row that both changed. `whole` brings back a row that one device removed and the other changed, with all
//! its parts. `pages` merges the text of a page whose blocks both changed. Then `rows::apply` writes the rows
//! of the entry, which become the agreed versions, and the merged values go on top as changes of this device.
//! They wait for the next send. `tree` puts back a move that makes a loop. `conflicts` keeps the changes that
//! met, for the list in the app. All of it is one transaction with the entry.

mod columns;
mod meets;
mod pages;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod removal_tests;
#[cfg(test)]
mod shown_tests;
#[cfg(test)]
mod tests;
mod tree;
mod whole;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    mem,
};

use rusqlite::{Connection, types::Value};
use uuid::Uuid;

use self::{
    columns::is_edit,
    pages::{PageMerge, Sides, page_of},
    whole::table,
};
use crate::{
    Result,
    pages::service::now,
    sync::{
        conflicts::{self, Met, Note},
        rows::{Change, Row, all_unsent, any_unsent, apply, column, mark_agreed, put},
        tables::TABLES,
    },
};

/// A row of a table that syncs: the name of the table, and the key.
type Key = (&'static str, String);

/// Writes `rows` of another device, each changed at its time of `times` in the clock of the storage, and
/// merges the unsent changes of this device on top. `ahead` is the time of the storage less the time of
/// this device, in milliseconds. The caller has the transaction.
pub(super) fn write(db: &Connection, rows: &[Row], times: &[i64], ahead: i64) -> Result<()> {
    // Most entries meet no change of this device, also on a device with many offline changes.
    if !any_unsent(db)? || !meets::meets(db, rows)? {
        return Ok(apply(db, rows)?);
    }
    let mine: HashMap<Key, Change> = all_unsent(db)?
        .into_iter()
        .map(|change| ((change.row.table.name, change.row.key.clone()), change))
        .collect();
    let merge = Merge {
        db,
        rows,
        times,
        ahead,
        mine,
    };
    merge.run()
}

/// The state of one merge.
struct Merge<'a> {
    db: &'a Connection,
    rows: &'a [Row],
    times: &'a [i64],
    ahead: i64,
    /// The unsent changes of this device.
    mine: HashMap<Key, Change>,
}

/// The rows of one entry that meet a change of this device, as `Merge::meet` sorts them.
#[derive(Default)]
struct Meeting {
    /// The rows of the entry that this device does not write, because its removal stays.
    skip: HashSet<Key>,
    /// The merged rows that go on top of the rows of the entry.
    merged: Vec<Row>,
    /// The time of the newest change of each merged row, in the clock of the storage.
    times: Vec<i64>,
    /// The rows that the other device removed and this device changed.
    back: Vec<Key>,
    /// The rows that this device removed and the other device changed.
    restore: Vec<Key>,
}

impl Merge<'_> {
    fn run(self) -> Result<()> {
        let now = now();
        let mut notes = Vec::new();
        let mut met = self.meet(&mut notes)?;
        let (removed, written): (Vec<&Row>, Vec<&Row>) =
            self.rows.iter().partition(|row| row.values.is_none());
        let keys = |rows: Vec<&Row>| -> HashSet<Key> {
            rows.into_iter()
                .map(|row| (row.table.name, row.key.clone()))
                .collect()
        };
        let (removed_there, written) = (keys(removed), keys(written));
        let sides = (&removed_there, &written);
        let back = whole::from_mine(self.db, &self.mine, sides, mem::take(&mut met.back))?;
        let restore = whole::from_theirs(
            &self.mine,
            self.rows,
            &met.skip,
            mem::take(&mut met.restore),
        );
        let (back_keys, restore_keys) = (back.keys(), restore.keys());
        met.skip.retain(|key| !restore_keys.contains(key));
        for key in back.needed.iter().chain(&restore.needed) {
            notes.push(self.note(Met::CameBack, key, None)?);
        }
        // A row that comes back from this device is not removed, thus its history and the other data that
        // stays on this device stay. The other devices get it as a new row. The rows of an entry are in the
        // order of `TABLES`, thus a row that `keeps` keeps can keep its own parts, such as the choices of a
        // field.
        let any_new = self.mine.values().any(is_new);
        let mut kept = HashSet::new();
        for row in self.rows.iter().filter(|row| row.values.is_none()) {
            let key = (row.table.name, row.key.clone());
            if back_keys.contains(&key) {
                met.skip.insert(key);
            } else if any_new && self.keeps(&key, &kept)? {
                kept.insert(key.clone());
                met.skip.insert(key);
            }
        }
        for key in &back.moved_out {
            notes.push(self.note(Met::MovedOut, key, None)?);
        }

        let (theirs_pages, mine_pages) = self.pages_of_blocks()?;
        notes.extend(self.trashed(&theirs_pages, &mine_pages)?);
        let mut merges: Vec<PageMerge> = Vec::new();
        for (page, theirs) in &theirs_pages {
            let Some(mine) = mine_pages.get(page) else {
                continue;
            };
            // The rows that stay on this device are not part of the text of the other device.
            let theirs: Vec<&Row> = theirs
                .iter()
                .copied()
                .filter(|row| !met.skip.contains(&(row.table.name, row.key.clone())))
                .collect();
            if theirs.is_empty() {
                continue;
            }
            let key = ("page", page.clone());
            let gone = removed_there.contains(&key)
                || back_keys.contains(&key)
                || restore_keys.contains(&key);
            let local = self.local(&key)?;
            if gone || local.is_none() {
                continue;
            }
            let titles = [self.title(local), self.their_title(page)?];
            let sides = Sides {
                page,
                mine,
                theirs: &theirs,
                titles,
            };
            merges.push(pages::prepare(self.db, sides)?);
        }

        let extra: Vec<Row> = restore
            .rows
            .into_iter()
            .filter(|row| {
                let key = (row.table.name, row.key.clone());
                !removed_there.contains(&key) && !written.contains(&key)
            })
            .collect();
        if met.skip.is_empty() && extra.is_empty() {
            apply(self.db, self.rows)?;
        } else {
            let (skipped, mut list): (Vec<Row>, Vec<Row>) = self
                .rows
                .iter()
                .cloned()
                .partition(|row| met.skip.contains(&(row.table.name, row.key.clone())));
            list.extend(extra);
            apply(self.db, &list)?;
            mark_agreed(self.db, &skipped)?;
        }
        put(self.db, &met.merged)?;
        // The rows that come back are there, but a removal of a row that they refer to can take one with it.
        let mut back_rows = Vec::new();
        for row in back.rows {
            if self.local(&(row.table.name, row.key.clone()))?.is_none() {
                back_rows.push(row);
            }
        }
        let order = |row: &Row| TABLES.iter().position(|table| table.name == row.table.name);
        back_rows.sort_by_key(order);
        put(self.db, &back_rows)?;

        let mut pages_now: Vec<String> = written
            .iter()
            .chain(&back_keys)
            .chain(&restore_keys)
            .filter(|key| key.0 == "page")
            .map(|key| key.1.clone())
            .collect();
        pages_now.sort();
        pages_now.dedup();
        for key in tree::move_out(self.db, &pages_now)? {
            notes.push(self.note(Met::MovedOut, &("page", key), None)?);
        }
        for merge in &merges {
            notes.extend(pages::finish(self.db, merge, now)?);
        }
        let mut changed_at = self
            .db
            .prepare_cached("UPDATE sync_row SET changed_at = ?3 WHERE kind = ?1 AND key = ?2")?;
        for (row, time) in met.merged.iter().zip(&met.times) {
            changed_at.execute((row.table.name, &row.key, time - self.ahead))?;
        }
        let moved = self.moved(&back_keys);
        for key in tree::break_loops(self.db, &moved)? {
            notes.push(self.note(Met::MovedBack, &("page", key), None)?);
        }
        conflicts::keep(self.db, &notes, now + self.ahead)?;
        Ok(())
    }

    /// Sorts the rows of the entry that meet a change of this device. A block meets in the merge of its page.
    fn meet(&self, notes: &mut Vec<Note>) -> rusqlite::Result<Meeting> {
        let mut met = Meeting::default();
        for (index, row) in self.rows.iter().enumerate() {
            let key = (row.table.name, row.key.clone());
            let Some(change) = self.mine.get(&key) else {
                continue;
            };
            if change.row.values == row.values || row.table.name == "block" {
                continue;
            }
            let (table, agreed) = (row.table, change.agreed.as_deref());
            match (&row.values, &change.row.values) {
                (Some(theirs), Some(own)) => {
                    // A row that sync marked at its start has no time of change, and loses. A row of a
                    // copy has the time 0, thus an edit after the start wins over it.
                    let my_time = match change.at {
                        0 => i64::MIN,
                        at => at + self.ahead,
                    };
                    let their_time = self.times[index];
                    let merged = columns::merge(table, agreed, own, theirs, my_time > their_time);
                    let page = note_page(&key, Some(own));
                    for (name, other) in merged.lost {
                        notes.push(Note {
                            met: Met::Newest,
                            page,
                            table: table.name,
                            key: key.1.clone(),
                            column: Some(name),
                            other: Some(other),
                            version: None,
                        });
                    }
                    if merged.values != *theirs {
                        let row = Row {
                            values: Some(merged.values),
                            ..row.clone()
                        };
                        met.merged.push(row);
                        met.times.push(my_time.max(their_time));
                    }
                }
                (None, Some(own)) if is_edit(table, agreed, own) => {
                    notes.push(self.note(Met::CameBack, &key, Some(own))?);
                    met.back.push(key);
                }
                (Some(theirs), None) if is_edit(table, agreed, theirs) => {
                    notes.push(self.note(Met::CameBack, &key, Some(theirs))?);
                    met.restore.push(key);
                }
                (Some(_), None) => {
                    met.skip.insert(key);
                }
                _ => {}
            }
        }
        Ok(met)
    }

    /// The rows of the entry and the changes of this device of the blocks of each page, by the key of the
    /// page. A change of this device counts in its page now and in its agreed page.
    #[expect(clippy::type_complexity, reason = "two maps of one kind")]
    fn pages_of_blocks(
        &self,
    ) -> rusqlite::Result<(BTreeMap<String, Vec<&Row>>, BTreeMap<String, Vec<&Change>>)> {
        let mut theirs: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
        let mut mine: BTreeMap<String, Vec<&Change>> = BTreeMap::new();
        for change in self
            .mine
            .values()
            .filter(|change| change.row.table.name == "block")
        {
            let pages = [change.row.values.as_deref(), change.agreed.as_deref()];
            let mut pages: Vec<String> = pages.into_iter().flatten().filter_map(page_of).collect();
            pages.dedup();
            for page in pages {
                mine.entry(page).or_default().push(change);
            }
        }
        for row in self.rows.iter().filter(|row| row.table.name == "block") {
            // A removal is in the page that this device knows.
            let page = match row.values.as_deref() {
                Some(values) => page_of(values),
                None => match self.mine.get(&(row.table.name, row.key.clone())) {
                    Some(own) => own.agreed.as_deref().and_then(page_of),
                    None => self
                        .local(&("block", row.key.clone()))?
                        .as_deref()
                        .and_then(page_of),
                },
            };
            if let Some(page) = page {
                theirs.entry(page).or_default().push(row);
            }
        }
        Ok((theirs, mine))
    }

    /// Keeps a note for each page that one device moved to the Trash and the other device changed.
    fn trashed(
        &self,
        theirs_pages: &BTreeMap<String, Vec<&Row>>,
        mine_pages: &BTreeMap<String, Vec<&Change>>,
    ) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        let page_table = table("page");
        let trashed_at = column(page_table, "trashed_at");
        let is_trash = |old: &[Value], new: &[Value]| {
            old[trashed_at] == Value::Null && new[trashed_at] != Value::Null
        };
        let mut keys: Vec<&String> = theirs_pages.keys().chain(mine_pages.keys()).collect();
        let page_rows = self.rows.iter().filter(|row| row.table.name == "page");
        keys.extend(page_rows.clone().map(|row| &row.key));
        keys.sort();
        keys.dedup();
        for page in keys {
            let key = ("page", page.clone());
            let own = self.mine.get(&key);
            // A note needs a change of this device.
            if own.is_none() && !mine_pages.contains_key(page) {
                continue;
            }
            let base = match own {
                Some(own) => own.agreed.clone(),
                None => self.local(&key)?,
            };
            let Some(base) = base else {
                continue;
            };
            let theirs = page_rows
                .clone()
                .find(|row| row.key == *page)
                .and_then(|row| row.values.as_deref());
            let mine = own.and_then(|own| own.row.values.as_deref());
            let edit = |new: Option<&[Value]>, blocks: bool| {
                blocks || new.is_some_and(|new| is_edit(page_table, Some(&base), new))
            };
            let trash = |new: Option<&[Value]>| new.is_some_and(|new| is_trash(&base, new));
            let mine_edit = edit(mine, mine_pages.contains_key(page));
            let theirs_edit = edit(theirs, theirs_pages.contains_key(page));
            if (trash(theirs) && mine_edit) || (trash(mine) && theirs_edit) {
                notes.push(self.note(Met::Trashed, &key, None)?);
            }
        }
        Ok(notes)
    }

    /// The title of the page `page` on the other device.
    fn their_title(&self, page: &str) -> Result<String> {
        let key = ("page", page.to_owned());
        let row = self
            .rows
            .iter()
            .find(|row| row.table.name == "page" && row.key == page);
        let values = match (row.and_then(|row| row.values.clone()), self.mine.get(&key)) {
            (Some(values), _) => Some(values),
            (None, Some(own)) => own.agreed.clone(),
            (None, None) => self.local(&key)?,
        };
        Ok(self.title(values))
    }

    /// The title in the values `values` of a page.
    fn title(&self, values: Option<Vec<Value>>) -> String {
        let title = values.map(|values| values[column(table("page"), "title")].clone());
        match title {
            Some(Value::Text(title)) => title,
            _ => String::new(),
        }
    }

    /// The pages that this device moved, and that can be in a loop now: each moved page with an unsent
    /// change, and the pages that came back from this device.
    fn moved(&self, back: &HashSet<Key>) -> Vec<String> {
        let parent = column(table("page"), "parent_id");
        let mut moved: Vec<String> = self
            .mine
            .values()
            .filter(|change| change.row.table.name == "page")
            .filter(|change| {
                let now = change.row.values.as_deref().map(|values| &values[parent]);
                let agreed = change.agreed.as_deref().map(|values| &values[parent]);
                now.is_some() && now != agreed
            })
            .map(|change| change.row.key.clone())
            .chain(
                back.iter()
                    .filter(|key| key.0 == "page")
                    .map(|key| key.1.clone()),
            )
            .collect();
        moved.sort();
        moved.dedup();
        moved
    }

    /// Whether the removal of the row `key`, which this device did not change, must keep it: a row that it
    /// needs is new on this device, such as a page that came back in an earlier entry, or is in `kept`. The
    /// removal is then of the rest of that page, in a later entry of the same send.
    fn keeps(&self, key: &Key, kept: &HashSet<Key>) -> rusqlite::Result<bool> {
        if self.mine.contains_key(key) {
            return Ok(false);
        }
        let Some(values) = self.local(key)? else {
            return Ok(false);
        };
        let mut up = whole::parents(table(key.0), &key.1, &values);
        Ok(up.any(|(link, parent)| {
            !link.is_tree()
                && (kept.contains(&parent) || self.mine.get(&parent).is_some_and(is_new))
        }))
    }

    /// The values of the row `key` on this device now.
    fn local(&self, key: &Key) -> rusqlite::Result<Option<Vec<Value>>> {
        crate::sync::rows::now(self.db, table(key.0), &key.1)
    }

    /// A note of `met` about the row `key`, whose values are `values` if known.
    fn note(&self, met: Met, key: &Key, values: Option<&[Value]>) -> rusqlite::Result<Note> {
        let values = match values {
            Some(values) => Some(values.to_vec()),
            None => self.local(key)?.or_else(|| {
                let own = self.mine.get(key)?;
                own.row.values.clone().or_else(|| own.agreed.clone())
            }),
        };
        Ok(Note {
            met,
            page: note_page(key, values.as_deref()),
            table: key.0,
            key: key.1.clone(),
            column: None,
            other: None,
            version: None,
        })
    }
}

/// The page that the user sees for the row `key` with `values`.
fn note_page(key: &Key, values: Option<&[Value]>) -> Option<Uuid> {
    let column_of = match key.0 {
        "page" => return Uuid::try_parse(&key.1).ok(),
        "block" | "field_value" => "page_id",
        "database_field" | "database_view" => "database_id",
        _ => return None,
    };
    let page = whole::reference(table(key.0), &key.1, values?, column_of)?;
    Uuid::try_parse(&page).ok()
}

/// Whether the change is of a row that the other devices do not have yet.
fn is_new(change: &Change) -> bool {
    change.agreed.is_none() && change.row.values.is_some()
}
