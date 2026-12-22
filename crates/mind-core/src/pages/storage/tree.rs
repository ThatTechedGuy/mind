//! What: This file is responsible for the SQL of the places of the pages. A page has a place in the
//! tree, and a favourite has a place in the favourites.
//! Why: a place is an order key, as the place of a block is. A new page or a new favourite writes
//! one row, and the other rows do not move.
//! How: `tree` reads all the pages and builds the tree on the database thread. A new place at the
//! end gets the key after the last key. The pages in the Trash count also, thus a page that comes
//! back does not share its key with a newer page. An index gives the last key with no scan. The keys
//! of a move come from `rules/tree.rs`, and `set_places` only writes them.

use rusqlite::Connection;

use super::page_row::{COLUMNS, read};
use crate::{
    Favourite, Page, PageId, PagePlace, PageTree, PagesService, Result,
    pages::{model::time, rules::order_keys::key_between, service::now},
};

/// Reads the pages that are not in the Trash, in the order that they were made.
pub(in crate::pages) fn list(db: &Connection) -> rusqlite::Result<Vec<Page>> {
    // UUIDv7 ids sort in the order that they were made.
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM page WHERE trashed_at IS NULL ORDER BY id"
    ))?
    .query_map([], read)?
    .collect()
}

/// The order key of a new page at the end of the pages inside `parent`, or at the end of the top
/// level for `None`.
pub(in crate::pages) fn last_tree_key(
    db: &Connection,
    parent: Option<PageId>,
) -> rusqlite::Result<String> {
    let last: Option<String> = db
        .prepare_cached("SELECT max(tree_key) FROM page WHERE parent_id IS ?1")?
        .query_row([parent.map(|parent| parent.0)], |row| row.get(0))?;
    Ok(key_after(last))
}

/// The key after `last`, or the first key when there is none.
fn key_after(last: Option<String>) -> String {
    key_between(&last.unwrap_or_default(), None, 1)
}

impl PagesService {
    /// Returns the tree of all the pages that are not in the Trash. The database thread builds
    /// it, thus the UI thread gets it ready.
    pub fn tree(&self) -> impl Future<Output = Result<PageTree>> + use<> {
        self.db
            .call(|db: &mut Connection| Ok(PageTree::new(list(db)?)))
    }

    /// Writes the places that `PageTree::places_after_drop` or `PageTree::set_places` gave, in one
    /// transaction. A move does not change the text of a page, thus the page keeps the time of its
    /// last change.
    pub fn set_places(&self, places: Vec<PagePlace>) -> impl Future<Output = Result<()>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let transaction = db.transaction()?;
            {
                let mut set = transaction.prepare_cached(
                    "UPDATE page SET parent_id = ?2, tree_key = ?3 WHERE id = ?1",
                )?;
                for place in places {
                    let parent = place.parent.map(|parent| parent.0);
                    set.execute((place.id.0, parent, &place.tree_key))?;
                }
            }
            transaction.commit()?;
            Ok(())
        })
    }

    /// Adds the pages to the end of the favourites, or removes them, in one transaction. Returns
    /// each page that changed with its new state, for `PageTree::set_favourites`. A page that is
    /// already a favourite keeps its place.
    pub fn set_favourites(
        &self,
        ids: Vec<PageId>,
        favourite: bool,
    ) -> impl Future<Output = Result<Vec<(PageId, Option<Favourite>)>>> + use<> {
        let now = now();
        self.db.call(move |db: &mut Connection| {
            let mut changed = Vec::new();
            let transaction = db.transaction()?;
            if favourite {
                let mut last: Option<String> = transaction
                    .prepare_cached(
                        "SELECT max(favourite_key) FROM page WHERE favourite_key IS NOT NULL",
                    )?
                    .query_row([], |row| row.get(0))?;
                let mut add = transaction.prepare_cached(
                    "UPDATE page SET favourite_at = ?2, favourite_key = ?3 \
                     WHERE id = ?1 AND favourite_at IS NULL",
                )?;
                for id in ids {
                    let key = key_after(last.clone());
                    if add.execute((id.0, now, &key))? > 0 {
                        last = Some(key.clone());
                        let since = time(now);
                        changed.push((id, Some(Favourite { since, key })));
                    }
                }
            } else {
                let mut remove = transaction.prepare_cached(
                    "UPDATE page SET favourite_at = NULL, favourite_key = NULL WHERE id = ?1",
                )?;
                for id in ids {
                    remove.execute([id.0])?;
                    changed.push((id, None));
                }
            }
            transaction.commit()?;
            Ok(changed)
        })
    }
}
