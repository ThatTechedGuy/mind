//! What: This file is responsible for the SQL of the Trash. It moves pages to the Trash with all the
//! pages inside them, takes pages out of the Trash, lists them, and deletes them for ever.
//! Why: a page and the pages inside it are one branch, and a branch must stay whole. If only the
//! page went, the pages inside it would be at the top level, far from their place.
//! How: `trash` finds each branch in SQL, on the database thread, thus each app gets the same
//! branch. It returns the pages that went in this step, and `restore` takes exactly those pages
//! back. A page in the Trash keeps its parent, its order key, and its favourite, thus it comes back
//! at its old place. Each call is one transaction.
//!
//! A delete removes the rows of the pages, and the `REFERENCES` of the schema remove their blocks, their
//! history, and the fields of a database. A page that is not in the Trash is never deleted: when the
//! page above it goes, it moves to the top level.

use std::{cmp::Reverse, time::SystemTime};

use rusqlite::Connection;

use super::{
    page_row::{COLUMNS, COUNT, read},
    search::titles::TitleSearch,
};
use crate::{
    Page, PageId, PagesService, Result, TrashedPage,
    pages::{
        model::{TRASH_TIME, milliseconds},
        rules::trash::branches,
        service::now,
    },
};

impl PagesService {
    /// Moves the pages `ids` to the Trash, with all the pages inside them, in one transaction.
    /// Returns the pages that went, for `PageTree::remove` and for `restore`. A page that was in
    /// the Trash keeps its first time and is not in the answer, and the pages inside it also stay
    /// as they are.
    pub fn trash(&self, ids: Vec<PageId>) -> impl Future<Output = Result<Vec<PageId>>> + use<> {
        let now = now();
        self.db.call(move |db: &mut Connection| {
            let mut gone = Vec::new();
            let transaction = db.transaction()?;
            {
                // The index `page_tree` gives the pages inside each page. `UNION` keeps each page
                // one time, thus damaged rows that make a loop also end. When a page of `ids` is
                // inside another one, its branch went first, and the statement does not walk it
                // again.
                let mut trash = transaction.prepare_cached(
                    "WITH RECURSIVE branch (id) AS ( \
                         SELECT id FROM page WHERE id = ?1 AND trashed_at IS NULL \
                         UNION \
                         SELECT page.id FROM branch CROSS JOIN page ON page.parent_id = branch.id \
                         WHERE page.trashed_at IS NULL) \
                     UPDATE page SET trashed_at = ?2 WHERE id IN (SELECT id FROM branch) \
                     RETURNING id",
                )?;
                for id in ids {
                    for page in trash.query_map((id.0, now), |row| row.get(0))? {
                        gone.push(PageId(page?));
                    }
                }
            }
            transaction.commit()?;
            Ok(gone)
        })
    }

