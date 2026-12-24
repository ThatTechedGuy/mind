//! What: This file is responsible for the tree of the pages. The tree has each page that is not in
//! the Trash, the pages inside each page in their order, and the favourites in their order.
//! Why: the sidebar shows the pages as a tree. A page must never go out of the sidebar, also when
//! its parent is in the Trash or when the rows of the database are damaged.
//! How: the pages are in one list in the order of their ids, thus a binary search finds a page. A
//! map gives the ids of the pages inside a page, in the order of their keys. A page whose parent is
//! not in the tree is at the top level, and so is each page of a loop, such as two pages that are
//! inside each other. The rows keep their parents, thus a page goes back into its parent when the
//! parent comes back. The database thread builds the tree, and an app only changes it. A move
//! changes only the lists of the two parents, thus it does not build the tree again. The rules
//! that read the tree are in `rules/tree.rs` and `rules/favourites.rs`.

use std::{
    collections::{HashMap, HashSet},
    iter, mem,
};

use crate::{Favourite, FavouritePlace, Page, PageId, PagePlace};

/// The pages that are not in the Trash, as a tree. The default value has no pages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageTree {
    /// The pages, in the order of their ids: the order that they were made.
    pages: Vec<Page>,
    /// The pages inside each page, in the order of their keys. `None` is the top level. A page
    /// with no pages inside has no entry.
    children: HashMap<Option<PageId>, Vec<PageId>>,
    /// The pages whose parents lead back to themselves. It is empty unless rows are damaged.
    loops: HashSet<PageId>,
    /// The favourites, in the order of their keys.
    favourites: Vec<PageId>,
}

impl PageTree {
    /// Builds the tree of `pages`.
    pub(crate) fn new(mut pages: Vec<Page>) -> Self {
        // The database gives the pages in this order, and then the sort is one pass.
        pages.sort_by_key(Page::id);
        // From here, a page is its index in the list, thus the loops and the sorts below do not
        // search for it again. A list with only the ids fits in the cache of the CPU, thus the
        // search for each parent is fast.
        let ids: Vec<PageId> = pages.iter().map(Page::id).collect();
        let mut parents: Vec<Option<usize>> = pages
            .iter()
            .map(|page| ids.binary_search(&page.parent?).ok())
            .collect();
        let loops = loops(&parents);
        for &index in &loops {
            parents[index] = None;
        }
        // One sort puts the pages of each parent next to each other, in their order.
        let mut order: Vec<usize> = (0..pages.len()).collect();
        order.sort_by(|&a, &b| {
            let places = || pages[a].place().cmp(&pages[b].place());
            parents[a].cmp(&parents[b]).then_with(places)
        });
        let children = order
            .chunk_by(|&a, &b| parents[a] == parents[b])
            .map(|group| {
                let parent = parents[group[0]].map(|index| ids[index]);
                (parent, group.iter().map(|&index| ids[index]).collect())
            })
            .collect();
        Self {
            children,
            loops: loops.into_iter().map(|index| ids[index]).collect(),
            favourites: Page::favourite_order(&pages),
            pages,
        }
    }

    /// All the pages, in the order that they were made.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// The page `id`, when it is in the tree.
    pub fn page(&self, id: PageId) -> Option<&Page> {
        position(&self.pages, id).map(|index| &self.pages[index])
    }

    /// The page `id`, to change its title or its icon.
    pub fn page_mut(&mut self, id: PageId) -> Option<&mut Page> {
        position(&self.pages, id).map(|index| &mut self.pages[index])
    }

    /// The pages inside `parent`, in their order. `None` gives the pages at the top level.
    pub fn children(&self, parent: Option<PageId>) -> &[PageId] {
        self.children.get(&parent).map_or(&[], Vec::as_slice)
    }

    /// The pages `ids` with all the pages inside them, such as those that go to the Trash.
    pub fn with_pages_inside(&self, ids: &[PageId]) -> Vec<PageId> {
        let mut pages = ids.to_vec();
        let mut next = 0;
        while let Some(&id) = pages.get(next) {
            pages.extend(self.children(Some(id)));
            next += 1;
        }
        pages
    }

    /// The page that shows the page `id` inside it, or `None` for a page at the top level.
    pub fn parent(&self, id: PageId) -> Option<PageId> {
        let parent = self.page(id)?.parent?;
        (position(&self.pages, parent).is_some() && !self.loops.contains(&id)).then_some(parent)
    }

