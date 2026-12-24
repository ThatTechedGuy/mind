//! What: This file is responsible for the places of the pages after a merge. It puts back a page whose move
//! makes a loop, and moves a page whose parent went to the top level.
//! Why: each device can move a page into the other page. Both moves are correct alone, but together the two
//! pages are in each other, and neither shows in the sidebar.
//! How: the tree of the other device has no loop, thus a loop has a move of this device. A move of this
//! device that is in a loop goes back to its agreed place, which is the place of the first move that came to
//! the storage. A page whose parent is not there goes to the top level, as after a delete in Mind.

use std::collections::HashSet;

use rusqlite::{Connection, types::Value};

use super::whole::table;
use crate::sync::rows::{change, column};

/// Puts back each page of `moved` that is in a loop at its agreed place, and returns those pages. A page
/// that goes back can end the loop of another page, thus the pages go back one at a time. Each page goes back
/// one time at most, thus the work ends.
pub(super) fn break_loops(db: &Connection, moved: &[String]) -> rusqlite::Result<Vec<String>> {
    let mut back: Vec<String> = Vec::new();
    let mut done: HashSet<&String> = HashSet::new();
    loop {
        let mut changed = false;
        for key in moved {
            if done.contains(key) || !in_loop(db, key)? {
                continue;
            }
            let page = table("page");
            let agreed = change(db, page, key)?.and_then(|change| change.agreed);
            let (parent, tree_key) = match agreed {
                Some(values) => (
                    values[column(page, "parent_id")].clone(),
                    values[column(page, "tree_key")].clone(),
                ),
                None => (Value::Null, Value::Text(String::new())),
            };
            db.prepare_cached(
                "UPDATE page SET tree_key = ?3, parent_id = \
                 (SELECT id FROM page WHERE id = ?2) WHERE id = unhex(?1)",
            )?
            .execute((key, parent, tree_key))?;
            back.push(key.clone());
            done.insert(key);
            changed = true;
        }
        if !changed {
            return Ok(back);
        }
    }
}

/// Whether the page `key` is inside itself.
fn in_loop(db: &Connection, key: &str) -> rusqlite::Result<bool> {
    // `UNION` keeps each page once, thus the walk ends in a loop too.
    db.prepare_cached(
        "WITH RECURSIVE up (id) AS ( \
             SELECT parent_id FROM page WHERE id = unhex(?1) \
             UNION \
             SELECT page.parent_id FROM up JOIN page ON page.id = up.id) \
         SELECT EXISTS (SELECT 1 FROM up WHERE id = unhex(?1))",
    )?
    .query_row([key], |row| row.get(0))
}

/// Moves each page of `pages` whose parent is not there to the top level, and returns those pages.
pub(super) fn move_out(db: &Connection, pages: &[String]) -> rusqlite::Result<Vec<String>> {
    let mut moved = Vec::new();
    let mut update = db.prepare_cached(
        "UPDATE page SET parent_id = NULL WHERE id = unhex(?1) AND parent_id IS NOT NULL \
         AND NOT EXISTS (SELECT 1 FROM page AS parent WHERE parent.id = page.parent_id)",
    )?;
    for key in pages {
        if update.execute([key])? > 0 {
            moved.push(key.clone());
        }
    }
    Ok(moved)
}
