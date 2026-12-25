//! What: This file is responsible for the test whether the rows of an entry of another device can meet an
//! unsent change of this device. When they cannot, the device only writes them, with no merge.
//! Why: the merge reads all the unsent changes, each with its agreed version. A device with 2,000 offline
//! changes that took 3,000 entries read them 3,000 times: 34 s in place of 2 s.
//! How: a few reads of the marks, with no agreed versions. An entry meets a change when one of its rows has
//! a mark, refers to a row with a mark, or is a block or a page of a page whose blocks have a mark. Each
//! removal of a row that is not a block or an item of the list of the changes that met can bring back a row
//! of this device, and each move of a page can make a loop with a move of this device, thus these go to the
//! merge.

use std::collections::HashSet;

use rusqlite::Connection;

use super::{pages::page_of, whole::parents};
use crate::sync::rows::{Row, column, now};

/// Whether `rows` of another device can meet an unsent change of this device. This device has unsent
/// changes.
pub(super) fn meets(db: &Connection, rows: &[Row]) -> rusqlite::Result<bool> {
    let mut marked =
        db.prepare_cached("SELECT EXISTS (SELECT 1 FROM sync_row WHERE kind = ?1 AND key = ?2)")?;
    let mut marked = |table: &str, key: &str| -> rusqlite::Result<bool> {
        marked.query_row((table, key), |row| row.get(0))
    };
    // The pages with an unsent change of a block, and whether this device moved or made a page. They are read
    // only when a row needs them, thus a row that is marked returns first.
    let (mut pages, mut moved) = (None, None);
    for row in rows {
        let (table, key) = (row.table, &row.key);
        if marked(table.name, key)? {
            return Ok(true);
        }
        let local = now(db, table, key)?;
        let Some(values) = row.values.as_ref().or(local.as_ref()) else {
            continue;
        };
        // An item of the list of the changes that met is in no `LINKS`, thus its removal brings back nothing.
        if row.values.is_none() && !matches!(table.name, "block" | "sync_conflict") {
            return Ok(true);
        }
        for (_, parent) in parents(table, key, values) {
            if marked(parent.0, &parent.1)? {
                return Ok(true);
            }
        }
        let meets = match table.name {
            "block" => match page_of(values) {
                Some(page) => pages_of_blocks(db, &mut pages)?.contains(&page),
                None => false,
            },
            "page" => {
                let parent = column(table, "parent_id");
                let moves = local
                    .as_ref()
                    .is_none_or(|local| local[parent] != values[parent]);
                pages_of_blocks(db, &mut pages)?.contains(key)
                    || (moves && moves_pages(db, &mut moved)?)
            }
            _ => false,
        };
        if meets {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The pages with an unsent change of a block, read into `pages` on the first call.
fn pages_of_blocks<'a>(
    db: &Connection,
    pages: &'a mut Option<HashSet<String>>,
) -> rusqlite::Result<&'a HashSet<String>> {
    if pages.is_none() {
        let read = db
            .prepare_cached(
                "SELECT hex(block.page_id) FROM sync_row JOIN block ON block.id = unhex(sync_row.key) \
                 WHERE sync_row.kind = 'block' \
                 UNION SELECT hex(value) FROM sync_cell WHERE kind = 'block' AND name = 'page_id'",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        *pages = Some(read);
    }
    Ok(pages.as_ref().expect("read above"))
}

/// Whether this device moved or made a page, read into `moved` on the first call.
fn moves_pages(db: &Connection, moved: &mut Option<bool>) -> rusqlite::Result<bool> {
    if let Some(moved) = *moved {
        return Ok(moved);
    }
    let read = db
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM sync_cell WHERE kind = 'page' AND name = 'parent_id') \
             OR EXISTS (SELECT 1 FROM sync_row WHERE kind = 'page' AND NOT existed)",
        )?
        .query_row([], |row| row.get(0))?;
    *moved = Some(read);
    Ok(read)
}