    /// The page after the page `id` in the list of its parent, or `None` for the last one. The
    /// list is in the order of the places, thus a binary search finds the page.
    pub fn next(&self, id: PageId) -> Option<PageId> {
        let place = self.page(id)?.place();
        let siblings = self.children(self.parent(id));
        let after = siblings
            .partition_point(|&other| self.page(other).is_some_and(|page| page.place() <= place));
        siblings.get(after).copied()
    }

    /// The pages whose parents lead back to themselves. They show at the top level.
    pub(crate) fn loops(&self) -> impl Iterator<Item = PageId> {
        self.loops.iter().copied()
    }

    /// The favourites, in the order that the user gave them.
    pub fn favourites(&self) -> &[PageId] {
        &self.favourites
    }

    /// Adds a page that the database just made. It has no pages inside and is not a favourite,
    /// thus only the list of its parent changes.
    pub fn insert(&mut self, page: Page) {
        let id = page.id;
        debug_assert!(self.page(id).is_none(), "the page is in the tree already");
        // A new page has the newest id, thus it goes at the end, also when two new pages come
        // back in the other order.
        let index = self.pages.partition_point(|other| other.id < id);
        self.pages.insert(index, page);
        let parent = self.parent(id);
        let (pages, place) = (&self.pages, self.pages[index].place());
        let siblings = self.children.entry(parent).or_default();
        let at = siblings.partition_point(|&sibling| {
            position(pages, sibling).is_some_and(|index| pages[index].place() < place)
        });
        siblings.insert(at, id);
    }

    /// Takes the pages `ids` out of the tree, such as after a move to the Trash, and returns
    /// them. The pages inside them that stay go to the top level.
    pub fn remove(&mut self, ids: &HashSet<PageId>) -> Vec<Page> {
        let mut pages = std::mem::take(&mut self.pages);
        let gone = pages
            .extract_if(.., |page| ids.contains(&page.id))
            .collect();
        *self = Self::new(pages);
        gone
    }

    /// Puts pages from `remove` back in their places, such as for Undo.
    pub fn restore(&mut self, pages: Vec<Page>) {
        let mut all = std::mem::take(&mut self.pages);
        all.extend(pages);
        *self = Self::new(all);
    }

    /// Gives pages the places `places`, from `places_after_drop`, and returns their old places. To
    /// give those back is the exact Undo. A page that is no longer in the tree is skipped.
    pub fn set_places(&mut self, places: Vec<PagePlace>) -> Vec<PagePlace> {
        let mut old = Vec::with_capacity(places.len());
        // The lists that are not in order now. A move changes one or two lists.
        let mut changed = HashSet::new();
        for PagePlace {
            id,
            parent,
            tree_key,
        } in places
        {
            let Some(index) = position(&self.pages, id) else {
                continue;
            };
            let from = self.parent(id);
            // A page of a loop showed at the top level, thus that is its old place. Undo does not
            // make the loop again.
            let in_loop = self.loops.remove(&id);
            let page = &mut self.pages[index];
            let old_parent = mem::replace(&mut page.parent, parent);
            old.push(PagePlace {
                id,
                parent: old_parent.filter(|_| !in_loop),
                tree_key: mem::replace(&mut page.tree_key, tree_key),
            });
            let to = self.parent(id);
            if from != to {
                self.children
                    .entry(from)
                    .or_default()
                    .retain(|&child| child != id);
                self.children.entry(to).or_default().push(id);
                changed.insert(from);
            }
            changed.insert(to);
        }
        for parent in changed {
            let children = self.children.remove(&parent).unwrap_or_default();
            let mut places: Vec<(&str, PageId)> = children
                .into_iter()
                .filter_map(|child| self.page(child).map(Page::place))
                .collect();
            // Almost all the pages are in order, and then the sort is near one pass.
            places.sort();
            if !places.is_empty() {
                let children = places.into_iter().map(|(_, child)| child).collect();
                self.children.insert(parent, children);
            }
        }
        old
    }

    /// Gives pages the favourite state that `PagesService::set_favourites` returned.
    pub fn set_favourites(&mut self, changed: Vec<(PageId, Option<Favourite>)>) {
        for (id, favourite) in changed {
            if let Some(page) = self.page_mut(id) {
                page.favourite = favourite;
            }
        }
        self.favourites = Page::favourite_order(&self.pages);
    }

