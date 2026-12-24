//! What: This file is responsible for finding the items that two lists have in the same order, such as the
//! blocks of two pages or the words of two texts.
//! Why: all the other items are the change from one list to the other. The ops of a view and the question of
//! an assistant both start from it.
//! How: each item of the old list gives its places in the new list. The longest list of places that only go up
//! is the answer. `ends` has the best pair for each length, thus a binary search finds the place of a pair.

use std::{collections::HashMap, hash::Hash};

/// The most places before and after an item where an equal one counts. A text can have the same line or word
/// thousands of times, and each pair takes time.
const NEAR: usize = 32;

/// The places in `old` and in `new` of the most items that both have in the same order.
pub fn common<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let mut places: HashMap<&T, Vec<usize>> = HashMap::with_capacity(new.len());
    for (place, item) in new.iter().enumerate() {
        places.entry(item).or_default().push(place);
    }
    // Each pair with the pair before it in its list. `ends[n]` is the pair with the smallest place that ends a
    // list of `n + 1` pairs.
    let (mut pairs, mut ends) = (Vec::with_capacity(old.len()), Vec::<usize>::new());
    for (at, item) in old.iter().enumerate() {
        let Some(places) = places.get(item) else {
            continue;
        };
        let near = places.partition_point(|&place| place < at);
        let near = near.saturating_sub(NEAR)..(near + NEAR).min(places.len());
        // The last place first, thus a list has each old item only one time.
        for &place in places[near].iter().rev() {
            let length = ends.partition_point(|&end: &usize| {
                let (_, end, _): (usize, usize, Option<usize>) = pairs[end];
                end < place
            });
            let before = length.checked_sub(1).map(|before| ends[before]);
            match ends.get_mut(length) {
                Some(end) => *end = pairs.len(),
                None => ends.push(pairs.len()),
            }
            pairs.push((at, place, before));
        }
    }
    let mut common = Vec::with_capacity(ends.len());
    let mut last = ends.last().copied();
    while let Some(pair) = last {
        let (at, place, before) = pairs[pair];
        common.push((at, place));
        last = before;
    }
    common.reverse();
    common
}
