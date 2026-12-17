//! What: This file is responsible for the order keys of the blocks of a page. It makes a key for a
//! new block between two blocks. It also makes new keys for all the blocks of a page.
//! Why: a new paragraph must write one row, not move the rows after it, and the keys must stay
//! short, also after many paragraphs at one place.
//! How: keys are hexadecimal text that sorts as the blocks do. A key at the end is the next key
//! of 8 digits, a key in the middle is between its neighbours, and a save renumbers a page when
//! a key gets longer than `LONGEST_KEY`.

use rusqlite::Connection;
use uuid::Uuid;

use crate::PageId;

/// The order key of the block at `index` in a new page: 8 hexadecimal digits, from 1. Keys of
/// the same length sort as text in the same order as their numbers. A key for a new block
/// between two keys is longer: "00000001" < "000000018" < "00000002".
pub(super) fn order_key(index: usize) -> String {
    format!("{:08x}", index + 1)
}

/// The longest order key that a save keeps. A longer key renumbers the blocks of its page.
pub(super) const LONGEST_KEY: usize = 16;

/// Gives the blocks of page `id` the keys of a new page, `order_key(0)` and on, in their order.
/// The keys are unique in a page, thus the blocks first get keys that start with "z", after all
/// the hexadecimal keys, and then their new keys.
pub(super) fn renumber(db: &Connection, id: PageId) -> rusqlite::Result<()> {
    db.prepare_cached("UPDATE block SET order_key = 'z' || order_key WHERE page_id = ?1")?
        .execute([id.0])?;
    let ids = db
        .prepare_cached("SELECT id FROM block WHERE page_id = ?1 ORDER BY order_key")?
        .query_map([id.0], |row| row.get::<_, Uuid>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut update = db.prepare_cached("UPDATE block SET order_key = ?2 WHERE id = ?1")?;
    for (index, block) in ids.into_iter().enumerate() {
        update.execute((block, order_key(index)))?;
    }
    Ok(())
}

/// An order key between `before` and `after`, which sorts after `before` and before `after`.
/// `None` is no block after. The keys are hexadecimal digits, compared as text. When the two
/// keys have no key of their length between them, the new key is one digit longer.
pub(super) fn key_between(before: &str, after: Option<&str>) -> String {
    // After the last block, the next key of 8 digits, thus a page that grows at its end keeps
    // keys of 8 digits, as a new page has.
    if after.is_none() {
        let head = &before[..before.len().min(8)];
        let value = u32::from_str_radix(&format!("{head:0<8}"), 16).unwrap_or(u32::MAX);
        if let Some(next) = value.checked_add(1) {
            return format!("{next:08x}");
        }
    }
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

#[cfg(test)]
mod tests {
    use super::{key_between, order_key};

    /// A new paragraph at a random place, 2,000 times, from the keys of a page of 20: each new
    /// key sorts between its two neighbours, and stays short.
    #[test]
    fn key_between_keeps_the_order_of_the_paragraphs() {
        let mut keys: Vec<String> = (0..20).map(order_key).collect();
        let mut seed: u64 = 7;
        for _ in 0..2000 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let at = (seed >> 33) as usize % (keys.len() + 1);
            let before = at.checked_sub(1).map_or("", |index| keys[index].as_str());
            let key = key_between(before, keys.get(at).map(String::as_str));
            assert!(key.as_str() > before, "{key} after {before}");
            if let Some(after) = keys.get(at) {
                assert!(&key < after, "{key} before {after}");
            }
            keys.insert(at, key);
        }
        // Random places spread the keys, thus they stay near the 8 digits of the first keys.
        assert!(keys.iter().all(|key| key.len() < 24), "{keys:?}");
    }
}
