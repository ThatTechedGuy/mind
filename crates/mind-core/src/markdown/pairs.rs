//! What: This file is responsible for finding which old item each item of a new list is, such as the blocks of a
//! page or the rows of a table.
//! Why: Markdown has no ids. An item that gets the id of another one gives its values to the wrong place.
//! How: the caller gives a key for each item, from the most exact key to the least exact one. The items with the
//! same key match first in the same order, and then those that moved.

use std::{collections::HashMap, hash::Hash};

use mind_editor::common;

/// Which old item each new item is.
pub(super) struct Pairs {
    pub(super) of_new: Vec<Option<usize>>,
    /// Whether no new item is this old item.
    pub(super) free: Vec<bool>,
}

impl Pairs {
    pub(super) fn new(old: usize, new: usize) -> Self {
        Self {
            of_new: vec![None; new],
            free: vec![true; old],
        }
    }

    pub(super) fn set(&mut self, at: usize, old: usize) {
        self.of_new[at] = Some(old);
        self.free[old] = false;
    }

    /// Pairs the items that are still alone and have the same key: first those in the same order, and then
    /// those that moved. An item with no key stays alone.
    pub(super) fn equal<K: Eq + Hash>(&mut self, old: &[Option<K>], new: &[Option<K>]) {
        let olds = (0..old.len()).filter(|&at| self.free[at] && old[at].is_some());
        let olds: Vec<usize> = olds.collect();
        let news = (0..new.len()).filter(|&at| self.of_new[at].is_none() && new[at].is_some());
        let news: Vec<usize> = news.collect();
        let keys = |places: &[usize], keys| -> Vec<&K> {
            let keys: &[Option<K>] = keys;
            places.iter().filter_map(|&at| keys[at].as_ref()).collect()
        };
        for (a, b) in common(&keys(&olds, old), &keys(&news, new)) {
            self.set(news[b], olds[a]);
        }
        let mut waiting: HashMap<&K, Vec<usize>> = HashMap::new();
        for &at in olds.iter().rev().filter(|&&at| self.free[at]) {
            waiting
                .entry(old[at].as_ref().expect("it has a key"))
                .or_default()
                .push(at);
        }
        for at in news {
            let key = new[at].as_ref().filter(|_| self.of_new[at].is_none());
            if let Some(old) = key.and_then(|key| waiting.get_mut(key)?.pop()) {
                self.set(at, old);
            }
        }
    }

    /// Pairs each item that is still alone with the old item after the last one.
    pub(super) fn next(&mut self) {
        let mut next = 0;
        for at in 0..self.of_new.len() {
            if self.of_new[at].is_none() && self.free.get(next) == Some(&true) {
                self.set(at, next);
            }
            next = self.of_new[at].map_or(next, |old| old + 1);
        }
    }
}