    /// Takes the pages `ids` out of the Trash, in one transaction, such as for Undo with the pages
    /// that `trash` returned. Returns them as the database has them now, for `PageTree::restore`:
    /// with their text, icon, place, and favourite. A page that is not in the Trash is skipped.
    pub fn restore(&self, ids: Vec<PageId>) -> impl Future<Output = Result<Vec<Page>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let mut pages = Vec::with_capacity(ids.len());
            let transaction = db.transaction()?;
            {
                // Two statements and not `RETURNING`, which makes a temporary table for each call.
                // Undo of a branch of 50,000 pages does 50,000 calls, and the saves wait for it.
                let mut restore = transaction.prepare_cached(
                    "UPDATE page SET trashed_at = NULL WHERE id = ?1 AND trashed_at IS NOT NULL",
                )?;
                let mut page = transaction
                    .prepare_cached(&format!("SELECT {COLUMNS} FROM page WHERE id = ?1"))?;
                for id in ids {
                    if restore.execute([id.0])? > 0 {
                        pages.push(page.query_row([id.0], read)?);
                    }
                }
            }
            transaction.commit()?;
            Ok(pages)
        })
    }

    /// Returns the branches in the Trash, the last one that went there first. With a search text, it
    /// returns those that have a page whose title matches, with the rules of `find`.
    pub fn trashed(&self, text: &str) -> impl Future<Output = Result<Vec<TrashedPage>>> + use<> {
        let text = text.to_owned();
        self.db.call(move |db: &mut Connection| {
            let mut pages = db
                .prepare_cached(&format!(
                    "SELECT {COLUMNS}, trashed_at FROM page WHERE trashed_at IS NOT NULL"
                ))?
                .query_map([], |row| Ok((read(row)?, row.get(COUNT)?)))?
                .collect::<rusqlite::Result<Vec<(Page, i64)>>>()?;
            pages.sort_by_key(|(page, at)| Reverse((*at, page.id)));
            let mut titles = TitleSearch::new(&text);
            // With no word, each title matches.
            Ok(branches(&pages, |title| titles.score(title).is_ok()))
        })
    }

    /// Deletes the page `id` for ever, with all the pages inside it that are in the Trash, in one
    /// transaction. Returns the pages that went. A page that is not in the Trash stays, such as one that
    /// the user restored in the meantime.
    pub fn delete(&self, id: PageId) -> impl Future<Output = Result<Vec<PageId>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let gone = db
                .prepare_cached(
                    "WITH RECURSIVE branch (id) AS ( \
                         SELECT id FROM page WHERE id = ?1 AND trashed_at IS NOT NULL \
                         UNION \
                         SELECT page.id FROM branch CROSS JOIN page ON page.parent_id = branch.id \
                         WHERE page.trashed_at IS NOT NULL) \
                     DELETE FROM page WHERE id IN (SELECT id FROM branch) RETURNING id",
                )?
                .query_map([id.0], |row| row.get(0).map(PageId))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(gone)
        })
    }

    /// Deletes for ever the pages that are in the Trash for `TRASH_DAYS` days at `now`, and returns
    /// their number. The pages of one step go together. A page inside them that went to the Trash later
    /// keeps its own days.
    pub fn delete_expired(&self, now: SystemTime) -> impl Future<Output = Result<usize>> + use<> {
        let last = milliseconds(now) - TRASH_TIME.as_millis() as i64;
        self.db.call(move |db: &mut Connection| {
            Ok(db
                .prepare_cached("DELETE FROM page WHERE trashed_at <= ?1")?
                .execute([last])?)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, env, fs, time::Duration};

    use futures_executor::block_on;
    use uuid::Uuid;

    use crate::{Database, DatabasesService, PageId, PageTree, PagesService, TrashedPage};

    /// The pages `ids` that show in the tree, and all the pages that show inside them.
    fn branches(tree: &PageTree, ids: &[PageId]) -> HashSet<PageId> {
        let mut rest: Vec<PageId> = ids.to_vec();
        rest.retain(|&id| tree.page(id).is_some());
        let mut all = HashSet::new();
        while let Some(id) = rest.pop() {
            if all.insert(id) {
                rest.extend(tree.children(Some(id)));
            }
        }
        all
    }

    /// 60 random files with many equal keys, with pages that are in the Trash, and with pages
    /// whose parent is in the Trash. In each file, 12 times: a random selection goes to the Trash,
    /// a page gets a copy, and Undo takes the selection back. The branches go whole, the copy is
    /// next to its page before and after Undo, and Undo gives exactly the pages of the step. The
    /// tree in the memory is always the tree of the file, and a new page is last.
    #[test]
    fn random_branches_go_to_the_trash_and_come_back_whole() {
        let mut seed = 7_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let folder = env::temp_dir().join(format!("mind-trash-{}", Uuid::now_v7()));
        for file in 0..60 {
            let path = folder.join(format!("{file}.db"));
            let pages = PagesService::new(&Database::open(&path).unwrap());
            let mut ids: Vec<PageId> = Vec::new();
            for _ in 0..12 {
                let parent = ids.get(below(ids.len() + 3)).copied();
                ids.push(block_on(pages.create(parent)).unwrap().id());
            }
            let db = rusqlite::Connection::open(&path).unwrap();
            for id in &ids {
                let trashed = (below(5) == 0).then_some(1);
                db.execute(
                    "UPDATE page SET tree_key = ?2, trashed_at = ?3 WHERE id = ?1",
                    (id.0, format!("{:08x}", 1 + below(4)), trashed),
                )
                .unwrap();
            }
            let favourites = ids.iter().copied().filter(|_| below(3) == 0).collect();
            block_on(pages.set_favourites(favourites, true)).unwrap();
            drop(db);

            let saved = || block_on(pages.tree()).unwrap();
            let mut tree = saved();
            for _ in 0..12 {
                let before = tree.clone();
                let selected: Vec<PageId> =
                    (0..1 + below(4)).map(|_| ids[below(ids.len())]).collect();
                let gone = block_on(pages.trash(selected.clone())).unwrap();
                let set: HashSet<PageId> = gone.iter().copied().collect();
                assert_eq!(gone.len(), set.len(), "each page is in the answer one time");
                assert_eq!(set, branches(&before, &selected));
                assert_eq!(tree.remove(&set).len(), set.len());
                assert_eq!(tree, saved());

                let next_to = |tree: &PageTree, page: PageId, copy: PageId| {
                    let children = tree.children(tree.parent(page));
                    let at = children.iter().position(|&id| id == page).unwrap();
                    assert_eq!(children.get(at + 1), Some(&copy));
                };
                let page = (below(2) == 0 && !tree.pages().is_empty())
                    .then(|| tree.pages()[below(tree.pages().len())].id());
                let copy = page.map(|page| {
                    let copy = block_on(pages.duplicate(page)).unwrap();
                    let id = copy.page.id();
                    tree.set_places(copy.moved);
                    tree.insert(copy.page);
                    assert_eq!(tree, saved());
                    next_to(&tree, page, id);
                    ids.push(id);
                    (page, id)
                });

                let back = block_on(pages.restore(gone.clone())).unwrap();
                assert_eq!(back.len(), gone.len());
                tree.restore(back);
                assert_eq!(tree, saved());
                match copy {
                    Some((page, copy)) => next_to(&tree, page, copy),
                    None => assert_eq!(tree, before),
                }
                // Some branches stay in the Trash, thus a later step has more of them.
                if below(3) == 0 {
                    tree.remove(&block_on(pages.trash(gone)).unwrap().into_iter().collect());
                }
            }
            let last = block_on(pages.create(None)).unwrap();
            tree.insert(last.clone());
            assert_eq!(tree.children(None).last(), Some(&last.id()));
        }
        fs::remove_dir_all(folder).unwrap();
    }

    /// A database with three rows. One row goes to the Trash first, then the database with the others,
    /// and the user restores one row alone. The Trash shows the branches, and a delete and the end of
    /// the 30 days take the rows with the database, and never a page that is not in the Trash.
    #[test]
    fn a_database_and_its_rows_are_one_branch_of_the_trash() {
        let folder = env::temp_dir().join(format!("mind-branch-{}", Uuid::now_v7()));
        for by_time in [false, true] {
            let path = folder.join(format!("{by_time}.db"));
            let db = Database::open(&path).unwrap();
            let file = rusqlite::Connection::open(&path).unwrap();
            let (pages, databases) = (PagesService::new(&db), DatabasesService::new(&db));
            let database = block_on(databases.create(None)).unwrap().id();
            block_on(pages.rename(database, "Tasks")).unwrap();
            let row = |title| {
                block_on(databases.add_row(database, title, Vec::new()).1)
                    .unwrap()
                    .id()
            };
            let (early, back, paint) = (row("Early"), row("Back"), row("Paint"));
            let inside = block_on(pages.create(Some(paint))).unwrap().id();
            block_on(pages.trash(vec![early])).unwrap();
            // The two steps are not in the same millisecond.
            file.execute("UPDATE page SET trashed_at = trashed_at - 1", [])
                .unwrap();
            block_on(pages.trash(vec![database])).unwrap();
            block_on(pages.restore(vec![back])).unwrap();

            let trashed = |text| block_on(pages.trashed(text)).unwrap();
            let shown = |text| -> Vec<(String, usize, usize, Option<String>)> {
                let row = |row: &TrashedPage| {
                    let found = row.found().map(str::to_owned);
                    (
                        row.page().title().to_owned(),
                        row.step().len(),
                        row.inside(),
                        found,
                    )
                };
                trashed(text).iter().map(row).collect()
            };
            let (tasks, one) = ("Tasks".to_owned(), "Early".to_owned());
            assert_eq!(
                shown(""),
                [(tasks.clone(), 3, 3, None), (one.clone(), 1, 0, None)]
            );
            // A typing error, and a page inside the branch.
            assert_eq!(shown("taks"), [(tasks.clone(), 3, 3, None)]);
            assert_eq!(shown("paint"), [(tasks, 3, 3, Some("Paint".into()))]);
            assert_eq!(shown("no such page"), []);
            // A page that is not in the Trash stays.
            assert_eq!(block_on(pages.delete(back)).unwrap(), []);

            let start = trashed("")[0].trashed();
            let day = Duration::from_secs(24 * 60 * 60);
            assert_eq!(trashed("")[0].days_left(start), 30);
            assert_eq!(trashed("")[0].days_left(start + day * 29), 1);
            if by_time {
                let almost = start + day * 30 - Duration::from_millis(1);
                assert_eq!(block_on(pages.delete_expired(almost)).unwrap(), 1);
                assert_eq!(shown("").len(), 1);
                assert_eq!(block_on(pages.delete_expired(start + day * 30)).unwrap(), 3);
            } else {
                let gone: HashSet<_> = block_on(pages.delete(database))
                    .unwrap()
                    .into_iter()
                    .collect();
                assert_eq!(gone, HashSet::from([database, paint, inside, early]));
            }
            assert_eq!(shown(""), []);
            let tree = block_on(pages.tree()).unwrap();
            assert_eq!(tree.children(None), [back]);
            let left: i64 = file
                .query_row(
                    "SELECT (SELECT count(*) FROM page) + (SELECT count(*) FROM database_field) \
                     + (SELECT count(*) FROM page_version WHERE page_id NOT IN (SELECT id FROM page))",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(left, 1);
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
