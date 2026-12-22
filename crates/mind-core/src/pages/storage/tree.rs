//! What: This file is responsible for the SQL of the places of the pages. A page has a place in the
//! tree, and a favourite has a place in the favourites.
//! Why: a place is an order key, as the place of a block is. A new page or a new favourite writes
//! one row, and the other rows do not move. A copy of a page goes next to the page.
//! How: `tree` reads all the pages and builds the tree on the database thread. A new place at the
//! end gets the key after the last key. The pages in the Trash count also, thus a page that comes
//! back does not share its key with a newer page. `places_after` gives the place of a copy, from the
//! keys after the page. The keys of a move come from `rules/tree.rs` and `rules/favourites.rs`, and
//! `set_places` and `set_favourite_places` only write them.
//!
//! A page whose parent is in the Trash shows at the top level, thus its key also counts there.

use std::iter;

use rusqlite::Connection;
use uuid::Uuid;

use super::page_row::{COLUMNS, read};
use crate::{
    Favourite, FavouritePlace, Page, PageId, PagePlace, PageTree, PagesService, Result,
    pages::{
        model::time,
        rules::order_keys::{key_between, keys_after, short_key_between},
        service::now,
    },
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
    let last: Option<String> = match parent {
        Some(parent) => db
            .prepare_cached("SELECT max(tree_key) FROM page WHERE parent_id = ?1")?
            .query_row([parent.0], |row| row.get(0))?,
        // Two queries in one, and not `TOP_LEVEL`, thus the index gives the first maximum with no
        // scan of the top level.
        None => db
            .prepare_cached(
                "SELECT max(last) FROM ( \
                     SELECT max(tree_key) AS last FROM page WHERE parent_id IS NULL \
                     UNION ALL \
                     SELECT max(tree_key) FROM page \
                     WHERE parent_id IN (SELECT id FROM page WHERE trashed_at IS NOT NULL))",
            )?
            .query_row([], |row| row.get(0))?,
    };
    Ok(key_after(last))
}

/// The pages that have a place at the top level: the pages with no parent, and the pages whose
/// parent is in the Trash. Pages of the Trash are also in it, thus their places stay free.
const TOP_LEVEL: &str = "(parent_id IS NULL \
     OR parent_id IN (SELECT id FROM page WHERE trashed_at IS NOT NULL))";

/// The places to write when the new page `copy` goes next to the page `id`, inside the same
/// parent. The first place is the place of `copy`. The others are for the pages after it, when
/// the keys leave no room: see `keys_after`.
pub(in crate::pages) fn places_after(
    db: &Connection,
    id: PageId,
    copy: PageId,
) -> rusqlite::Result<Vec<PagePlace>> {
    let (parent, before, at_top): (Option<Uuid>, String, bool) = db
        .prepare_cached(&format!(
            "SELECT parent_id, tree_key, {TOP_LEVEL} FROM page WHERE id = ?1"
        ))?
        .query_row([id.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let siblings = if at_top { TOP_LEVEL } else { "parent_id = ?1" };
    let mut query = db.prepare_cached(&format!(
        "SELECT id, parent_id, tree_key FROM page \
         WHERE {siblings} AND (tree_key, id) > (?2, ?3) ORDER BY tree_key, id"
    ))?;
    let mut next: Vec<PagePlace> = Vec::new();
    // Most times the first page after the copy leaves room, and the query reads no more rows.
    for place in query.query_map((parent, &before, id.0), |row| {
        Ok(PagePlace {
            id: PageId(row.get(0)?),
            parent: row.get::<_, Option<_>>(1)?.map(PageId),
            tree_key: row.get(2)?,
        })
    })? {
        let place = place?;
        let fits = short_key_between(&before, Some(&place.tree_key), next.len() + 1).is_some();
        next.push(place);
        if fits {
            break;
        }
    }
    let keys = keys_after(&before, next.iter().map(|place| place.tree_key.as_str()));
    let copy = PagePlace {
        id: copy,
        parent: parent.map(PageId),
        tree_key: String::new(),
    };
    let places = iter::once(copy).chain(next).zip(keys);
    Ok(places
        .map(|(place, tree_key)| PagePlace { tree_key, ..place })
        .collect())
}

/// Writes `places` to the rows of their pages. The caller has the transaction.
pub(in crate::pages) fn write_places(
    db: &Connection,
    places: &[PagePlace],
) -> rusqlite::Result<()> {
    let mut set =
        db.prepare_cached("UPDATE page SET parent_id = ?2, tree_key = ?3 WHERE id = ?1")?;
    for place in places {
        let parent = place.parent.map(|parent| parent.0);
        set.execute((place.id.0, parent, &place.tree_key))?;
    }
    Ok(())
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
            write_places(&transaction, &places)?;
            transaction.commit()?;
            Ok(())
        })
    }

    /// Writes the order keys that `PageTree::favourites_after_drop` or
    /// `PageTree::set_favourite_places` gave, in one transaction. A page that is no longer a
    /// favourite stays out of the favourites.
    pub fn set_favourite_places(
        &self,
        places: Vec<FavouritePlace>,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let transaction = db.transaction()?;
            {
                let mut set = transaction.prepare_cached(
                    "UPDATE page SET favourite_key = ?2 \
                     WHERE id = ?1 AND favourite_key IS NOT NULL",
                )?;
                for place in &places {
                    set.execute((place.id.0, &place.key))?;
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
