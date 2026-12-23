//! What: This file is responsible for the rules that read the tree of the pages. They give the
//! rows that a list of the tree shows, the pages above a page, and the places where a drag can
//! drop a page.
//! Why: each app shows the same rows in the same order for the same open pages, and a drop does the
//! same in each app. The rules have no SQL, thus the iPhone app can use them.
//! How: methods of `PageTree`. The rows come from one pass over the pages that show, and the pages
//! inside a closed page cost nothing. The pass keeps its own stack, thus a deep tree cannot
//! overflow the stack of the thread.
//!
//! `DropSpot::at` gives the spot under the pointer, and `can_drop` tells whether a drop there moves
//! the page. Both search no list of rows or pages from end to end, thus a drag can call them at
//! each new spot. `places_after_drop` gives the rows to write. This is one row, but when the pages
//! around the spot leave no short key between them, the next pages also get new keys. For example,
//! two pages have the same key when one of them shows at the top level because its parent is in
//! the Trash.

use std::{collections::HashSet, iter};

use super::order_keys::keys_after;
use crate::{Page, PageId, PagePlace, PageTree};

/// One row of a list that shows the tree, or a branch of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeRow {
    /// The page of the row.
    pub id: PageId,
    /// The number of pages above the page in the list: 0 at the top level.
    pub depth: usize,
    /// Whether the page is open and shows the pages inside it, or `None` when it has none.
    pub open: Option<bool>,
}

/// The part of a row, from its top and from its bottom, where a drop goes between two rows. The
/// part between them drops into the page of the row.
const ROW_EDGE: f32 = 0.25;

/// The spot of a drop on the rows of the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropSpot {
    /// Before the page of the row, inside the same parent.
    Above(TreeRow),
    /// At the end of the pages inside the page of the row.
    Inside(TreeRow),
    /// After the page of the row. The row below an open page is the first page inside it, thus
    /// the spot below an open page is before that page.
    Below(TreeRow),
    /// Past the last row: at the end of the top level.
    End,
}

impl DropSpot {
    /// The spot at `y` from the top of `rows`, in heights of a row.
    pub fn at(rows: &[TreeRow], y: f32) -> Self {
        let index = y.max(0.) as usize;
        let Some(&row) = rows.get(index) else {
            return Self::End;
        };
        match y - index as f32 {
            part if part < ROW_EDGE => Self::Above(row),
            part if part < 1. - ROW_EDGE => Self::Inside(row),
            _ => Self::Below(row),
        }
    }

    /// The depth of the page after a drop between two rows, or `None` for a drop into a page.
    pub fn line_depth(self) -> Option<usize> {
        match self {
            Self::Above(row) => Some(row.depth),
            Self::Inside(_) => None,
            Self::Below(row) => Some(row.depth + usize::from(row.open == Some(true))),
            Self::End => Some(0),
        }
    }

    /// The page of the row of the spot.
    fn page(self) -> Option<PageId> {
        match self {
            Self::Above(row) | Self::Inside(row) | Self::Below(row) => Some(row.id),
            Self::End => None,
        }
    }
}