    /// Gives favourites the order keys `places`, from `favourites_after_drop`, and returns their old
    /// keys. To give those back is the exact Undo. A page that is no longer a favourite is skipped.
    pub fn set_favourite_places(&mut self, places: Vec<FavouritePlace>) -> Vec<FavouritePlace> {
        let mut old = Vec::with_capacity(places.len());
        for FavouritePlace { id, key } in places {
            let page = self.page_mut(id);
            if let Some(favourite) = page.and_then(|page| page.favourite.as_mut()) {
                let key = mem::replace(&mut favourite.key, key);
                old.push(FavouritePlace { id, key });
            }
        }
        self.favourites = Page::favourite_order(&self.pages);
        old
    }
}

/// The index of the page `id` in `pages`, which are in the order of their ids.
fn position(pages: &[Page], id: PageId) -> Option<usize> {
    pages.binary_search_by_key(&id, Page::id).ok()
}

/// The pages whose parents lead back to themselves. `parents` has the index of the parent of
/// each page. Each page is walked one time, thus a deep tree does not make this slow.
fn loops(parents: &[Option<usize>]) -> Vec<usize> {
    // The walk that came to each page first. The walks count from 1, and 0 is no walk.
    let mut walks = vec![0; parents.len()];
    let mut found = Vec::new();
    for start in 0..parents.len() {
        let walk = start + 1;
        let mut at = Some(start);
        while let Some(index) = at.filter(|&index| walks[index] == 0) {
            walks[index] = walk;
            at = parents[index];
        }
        // The walk stopped at a page of its own, thus it went around a loop.
        if let Some(first) = at.filter(|&index| walks[index] == walk) {
            found.extend(iter::successors(Some(first), |&index| {
                parents[index].filter(|&next| next != first)
            }));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use uuid::Uuid;

    use super::PageTree;
    use crate::{Page, PageId};

    fn id(number: usize) -> PageId {
        PageId(Uuid::from_u128(number as u128))
    }

    fn page(number: usize, parent: Option<usize>, key: usize) -> Page {
        Page {
            id: id(number),
            title: String::new(),
            icon: None,
            favourite: None,
            parent: parent.map(id),
            tree_key: format!("{key:08x}"),
            is_database: false,
        }
    }

    /// The ids and the depths of the rows when all the pages are open.
    fn rows(tree: &PageTree) -> Vec<(PageId, usize)> {
        let open = tree.pages().iter().map(Page::id).collect();
        let rows = tree.rows(&open);
        rows.iter().map(|row| (row.id, row.depth)).collect()
    }

    /// 500 random sets of rows, many with parents that are missing or that make a loop. Each page
    /// has exactly one row. A page that comes later gives the tree that a load of all the pages
    /// gives, and a page that goes and comes back gives the first tree again.
    #[test]
    fn each_page_shows_one_time_also_when_the_rows_are_damaged() {
        // Page 1 is in page 9, which is not there. Pages 2 and 3 are in each other, 4 is in
        // itself, and 5 is in the loop but not a part of it.
        let damaged = PageTree::new(vec![
            page(1, Some(9), 5),
            page(2, Some(3), 4),
            page(3, Some(2), 3),
            page(4, Some(4), 2),
            page(5, Some(2), 1),
        ]);
        assert_eq!(
            rows(&damaged),
            [(id(4), 0), (id(3), 0), (id(2), 0), (id(5), 1), (id(1), 0)]
        );

        let mut seed = 7_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..500 {
            let count = 1 + below(12);
            let mut pages: Vec<Page> = (1..=count)
                .map(|number| {
                    // 0 is the top level, and a number after `count` is a missing page.
                    let parent = Some(below(count + 3)).filter(|&parent| parent > 0);
                    page(number, parent, below(4))
                })
                .collect();
            let mut tree = PageTree::new(pages.clone());
            let mut shown: Vec<PageId> = rows(&tree).into_iter().map(|(id, _)| id).collect();
            shown.sort();
            assert_eq!(shown, pages.iter().map(Page::id).collect::<Vec<_>>());

            let new = page(count + 10, Some(1 + below(count + 3)), below(4));
            tree.insert(new.clone());
            pages.push(new);
            let all = PageTree::new(pages);
            assert_eq!(tree, all);

            let gone: HashSet<PageId> = (0..3).map(|_| id(1 + below(count))).collect();
            let removed = tree.remove(&gone);
            assert_eq!(removed.len(), gone.len());
            assert_eq!(rows(&tree).len(), count + 1 - gone.len());
            tree.restore(removed);
            assert_eq!(tree, all);
        }
    }
}
