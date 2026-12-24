//! What: This file is responsible for the rows that come back whole when a removal meets an edit. It finds
//! the rows of this device that come back after the other device removed them, and the rows that this
//! device removed and that come back because the other device changed them.
//! Why: a removal must not lose an edit. An edited line, page, or field stays, or comes back whole: a block
//! needs its page, a value needs its field, and a page that comes back has all of its blocks.
//! How: `LINKS` lists the references between the tables that sync. A row that stays needs each row that it
//! refers to. A page or a field that comes back brings the rows that are part of it: its blocks, values,
//! fields, choices, and views, and the rows of a database. A page inside another page is no part of it,
//! unless that page is a database: when its parent went, it goes to the top level, as after a delete in
//! Mind. The rows of this device come back with their values now. The rows that this device removed come
//! back with the values of the other device, or else with their agreed values.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, types::Value};

use super::{Key, columns::is_edit};
use crate::{
    Result,
    sync::{
        marks::key as key_sql,
        rows::{Change, Row, column, hex, now},
        tables::{TABLES, Table},
    },
};

/// A reference from a column of a table to the rows of another table, as `REFERENCES` in the schema.
pub(super) struct Link {
    pub(super) child: &'static str,
    pub(super) column: &'static str,
    pub(super) parent: &'static str,
}

/// The references between the tables that sync. A block refers also to its picture, which the receive gets
/// from the storage, thus a picture that this device removed comes back without a merge.
pub(super) const LINKS: &[Link] = &[
    Link {
        child: "page",
        column: "created_by",
        parent: "person",
    },
    Link {
        child: "page",
        column: "parent_id",
        parent: "page",
    },
    Link {
        child: "block",
        column: "page_id",
        parent: "page",
    },
    Link {
        child: "database_field",
        column: "database_id",
        parent: "page",
    },
    Link {
        child: "database_choice",
        column: "field_id",
        parent: "database_field",
    },
    Link {
        child: "database_view",
        column: "database_id",
        parent: "page",
    },
    Link {
        child: "field_value",
        column: "field_id",
        parent: "database_field",
    },
    Link {
        child: "field_value",
        column: "page_id",
        parent: "page",
    },
];

impl Link {
    /// Whether the link is from a page to the page that it is in.
    pub(super) fn is_tree(&self) -> bool {
        self.child == "page" && self.column == "parent_id"
    }

    /// Whether the child is a part of its parent, which comes back with it. A page is no part of its
    /// author.
    fn is_part(&self) -> bool {
        self.parent != "person"
    }
}

/// The rows that come back on one side.
#[derive(Default)]
pub(super) struct Back {
    /// Each row, with the values that it gets.
    pub(super) rows: Vec<Row>,
    /// The rows that a changed row needs, and that come back for it.
    pub(super) needed: Vec<Key>,
    /// The pages of this device that go to the top level, because the page that they are in went.
    pub(super) moved_out: Vec<Key>,
}

impl Back {
    pub(super) fn keys(&self) -> HashSet<Key> {
        let keys = self.rows.iter();
        keys.map(|row| (row.table.name, row.key.clone())).collect()
    }
}

