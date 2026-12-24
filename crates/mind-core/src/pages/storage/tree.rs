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

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    iter,
};

use rusqlite::Connection;
use uuid::Uuid;

use super::page_row::{COLUMNS, read};
use crate::{
    DropSpot, Error, Favourite, FavouritePlace, Page, PageId, PagePlace, PageTree, PagesService,
    Result,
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
pub(crate) fn last_tree_key(db: &Connection, parent: Option<PageId>) -> rusqlite::Result<String> {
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

/// Writes `places` to the rows of their pages. The caller has the transaction. A parent that was deleted
/// for ever gives the top level, such as for Undo of a move that came before the delete.
pub(in crate::pages) fn write_places(
    db: &Connection,
    places: &[PagePlace],
) -> rusqlite::Result<()> {
    let mut set = db.prepare_cached(
        "UPDATE page SET parent_id = (SELECT id FROM page WHERE id = ?2), tree_key = ?3 \
         WHERE id = ?1",
    )?;
    for place in places {
        let parent = place.parent.map(|parent| parent.0);
        set.execute((place.id.0, parent, &place.tree_key))?;
    }
    Ok(())
}

/// Writes `places`, or fails when they put a page inside itself. The caller has the transaction, and
/// takes it back after an error.
pub(crate) fn move_pages(db: &Connection, places: &[PagePlace]) -> Result<()> {
    write_places(db, places)?;
    // A drop can give new keys to thousands of pages of one parent. One walk up from the parent is
    // sufficient for all of them.
    let mut above = HashMap::new();
    for place in places {
        let Some(parent) = place.parent else {
            continue;
        };
        let above = match above.entry(parent) {
            Entry::Occupied(above) => above.into_mut(),
            Entry::Vacant(new) => new.insert(branch_above(db, parent)?),
        };
        if above.contains(&place.id) {
            return Err(Error::InsideItself);
        }
    }
    Ok(())
}

/// The page `id` and all the pages above it.
fn branch_above(db: &Connection, id: PageId) -> rusqlite::Result<HashSet<PageId>> {
    // `UNION` keeps each page one time, thus the walk also ends in a loop.
    db.prepare_cached(
        "WITH RECURSIVE above (id) AS ( \
             SELECT ?1 \
             UNION \
             SELECT page.parent_id FROM above CROSS JOIN page ON page.id = above.id \
             WHERE page.parent_id IS NOT NULL) \
         SELECT id FROM above",
    )?
    .query_map([id.0], |row| row.get(0).map(PageId))?
    .collect()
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
    ///
    /// It refuses places that put a page inside itself, and then writes nothing. The tree of the
    /// caller refuses such a drop also, but when an earlier write failed, that tree is not the tree
    /// of the database.
    pub fn set_places(&self, places: Vec<PagePlace>) -> impl Future<Output = Result<()>> + use<> {
        self.db
            .write(move |db: &Connection| move_pages(db, &places))
    }

    /// Moves the page to `spot` in the tree that the database has now, in one transaction. The places of an
    /// older tree can also have other pages, and would take a newer move of them back. It fails with
    /// `Error::Changed` when the page cannot go there or is there.
    pub fn move_page(
        &self,
        id: PageId,
        spot: DropSpot,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.db.write(move |db: &Connection| {
            let places = PageTree::new(list(db)?).places_after_drop(id, spot);
            move_pages(db, &places.ok_or(Error::Changed)?)
        })
    }

    /// Writes the order keys that `PageTree::favourites_after_drop` or
    /// `PageTree::set_favourite_places` gave, in one transaction. A page that is no longer a
    /// favourite stays out of the favourites.
    pub fn set_favourite_places(
        &self,
        places: Vec<FavouritePlace>,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.db.write(move |db: &Connection| {
            let mut set = db.prepare_cached(
                "UPDATE page SET favourite_key = ?2 \
                 WHERE id = ?1 AND favourite_key IS NOT NULL",
            )?;
            for place in &places {
                set.execute((place.id.0, &place.key))?;
            }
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
        self.db.write(move |db: &Connection| {
            let mut changed = Vec::new();
            if favourite {
                let mut last: Option<String> = db
                    .prepare_cached(
                        "SELECT max(favourite_key) FROM page WHERE favourite_key IS NOT NULL",
                    )?
                    .query_row([], |row| row.get(0))?;
                let mut add = db.prepare_cached(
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
                let mut remove = db.prepare_cached(
                    "UPDATE page SET favourite_at = NULL, favourite_key = NULL WHERE id = ?1",
                )?;
                for id in ids {
                    remove.execute([id.0])?;
                    changed.push((id, None));
                }
            }
            Ok(changed)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use uuid::Uuid;

    use crate::{Database, DropSpot, Error, PagesService};

    /// B is inside A. The first move takes B out, and it does not get to the database, as on a full
    /// disk. The second move puts A into B, which only the tree of the app allows.
    #[test]
    fn a_move_after_a_failed_move_cannot_make_a_loop() {
        let folder = env::temp_dir().join(format!("mind-loop-{}", Uuid::now_v7()));
        let pages = PagesService::new(&Database::open(folder.join("mind.db")).unwrap());
        let a = block_on(pages.create(None)).unwrap().id();
        let b = block_on(pages.create(Some(a))).unwrap().id();
        let saved = block_on(pages.tree()).unwrap();
        let mut tree = saved.clone();
        tree.set_places(tree.places_after_drop(b, DropSpot::End).unwrap());
        let into_b = DropSpot::Inside(tree.rows(&Default::default())[1]);
        let places = tree.places_after_drop(a, into_b).unwrap();
        let answer = block_on(pages.set_places(places));
        assert!(matches!(answer, Err(Error::InsideItself)));
        assert_eq!(block_on(pages.tree()).unwrap(), saved);
        fs::remove_dir_all(folder).unwrap();
    }
}