impl PageTree {
    /// The rows of the tree, from top to bottom, when the pages in `open` are open.
    pub fn rows(&self, open: &HashSet<PageId>) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        self.add_rows(self.children(None), open, &mut rows);
        rows
    }

    /// Adds the rows of `pages` and of the open pages inside them to `rows`. The pages `pages` have
    /// the depth 0.
    pub(super) fn add_rows(
        &self,
        pages: &[PageId],
        open: &HashSet<PageId>,
        rows: &mut Vec<TreeRow>,
    ) {
        // The pages that the pass still has to show, one level of the tree in each item.
        let mut levels = vec![pages.iter()];
        while let Some(level) = levels.last_mut() {
            let Some(&id) = level.next() else {
                levels.pop();
                continue;
            };
            let mut children = self.children(Some(id));
            // The rows of a database are pages, but the list does not show them, as in Notion.
            // Most pages have no pages inside, thus they need no search for the page.
            if !children.is_empty() && self.page(id).is_some_and(Page::is_database) {
                children = &[];
            }
            let is_open = !children.is_empty() && open.contains(&id);
            rows.push(TreeRow {
                id,
                depth: levels.len() - 1,
                open: (!children.is_empty()).then_some(is_open),
            });
            if is_open {
                levels.push(children.iter());
            }
        }
    }

    /// The pages above the page `id`, from its parent up to the top level.
    pub fn ancestors(&self, id: PageId) -> impl Iterator<Item = PageId> {
        iter::successors(self.parent(id), |&parent| self.parent(parent))
    }

    /// The path of the page `id`: the page at the top level first, and the page itself last. It is
    /// empty when the page is not in the tree.
    pub fn path(&self, id: PageId) -> Vec<&Page> {
        let mut path: Vec<&Page> = iter::once(id)
            .chain(self.ancestors(id))
            .filter_map(|id| self.page(id))
            .collect();
        path.reverse();
        path
    }

    /// Whether a drop of `page` at `spot` moves it. It does not at its own place, inside its own
    /// branch, or when the page or the spot is no longer in the tree.
    pub fn can_drop(&self, page: PageId, spot: DropSpot) -> bool {
        self.drop_place(page, spot).is_some()
    }

    /// The places to write for a drop of `page` at `spot`, or `None` when the drop moves nothing.
    /// `set_places` puts them in this tree, and `PagesService::set_places` in the database.
    pub fn places_after_drop(&self, page: PageId, spot: DropSpot) -> Option<Vec<PagePlace>> {
        let (parent, before) = self.drop_place(page, spot)?;
        self.places_at(page, parent, before)
    }

    /// The places to write to put `page` in front of `next`, inside the same parent, or `None` when
    /// it is there or when their parents are different.
    pub fn places_before(&self, page: PageId, next: PageId) -> Option<Vec<PagePlace>> {
        self.page(next)?;
        let parent = self.parent(page);
        let moves = self.parent(next) == parent && self.next(page) != Some(next);
        moves.then(|| self.places_at(page, parent, Some(next)))?
    }

    /// The places to write to put `page` inside `parent`, in front of `before`, or at the end for
    /// `None`.
    fn places_at(
        &self,
        page: PageId,
        parent: Option<PageId>,
        before: Option<PageId>,
    ) -> Option<Vec<PagePlace>> {
        // The pages before and after the drop. The page itself can be one of them now.
        let siblings = self.children(parent);
        let at = match before {
            Some(before) => siblings.iter().position(|&id| id == before)?,
            None => siblings.len(),
        };
        let (left, right) = siblings.split_at(at);
        let low = match left.iter().rfind(|&&id| id != page) {
            Some(&id) => self.page(id)?.tree_key.as_str(),
            None => "",
        };
        let next: Vec<&Page> = right
            .iter()
            .filter(|&&id| id != page)
            .filter_map(|&id| self.page(id))
            .collect();
        let keys = keys_after(low, next.iter().map(|page| page.tree_key.as_str()));

        let mut freed = self.freed_by_drop(parent);
        freed.remove(&page);
        let mut places = Vec::with_capacity(keys.len() + freed.len());
        for (index, tree_key) in keys.into_iter().enumerate() {
            let (id, parent) = match index.checked_sub(1).map(|index| next[index]) {
                None => (page, parent),
                // Only the key of a next page changes, unless it also loses its old parent.
                Some(next) => (next.id, next.parent.filter(|_| !freed.remove(&next.id))),
            };
            places.push(PagePlace {
                id,
                parent,
                tree_key,
            });
        }
        places.extend(freed.into_iter().filter_map(|id| {
            Some(PagePlace {
                id,
                parent: None,
                tree_key: self.page(id)?.tree_key.clone(),
            })
        }));
        Some(places)
    }

    /// The parent of `page` after a drop at `spot`, and the page after it, or `None` for the end
    /// of the parent. `None` when the drop moves nothing.
    fn drop_place(&self, page: PageId, spot: DropSpot) -> Option<(Option<PageId>, Option<PageId>)> {
        // The page and the row of the spot can have gone to the Trash during the drag.
        self.page(page)?;
        if let Some(id) = spot.page() {
            self.page(id)?;
        }
        let (parent, before) = match spot {
            DropSpot::Above(row) => (self.parent(row.id), Some(row.id)),
            DropSpot::Inside(row) => (Some(row.id), None),
            DropSpot::Below(row) if row.open == Some(true) => {
                (Some(row.id), self.children(Some(row.id)).first().copied())
            }
            DropSpot::Below(row) => (self.parent(row.id), self.next(row.id)),
            DropSpot::End => (None, None),
        };
        let own_branch = parent
            .is_some_and(|parent| parent == page || self.ancestors(parent).any(|id| id == page));
        let own_place =
            parent == self.parent(page) && (before == Some(page) || before == self.next(page));
        (!own_branch && !own_place).then_some((parent, before))
    }

    /// The pages of the top level that must lose their old parent at a drop into `parent`.
    ///
    /// The page above `parent` at the top level can have a parent in the Trash. If the dropped page
    /// is above that parent, the pages would make a loop when the parent comes back. The pages of a
    /// loop, from damaged rows, stay at the top level only while the loop is there, thus they lose
    /// their parents before a move opens the loop.
    fn freed_by_drop(&self, parent: Option<PageId>) -> HashSet<PageId> {
        let top = parent.map(|parent| self.ancestors(parent).last().unwrap_or(parent));
        let hidden_parent = |id: &PageId| self.page(*id).is_some_and(|page| page.parent.is_some());
        self.loops().chain(top.filter(hidden_parent)).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use uuid::Uuid;

    use super::DropSpot;
    use crate::{Page, PageId, PageTree, pages::rules::order_keys::LONGEST_KEY};

    /// The pages inside each page, as a list that a person can move with no keys.
    type Lists = HashMap<Option<PageId>, Vec<PageId>>;

    fn lists(tree: &PageTree) -> Lists {
        let parents = tree.pages().iter().map(|page| Some(page.id()));
        parents
            .chain([None])
            .map(|parent| (parent, tree.children(parent).to_vec()))
            .collect()
    }

    /// The lists after a drop, worked out with no keys, or `None` for a drop into its own branch.
    fn moved(mut lists: Lists, page: PageId, spot: DropSpot) -> Option<Lists> {
        let parent_of = |id: PageId| {
            let list = lists.iter().find(|(_, children)| children.contains(&id));
            *list.unwrap().0
        };
        let (parent, before, after) = match spot {
            DropSpot::Above(row) => (parent_of(row.id), Some(row.id), None),
            DropSpot::Inside(row) => (Some(row.id), None, None),
            DropSpot::Below(row) if row.open == Some(true) => {
                (Some(row.id), Some(lists[&Some(row.id)][0]), None)
            }
            DropSpot::Below(row) => (parent_of(row.id), None, Some(row.id)),
            DropSpot::End => (None, None, None),
        };
        let mut above = parent;
        while let Some(id) = above {
            if id == page {
                return None;
            }
            above = parent_of(id);
        }
        if before == Some(page) || after == Some(page) {
            return Some(lists);
        }
        for children in lists.values_mut() {
            children.retain(|&id| id != page);
        }
        let list = lists.get_mut(&parent).unwrap();
        let place = |id| list.iter().position(|&other| other == id).unwrap();
        let at = match (before, after) {
            (Some(before), _) => place(before),
            (_, Some(after)) => place(after) + 1,
            _ => list.len(),
        };
        list.insert(at, page);
        Some(lists)
    }

    /// 400 random trees with up to 100 random drops in each. Many pages have equal keys, a parent
    /// that is missing or in the Trash, or a parent in a loop. After each drop, each page shows one
    /// time and the page is where the line was, also after a restart. Undo puts all the pages back.
    #[test]
    fn random_moves_always_keep_one_tree() {
        let mut seed = 7_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let id = |number: usize| PageId(Uuid::from_u128(number as u128));
        for _ in 0..400 {
            let count = 2 + below(12);
            let pages = (1..=count).map(|number| Page {
                id: id(number),
                title: String::new(),
                icon: None,
                favourite: None,
                // 0 is the top level, and a number after `count` is a missing page.
                parent: Some(below(count + 3)).filter(|&n| n > 0).map(id),
                tree_key: format!("{:08x}", below(4)),
                is_database: false,
            });
            let mut tree = PageTree::new(pages.collect());
            let damaged = tree.loops().next().is_some();
            let trashed = tree.remove(&HashSet::from([id(1 + below(count))]));
            // In some trees, all the drops go to one gap, which makes the keys long.
            let one_gap = below(8) == 0;
            for _ in 0..below(100) {
                let open = (1..=count).filter(|_| below(4) > 0).map(id).collect();
                let rows = tree.rows(&open);
                let page = tree.pages()[below(tree.pages().len())].id();
                let y = match one_gap {
                    true => 1.,
                    false => below(rows.len() * 8 + 4) as f32 / 8.,
                };
                let spot = DropSpot::at(&rows, y);
                let start = lists(&tree);
                let end = moved(start.clone(), page, spot).filter(|end| *end != start);
                let places = tree.places_after_drop(page, spot);
                assert_eq!(places.is_some(), end.is_some(), "{spot:?}");
                assert_eq!(tree.can_drop(page, spot), end.is_some());
                let (Some(places), Some(end)) = (places, end) else {
                    continue;
                };
                assert!(
                    places
                        .iter()
                        .all(|place| place.tree_key.len() <= LONGEST_KEY)
                );
                let old = tree.set_places(places.clone());
                assert_eq!(lists(&tree), end);
                assert_eq!(tree, PageTree::new(tree.pages().to_vec()));
                tree.set_places(old);
                assert_eq!(lists(&tree), start);
                assert_eq!(tree, PageTree::new(tree.pages().to_vec()));
                tree.set_places(places);
            }
            // The page comes back from the Trash. No page goes out of the page that it is in, unless
            // the rows had a loop from the start.
            if damaged {
                continue;
            }
            let before = lists(&tree);
            tree.restore(trashed);
            for (parent, children) in before.iter().filter(|(parent, _)| parent.is_some()) {
                for &child in children {
                    assert_eq!(tree.parent(child), *parent);
                }
            }
        }
    }
}