/// The rows of this device that come back after the other device removed them, with their values now:
/// `seeds`, each row that `removed_there` has and that a new or edited row of this device, or a row that comes
/// back, refers to, and the parts of each. A part that the removal did not list goes with its parent, thus it
/// comes back also. A part that also needs another row that stays removed, such as the value of a row page
/// that went, stays removed. A row that the other device has, `written`, keeps its version.
pub(super) fn from_mine(
    db: &Connection,
    mine: &HashMap<Key, Change>,
    (removed_there, written): (&HashSet<Key>, &HashSet<Key>),
    seeds: Vec<Key>,
) -> Result<Back> {
    let mut back = Back::default();
    let mut work: Vec<(Key, bool)> = seeds.into_iter().map(|key| (key, false)).collect();
    for change in mine.values() {
        let Some(values) = &change.row.values else {
            continue;
        };
        if !is_edit(change.row.table, change.agreed.as_deref(), values) {
            continue;
        }
        let own = (change.row.table.name, change.row.key.clone());
        for (link, parent) in parents(change.row.table, &change.row.key, values) {
            if !removed_there.contains(&parent) {
                continue;
            }
            if link.is_tree() && !is_page_database(db, &parent)? {
                if !removed_there.contains(&own) {
                    back.moved_out.push(own.clone());
                }
                continue;
            }
            back.needed.push(parent.clone());
            work.push((parent, false));
        }
    }
    let mut seen = HashSet::new();
    while let Some((key, part)) = work.pop() {
        if written.contains(&key) || seen.contains(&key) {
            continue;
        }
        let table = table(key.0);
        // A row that went on this device too stays gone.
        let Some(values) = now(db, table, &key.1)? else {
            continue;
        };
        let up: Vec<_> = parents(table, &key.1, &values)
            .filter(|(_, parent)| removed_there.contains(parent))
            .collect();
        if part {
            // A part comes back only when each row that it needs is there or comes back.
            if up
                .iter()
                .any(|(link, parent)| !link.is_tree() && !seen.contains(parent))
            {
                continue;
            }
        } else {
            for (link, parent) in up {
                if !link.is_tree() || is_page_database(db, &parent)? {
                    work.push((parent, false));
                }
            }
        }
        seen.insert(key.clone());
        for link in LINKS
            .iter()
            .filter(|link| link.parent == key.0 && link.is_part())
        {
            if link.is_tree() && !is_database(&values) {
                continue;
            }
            let found = children(db, link, &key.1)?;
            work.extend(found.into_iter().map(|child| (child, true)));
        }
        back.rows.push(Row {
            table,
            key: key.1,
            values: Some(values),
        });
    }
    back.needed.sort();
    back.needed.dedup();
    Ok(back)
}

/// The rows that this device removed and that come back, because the other device changed them or a row
/// in them: `seeds`, each removed row that a row of `incoming` refers to, and the parts of each. Each one
/// has its values in `incoming`, or else its agreed values. A row that `incoming` removes, or that refers to a
/// row that `incoming` removes, stays removed. A part that needs another row that stays removed stays
/// removed also. The rows of `skip` do not count.
pub(super) fn from_theirs(
    mine: &HashMap<Key, Change>,
    incoming: &[Row],
    skip: &HashSet<Key>,
    seeds: Vec<Key>,
) -> Back {
    let theirs: HashMap<Key, &Row> = incoming
        .iter()
        .map(|row| ((row.table.name, row.key.clone()), row))
        .collect();
    let removed_here: HashMap<&Key, &[Value]> = mine
        .iter()
        .filter(|(_, change)| change.row.values.is_none())
        .filter_map(|(key, change)| Some((key, change.agreed.as_deref()?)))
        .collect();
    // The values that a row gets, when it is one that this device removed.
    let values_of = |key: &Key| -> Option<&[Value]> {
        match theirs.get(key) {
            Some(row) => row.values.as_deref(),
            None => removed_here.get(key).copied(),
        }
    };
    // Whether the merge writes no row `key`: this device removed it, and the other device did not write it.
    let stays_removed = |key: &Key| {
        let written = theirs
            .get(key)
            .is_some_and(|row| row.values.is_some() && !skip.contains(key));
        removed_here.contains_key(key) && !written
    };
    // Whether `parent` comes back when a row needs it through `link`.
    let needs = |link: &Link, parent: &Key| {
        stays_removed(parent) && (!link.is_tree() || values_of(parent).is_some_and(is_database))
    };
    // The removed parts of each removed row, by their agreed values.
    let mut parts: HashMap<Key, Vec<Key>> = HashMap::new();
    for (key, agreed) in &removed_here {
        for (link, parent) in parents(table(key.0), &key.1, agreed) {
            let database = || {
                removed_here
                    .get(&parent)
                    .is_some_and(|own| is_database(own))
            };
            if link.is_part() && (!link.is_tree() || database()) {
                parts.entry(parent).or_default().push((*key).clone());
            }
        }
    }
    let mut back = Back::default();
    let mut work: Vec<(Key, bool)> = seeds.into_iter().map(|key| (key, false)).collect();
    for row in incoming {
        let key = (row.table.name, row.key.clone());
        let Some(values) = row.values.as_deref().filter(|_| !skip.contains(&key)) else {
            continue;
        };
        for (link, parent) in parents(row.table, &row.key, values) {
            if needs(link, &parent) {
                back.needed.push(parent.clone());
                work.push((parent, false));
            }
        }
    }
    let mut seen = HashSet::new();
    while let Some((key, part)) = work.pop() {
        if seen.contains(&key) {
            continue;
        }
        let table = table(key.0);
        let Some(values) = values_of(&key) else {
            continue;
        };
        let up: Vec<_> = parents(table, &key.1, values)
            .filter(|(link, _)| !link.is_tree())
            .collect();
        let removed_there =
            |parent: &Key| theirs.get(parent).is_some_and(|row| row.values.is_none());
        if up.iter().any(|(_, parent)| removed_there(parent)) {
            continue;
        }
        if part
            && up
                .iter()
                .any(|(_, parent)| stays_removed(parent) && !seen.contains(parent))
        {
            continue;
        }
        if !part {
            for (link, parent) in parents(table, &key.1, values) {
                if needs(link, &parent) {
                    work.push((parent, false));
                }
            }
        }
        seen.insert(key.clone());
        let own = parts.get(&key).into_iter().flatten();
        work.extend(own.map(|child| (child.clone(), true)));
        back.rows.push(Row {
            table,
            key: key.1,
            values: Some(values.to_vec()),
        });
    }
    back.needed.sort();
    back.needed.dedup();
    back
}

