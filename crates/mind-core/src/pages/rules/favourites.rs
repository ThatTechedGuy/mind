//! What: This file is responsible for the rules of the Favourites section. They give the rows of the
//! favourites with the pages inside them, and the new order of the favourites after a drag.
//! Why: each app shows the same favourites in the same order, and a drop does the same in each app.
//! The rules have no SQL, thus the iPhone app can use them.
//! How: a favourite is the first row of its branch, and the open pages inside it are the other rows.
//! The rows come from the same pass as the rows of the tree. `FavouriteRows` also keeps the row where
//! each branch starts, thus a binary search finds the favourite of a row.
//!
//! A drag puts a favourite in a gap: gap 0 is before the first favourite, and gap 1 is after it. The
//! branch under the pointer gives the gap: its top half the gap before it, and its bottom half the
//! gap after it. A page can show two times, such as a favourite inside another favourite. Thus a row
//! is known by its page and by the favourite of its branch.

use std::{collections::HashSet, iter};

use super::order_keys::keys_after;
use crate::{FavouritePlace, PageId, PageTree, TreeRow};

/// The rows of the Favourites section, from top to bottom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FavouriteRows {
    rows: Vec<TreeRow>,
    /// The index of the row of each favourite, in the order of the favourites.
    starts: Vec<usize>,
}

impl FavouriteRows {
    /// The rows. A favourite has the depth 0.
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    /// The favourite of the branch that has the row at `row`.
    pub fn favourite_of(&self, row: usize) -> Option<PageId> {
        let branch = self.starts.partition_point(|&start| start <= row);
        let start = *self.starts.get(branch.checked_sub(1)?)?;
        Some(self.rows.get(start)?.id)
    }

    /// The index of the row of the page `id` in the branch of `favourite`, or `None` when the page
    /// has no row there.
    pub fn row_of(&self, favourite: PageId, id: PageId) -> Option<usize> {
        let mut starts = self.starts.iter().copied();
        let start = starts.find(|&start| self.rows[start].id == favourite)?;
        let end = starts.next().unwrap_or(self.rows.len());
        let row = self.rows[start..end].iter().position(|row| row.id == id)?;
        Some(start + row)
    }

    /// The gap for a drop at `y` from the top of the rows, in heights of a row.
    pub fn gap_at(&self, y: f32) -> usize {
        let after = self.starts.partition_point(|&start| start as f32 <= y);
        let Some(branch) = after.checked_sub(1) else {
            return 0;
        };
        let middle = (self.starts[branch] + self.gap_row(after)) as f32 / 2.;
        if y < middle { branch } else { after }
    }

    /// The index of the row below `gap`, or the number of rows for the last gap.
    pub fn gap_row(&self, gap: usize) -> usize {
        self.starts.get(gap).copied().unwrap_or(self.rows.len())
    }
}

impl PageTree {
    /// The rows of the favourites, when the pages in `open` are open.
    pub fn favourite_rows(&self, open: &HashSet<PageId>) -> FavouriteRows {
        let mut all = FavouriteRows::default();
        for favourite in self.favourites() {
            all.starts.push(all.rows.len());
            self.add_rows(std::slice::from_ref(favourite), open, &mut all.rows);
        }
        all
    }

    /// Whether a drop of the favourite `page` in `gap` moves it. It does not in the gaps before and
    /// after itself, or when the page is no longer a favourite.
    pub fn can_drop_favourite(&self, page: PageId, gap: usize) -> bool {
        let favourites = self.favourites();
        gap <= favourites.len()
            && favourites
                .iter()
                .position(|&id| id == page)
                .is_some_and(|now| gap != now && gap != now + 1)
    }

    /// The places to write for a drop of the favourite `page` in `gap`, or `None` when the drop
    /// moves nothing. This is one place, but when the keys around the gap leave no room, the next
    /// favourites also get new keys: see `keys_after`. `set_favourite_places` puts the places in
    /// this tree, and `PagesService::set_favourite_places` in the database.
    pub fn favourites_after_drop(&self, page: PageId, gap: usize) -> Option<Vec<FavouritePlace>> {
        if !self.can_drop_favourite(page, gap) {
            return None;
        }
        let key = |id: PageId| Some(self.page(id)?.favourite.as_ref()?.key.as_str());
        // The page is not next to the gap, thus it is not the last one of `before`.
        let (before, after) = self.favourites().split_at(gap);
        let low = before.last().and_then(|&id| key(id)).unwrap_or_default();
        let next = after.iter().copied().filter(|&id| id != page);
        let keys = keys_after(low, next.clone().filter_map(key));
        let places = iter::once(page).chain(next).zip(keys);
        Some(places.map(|(id, key)| FavouritePlace { id, key }).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use uuid::Uuid;

    use crate::{Favourite, Page, PageId, PageTree, pages::rules::order_keys::LONGEST_KEY};

    /// 200 random sets of favourites, many with equal keys, with 60 random drops in each. After each
    /// drop, the favourite is in the gap, also after a restart, and Undo gives the old state.
    #[test]
    fn random_drops_put_the_favourite_in_the_gap() {
        let mut seed = 7_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..200 {
            let pages = (1..=2 + below(8)).map(|number| Page {
                id: PageId(Uuid::from_u128(number as u128)),
                title: String::new(),
                icon: None,
                // Some pages are not favourites.
                favourite: (below(5) > 0).then(|| Favourite {
                    since: UNIX_EPOCH,
                    key: format!("{:08x}", below(4)),
                }),
                parent: None,
                tree_key: String::new(),
                is_database: false,
            });
            let mut tree = PageTree::new(pages.collect());
            // In some sets, all the drops go to one gap, which makes the keys long.
            let one_gap = below(4) == 0;
            for _ in 0..60 {
                let page = tree.pages()[below(tree.pages().len())].id();
                let before = tree.clone();
                let gap = if one_gap {
                    1
                } else {
                    below(before.favourites().len() + 2)
                };

                // The order after the drop, worked out with no keys.
                let mut want = before.favourites().to_vec();
                let now = want.iter().position(|&id| id == page);
                if let Some(now) = now.filter(|_| gap <= want.len()) {
                    want.insert(gap, page);
                    want.remove(if gap <= now { now + 1 } else { now });
                }
                let moves = want != before.favourites();
                assert_eq!(tree.can_drop_favourite(page, gap), moves);
                let places = tree.favourites_after_drop(page, gap);
                assert_eq!(places.is_some(), moves);
                let Some(places) = places else {
                    continue;
                };
                assert!(places.iter().all(|place| place.key.len() <= LONGEST_KEY));
                let old = tree.set_favourite_places(places.clone());
                assert_eq!(tree.favourites(), want);
                assert_eq!(tree, PageTree::new(tree.pages().to_vec()));
                tree.set_favourite_places(old);
                assert_eq!(tree, before);
                tree.set_favourite_places(places);
            }
        }
    }
}
