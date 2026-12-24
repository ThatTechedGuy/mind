//! What: This file is responsible for finding which old item each item of a new list is, such as the blocks of a
//! page or the rows of a table.
//! Why: Markdown has no ids. An item that gets the id of another one gives its values and the text of the user to
//! the wrong place. An item with a new id only loses the values that Markdown cannot show.
//! How: an item that is there once before and once after is the same item, also when it moved. Equal items next to
//! such a pair are pairs also. An item that changed is the old item at its place between two pairs, when there
//! are as many items as before between them. Each other item is new.

use std::{collections::HashMap, hash::Hash};

/// Which old item each new item is.
pub(super) struct Pairs {
    pub(super) of_new: Vec<Option<usize>>,
    /// Whether no new item is this old item.
    free: Vec<bool>,
}

impl Pairs {
    pub(super) fn new(old: usize, new: usize) -> Self {
        Self {
            of_new: vec![None; new],
            free: vec![true; old],
        }
    }

    /// The old place after the pair before the new item `at`. The start of both lists is a pair.
    fn start(&self, at: usize) -> Option<usize> {
        at.checked_sub(1)
            .map_or(Some(0), |before| Some(self.of_new[before]? + 1))
    }

    /// The old place of the new item `at`, or the end of the old list for the end of the new one.
    fn place(&self, at: usize) -> Option<usize> {
        self.of_new
            .get(at)
            .copied()
            .unwrap_or(Some(self.free.len()))
    }

    /// Pairs the items that are still alone and have the same key, when only one old item can be the new one.
    pub(super) fn equal<K: Eq + Hash>(&mut self, old: &[K], new: &[K]) {
        /// The place of each key that is there once.
        fn once<K: Eq + Hash>(keys: &[K]) -> HashMap<&K, Option<usize>> {
            let mut places = HashMap::with_capacity(keys.len());
            for (at, key) in keys.iter().enumerate() {
                let found = places.entry(key).and_modify(|place| *place = None);
                found.or_insert(Some(at));
            }
            places
        }
        let old_once = once(old);
        for (key, at) in once(new) {
            if let (Some(at), Some(Some(place))) = (at, old_once.get(key)) {
                self.set_if_alone(at, *place);
            }
        }
        for (at, key) in new.iter().enumerate() {
            let place = self.start(at).filter(|&place| old.get(place) == Some(key));
            if let Some(place) = place {
                self.set_if_alone(at, place);
            }
        }
        for (at, key) in new.iter().enumerate().rev() {
            let place = self.place(at + 1).and_then(|next| next.checked_sub(1));
            if let Some(place) = place.filter(|&place| old[place] == *key) {
                self.set_if_alone(at, place);
            }
        }
    }

    fn set_if_alone(&mut self, at: usize, old: usize) {
        if self.of_new[at].is_none() && self.free[old] {
            self.of_new[at] = Some(old);
            self.free[old] = false;
        }
    }

    /// Pairs the items between two pairs by their place, when there are as many as before and at most `most`.
    pub(super) fn between(&mut self, most: usize) {
        let mut at = 0;
        while at < self.of_new.len() {
            let count = self.of_new[at..]
                .iter()
                .take_while(|old| old.is_none())
                .count();
            if let (Some(start), Some(end)) = (self.start(at), self.place(at + count))
                && start + count == end
                && (1..=most).contains(&count)
            {
                (0..count).for_each(|next| self.set_if_alone(at + next, start + next));
            }
            at += count + 1;
        }
    }
}
