//! What: This file is responsible for finding the items that two lists have in the same order, such as the
//! blocks of two pages or the words of two texts.
//! Why: all the other items are the change from one list to the other. The ops of a view and the question of
//! an assistant both start from it.
//! How: the same items at the start and at the end come first, because most changes are small. Between them,
//! each item of the old list gives its places in the new list. The longest list of places that only go up is
//! the answer. `ends` has the best pair for each length, thus a binary search finds the place of a pair.

use std::{collections::HashMap, hash::Hash};

/// The most pairs that count on each side of the expected places. A text can have the same line or word
/// thousands of times, and each pair takes time and memory. In a list of 1,000 items, all of them count.
const PAIRS: usize = 1 << 20;

/// The places in `old` and in `new` of the most items that both have in the same order.
pub fn common<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let ends = old[start..].iter().rev().zip(new[start..].iter().rev());
    let end = ends.take_while(|(a, b)| a == b).count();
    let (old_end, new_end) = (old.len() - end, new.len() - end);
    let mut common: Vec<_> = (0..start).map(|at| (at, at)).collect();
    let between = common_between(&old[start..old_end], &new[start..new_end]);
    common.extend(between.iter().map(|(a, b)| (start + a, start + b)));
    common.extend((0..end).map(|at| (old_end + at, new_end + at)));
    common
}

/// As `common`, for lists that differ at both ends.
fn common_between<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let mut places: HashMap<&T, Vec<usize>> = HashMap::with_capacity(new.len());
    for (place, item) in new.iter().enumerate() {
        places.entry(item).or_default().push(place);
    }
    // Each pair with the pair before it in its list. `ends[n]` is the pair with the smallest place that ends a
    // list of `n + 1` pairs.
    let (mut pairs, mut ends) = (Vec::with_capacity(old.len()), Vec::<usize>::new());
    let most = (PAIRS / old.len().max(1)).max(8);
    // The items are as far from their old places as the last item that is in the new list one time. Lines
    // that repeat can pair up wrong at first.
    let mut moved = 0;
    for (at, item) in old.iter().enumerate() {
        let Some(places) = places.get(item) else {
            continue;
        };
        let near = places.partition_point(|&place| place < at.saturating_add_signed(moved));
        let near = near.saturating_sub(most)..(near + most).min(places.len());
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
        if let [place] = places[..] {
            moved = place.cast_signed() - at.cast_signed();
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

#[cfg(test)]
mod tests {
    use super::common;

    /// Random lists with few different items. The result is as long as the one of the plain algorithm, which
    /// compares each item with each other one.
    #[test]
    fn it_finds_the_most_items_in_order() {
        let mut seed = 7_u64;
        let mut below = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        for _ in 0..2000 {
            let kinds = 1 + below(6);
            let [old, new] =
                [0, 1].map(|_| (0..below(14)).map(|_| below(kinds)).collect::<Vec<_>>());
            let mut best = vec![vec![0; new.len() + 1]; old.len() + 1];
            for (a, x) in old.iter().enumerate() {
                for (b, y) in new.iter().enumerate() {
                    best[a + 1][b + 1] = match x == y {
                        true => best[a][b] + 1,
                        false => best[a][b + 1].max(best[a + 1][b]),
                    };
                }
            }
            let pairs = common(&old, &new);
            assert!(pairs.iter().all(|&(a, b)| old[a] == new[b]));
            assert!(pairs.is_sorted_by(|x, y| x.0 < y.0 && x.1 < y.1));
            assert_eq!(pairs.len(), best[old.len()][new.len()], "{old:?} {new:?}");
        }
    }

    /// Each second line is the same. 3,000 new lines at the top move all of them.
    #[test]
    fn repeated_lines_find_each_other_after_many_new_lines() {
        let lines = |range: std::ops::Range<u32>| range.flat_map(|n| [n, u32::MAX]);
        let old: Vec<u32> = lines(3_000..13_000).collect();
        let mut new: Vec<u32> = lines(0..13_000).collect();
        new[25_000] = u32::MAX - 1;
        assert_eq!(common(&old, &new).len(), old.len() - 1);
        // Two of three lines repeat, and the first days go.
        let days = |range: std::ops::Range<u32>| range.flat_map(|n| [n, u32::MAX, u32::MAX - 1]);
        let old: Vec<u32> = days(0..9_000).collect();
        let mut new: Vec<u32> = days(4_000..9_000).collect();
        new[14_000] = u32::MAX - 2;
        assert_eq!(common(&old, &new).len(), new.len() - 1);
    }
}
