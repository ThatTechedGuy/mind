//! What: This file is responsible for the order keys of the blocks of a page. It makes the key of
//! the block at an index of a new page. It also makes a key for a new block between two blocks. The
//! pages inside a page and the favourites have the same keys.
//! Why: a new paragraph must write one row, not move the rows after it, and the keys must stay
//! short, also after many paragraphs at one place.
//! How: keys are hexadecimal text that sorts as the blocks do. A key at the end is the next key
//! of 8 digits, and a key in the middle is between its neighbours. A run of new or moved blocks
//! gets keys spread evenly in the gap, thus their keys keep one length. When a key gets longer than
//! `LONGEST_KEY`, the save in `storage/blocks.rs` renumbers the page. A page that goes between two
//! pages also gives new keys to the next pages: see `keys_after`. This file has no SQL.

/// The order key of the block at `index` in a new page: 8 hexadecimal digits, from 1. Keys of
/// the same length sort as text in the same order as their numbers. A key for a new block
/// between two keys is longer: "00000001" < "000000018" < "00000002".
pub(in crate::pages) fn order_key(index: usize) -> String {
    format!("{:08x}", index + 1)
}

/// The longest order key that a save keeps. A longer key renumbers the blocks of its page, or
/// moves the keys of the next pages of the tree.
pub(in crate::pages) const LONGEST_KEY: usize = 16;

/// An order key between `before` and `after`, which sorts after `before` and before `after`,
/// for the first of `count` blocks that go between them one after the other. `None` is no
/// block after. The keys are hexadecimal digits, compared as text. The key leaves room for the
/// other blocks: each next key, from the key before it and with one block less, has the same
/// length. Thus the rows of a sorted table of 1,000 rows get keys only 3 digits longer, and the
/// save does not renumber the page.
pub(in crate::pages) fn key_between(before: &str, after: Option<&str>, count: usize) -> String {
    // After the last block, the next key of 8 digits, thus a page that grows at its end keeps
    // keys of 8 digits, as a new page has.
    if after.is_none() {
        let head = &before[..before.len().min(8)];
        let value = u32::from_str_radix(&format!("{head:0<8}"), 16).unwrap_or(u32::MAX);
        if let Some(next) = value.checked_add(1) {
            return format!("{next:08x}");
        }
    }
    if let Some(key) = after.and_then(|after| spread(before, after, count)) {
        return key;
    }
    // Keys longer than 32 digits: the digits one by one, with no room for the other blocks.
    let digit = |key: &str, index: usize| {
        key.as_bytes()
            .get(index)
            .map(|&digit| (digit as char).to_digit(16).unwrap_or(0))
    };
    let mut after = after;
    let mut key = String::new();
    for index in 0.. {
        let low = digit(before, index).unwrap_or(0);
        // A key that ends counts as "0" after its end, and no upper key as one past "f".
        let high = after.map_or(16, |after| digit(after, index).unwrap_or(0));
        if high > low + 1 {
            key.push(char::from_digit((low + high) / 2, 16).unwrap());
            return key;
        }
        key.push(char::from_digit(low, 16).unwrap());
        // From the first digit that is lower than the upper key, any digits after it give a key
        // that sorts before the upper key.
        if high > low {
            after = None;
        }
    }
    unreachable!("the loop returns")
}

/// `key_between`, or `None` when no key of at most `LONGEST_KEY` digits fits, such as between two
/// equal keys. `key_between` needs `before` < `after`, and this function does not.
pub(in crate::pages) fn short_key_between(
    before: &str,
    after: Option<&str>,
    count: usize,
) -> Option<String> {
    match after {
        // `spread` finds no key here also, but only after it tries each length. A drop between
        // 5,000 pages with equal keys asks 5,000 times.
        Some(after) if after <= before => None,
        Some(after) => spread(before, after, count).filter(|key| key.len() <= LONGEST_KEY),
        None => Some(key_between(before, None, count)),
    }
}

/// The keys to write when one page goes after the key `before` and in front of the pages with the
/// keys `next`, in their order. The first key is for the page itself. Most times it is the only
/// one. When no short key fits, such as between two equal keys, the other keys are for the first
/// pages of `next`: one more of them gets a new key, until the keys fit. Past the last page, they
/// always fit.
pub(in crate::pages) fn keys_after<'a>(
    before: &str,
    next: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let mut next = next.into_iter();
    let mut keys = Vec::new();
    let mut count = 1;
    let high = loop {
        let high = next.next();
        if let Some(key) = short_key_between(before, high, count) {
            keys.push(key);
            break high;
        }
        count += 1;
    };
    // The first key leaves room for the others, thus they have its length.
    for left in (1..count).rev() {
        keys.push(key_between(&keys[keys.len() - 1], high, left));
    }
    keys
}

/// The first of `count` keys spread evenly between `before` and `after`, at the smallest length
/// that has room for them, or `None` when that length is more than 32 digits. A key that ends
/// counts as "0" after its end, thus the keys compare as numbers at one length.
fn spread(before: &str, after: &str, count: usize) -> Option<String> {
    let value = |key: &str, len: usize| u128::from_str_radix(&format!("{key:0<len$}"), 16).ok();
    let shortest = before.len().max(after.len());
    (shortest..=32).find_map(|len| {
        let (low, high) = (value(before, len)?, value(after, len)?);
        // The step leaves `count` keys after `before`, and room before `after`.
        let step = high.checked_sub(low)? / (count as u128 + 1);
        (step > 0).then(|| format!("{:0len$x}", low + step))
    })
}

#[cfg(test)]
mod tests {
    use super::{LONGEST_KEY, key_between, order_key};

    /// Unit test: at a random place, 2,000 times, from the keys of a page of 20, a new paragraph
    /// or a run of up to 400 blocks one after the other, as a sort or a paste makes. Each key
    /// sorts between its two neighbours, and a run of 400 blocks adds at most 3 digits. As in
    /// the save, a key longer than `LONGEST_KEY` renumbers the page.
    #[test]
    fn key_between_keeps_the_order_of_the_paragraphs() {
        let mut keys: Vec<String> = (0..20).map(order_key).collect();
        let mut seed: u64 = 7;
        let mut random = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % n
        };
        for _ in 0..2000 {
            let at = random(keys.len() + 1);
            let count = match random(4) {
                0 => 1 + random(400),
                _ => 1,
            };
            let after = keys.get(at).cloned();
            let mut before = at
                .checked_sub(1)
                .map_or(String::new(), |index| keys[index].clone());
            let longest = before.len().max(after.as_ref().map_or(8, String::len));
            for left in (1..=count).rev() {
                let key = key_between(&before, after.as_deref(), left);
                assert!(key > before, "{key} after {before}");
                if let Some(after) = &after {
                    assert!(&key < after, "{key} before {after}");
                }
                // At most 3 more digits for 400 blocks, and 1 for one block.
                assert!(
                    key.len() <= longest + 3,
                    "{key} from {before} and {after:?}"
                );
                before = key;
                keys.insert(at + count - left, before.clone());
            }
            // The save renumbers the page when a key gets too long.
            if keys.iter().any(|key| key.len() > LONGEST_KEY) {
                keys = (0..keys.len()).map(order_key).collect();
            }
        }
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
        // Random places spread the keys, thus they stay near the 8 digits of the first keys.
        assert!(keys.iter().all(|key| key.len() < 24), "{keys:?}");
    }
}