/// The table that sync knows by the name `name`.
pub(super) fn table(name: &str) -> &'static Table {
    TABLES
        .iter()
        .find(|table| table.name == name)
        .expect("a table that syncs")
}

/// The rows that the row `key` of `table` with `values` refers to, each with its link.
pub(super) fn parents<'a>(
    table: &'static Table,
    key: &'a str,
    values: &'a [Value],
) -> impl Iterator<Item = (&'static Link, Key)> + 'a {
    let links = LINKS.iter().filter(move |link| link.child == table.name);
    links.filter_map(move |link| {
        Some((
            link,
            (link.parent, reference(table, key, values, link.column)?),
        ))
    })
}

/// The key of the row that the column `name` of the row `key` of `table` with `values` refers to. A column
/// of the key, as the field of a value, is in the key.
pub(super) fn reference(table: &Table, key: &str, values: &[Value], name: &str) -> Option<String> {
    if let Some(at) = table.key.iter().position(|own| *own == name) {
        return key.get(32 * at..32 * (at + 1)).map(str::to_owned);
    }
    match &values[column(table, name)] {
        Value::Blob(id) => Some(hex(id)),
        _ => None,
    }
}

/// The keys of the rows of the child table of `link` that refer to the row `key`.
fn children(db: &Connection, link: &Link, key: &str) -> rusqlite::Result<Vec<Key>> {
    let child = table(link.child);
    let sql = format!(
        "SELECT {} FROM {} WHERE {} = unhex(?1)",
        key_sql(child, None),
        child.name,
        link.column
    );
    let mut rows = db.prepare_cached(&sql)?;
    let found = rows.query_map([key], |row| row.get(0))?;
    found.map(|own| own.map(|own| (child.name, own))).collect()
}

/// Whether the page with the values `values` is a database.
pub(super) fn is_database(values: &[Value]) -> bool {
    values[column(table("page"), "is_database")] == Value::Integer(1)
}

/// Whether the page `key` of this device is a database.
fn is_page_database(db: &Connection, key: &Key) -> rusqlite::Result<bool> {
    Ok(now(db, table(key.0), &key.1)?.is_some_and(|values| is_database(&values)))
}

#[cfg(test)]
mod tests {
    use super::LINKS;
    use crate::sync::{tables::TABLES, tests::open};

    /// `LINKS` has each `REFERENCES` between two tables that sync, but the picture of a block, which comes
    /// from the storage.
    #[test]
    fn the_links_are_the_references_of_the_schema() {
        let (_folder, _db, file) = open();
        let mut found = Vec::new();
        for table in TABLES {
            let sql = format!(
                "SELECT \"table\", \"from\" FROM pragma_foreign_key_list('{}')",
                table.name
            );
            let mut rows = file.prepare(&sql).unwrap();
            let rows = rows.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            });
            for row in rows.unwrap() {
                let (parent, column) = row.unwrap();
                if (table.name, column.as_str()) != ("block", "asset") {
                    found.push((table.name.to_owned(), column, parent));
                }
            }
        }
        found.sort();
        let mut links: Vec<_> = LINKS
            .iter()
            .map(|link| {
                (
                    link.child.to_owned(),
                    link.column.to_owned(),
                    link.parent.to_owned(),
                )
            })
            .collect();
        links.sort();
        assert_eq!(found, links);
    }
}
