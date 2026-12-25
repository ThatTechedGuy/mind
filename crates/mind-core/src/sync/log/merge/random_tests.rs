//! What: This file is responsible for the test of the merge with three devices and random offline edits.
//! Why: each device edits offline, some of them hundreds of times, and then all of them sync in a random
//! order. A merge that loses a word, or devices that end with different notes, can be repaired only by hand.
//! How: the edits come from the random edits of the services, as the user and as an assistant. Each new
//! word of a text is unique. After each sync, all three devices must have the same notes and the same list of
//! the changes that met, and each word that a device had before the sync must be in them. The devices also
//! remove items of the list offline, and no item may tell of an item.

use std::collections::{BTreeSet, HashSet};

use rusqlite::Connection;

use crate::{
    Error,
    sync::{
        log::{
            Syncer,
            tests::{Device, Log, device, same},
        },
        random_tests::Notes,
        test_server::storages,
        tests::all_unsent,
    },
};

/// A number from 0 to `n` − 1, from a linear congruential generator.
fn random(seed: &mut u64, n: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as usize % n
}

/// The unique words of the texts of the blocks on a device.
fn words(file: &Connection) -> HashSet<String> {
    let mut rows = file.prepare("SELECT text FROM block").unwrap();
    let texts = rows.query_map([], |row| row.get::<_, String>(0)).unwrap();
    let mut words = HashSet::new();
    for text in texts {
        let text = text.unwrap();
        let unique = text.split_whitespace().filter(|word| word.starts_with('n'));
        words.extend(unique.map(str::to_owned));
    }
    words
}

/// Rounds of the devices in the order `order`, until a pass sends nothing. Returns the number of entries
/// that the devices made.
fn settle(syncers: &mut [Syncer; 3], order: [usize; 3], devices: &[Device; 3]) -> usize {
    let mut made = 0;
    for _ in 0..20 {
        let mut sent = 0;
        for &at in &order {
            sent += syncers[at].round().unwrap().sent;
            assert_eq!(all_unsent(&devices[at].db), []);
        }
        made += sent;
        if sent == 0 {
            return made;
        }
    }
    panic!("the devices send for ever");
}

/// Three devices edit offline, each 3, 40, or 250 times, as the user and as an assistant, and then all sync in
/// a random order. All three end with the same notes, and each word that a device wrote is in them.
#[test]
fn three_devices_with_random_offline_edits_end_with_the_same_notes() {
    for storage in storages() {
        let is_real = storage.address.starts_with("http://127.0.0.1:8333");
        // The items on the devices after each sync, thus the test sees that changes met.
        let mut made_items = 0;
        for seed in 0..if is_real { 2 } else { 6 } {
            let log = Log::new(storage.clone());
            let devices = [device(), device(), device()];
            let mut notes = [0, 1, 2].map(|at| Notes::new(&devices[at].db, seed * 10 + at as u64));
            notes[0].start();
            let mut syncers = [0, 1, 2].map(|at| log.syncer(&devices[at]));
            syncers[0].start().unwrap();
            settle(&mut syncers, [0, 1, 2], &devices);
            let mut random_seed = seed;
            for turn in 0..4 {
                let pages: BTreeSet<_> = notes.iter().flat_map(|own| own.pages.clone()).collect();
                let databases = notes[0].databases.clone();
                let mut written = HashSet::new();
                for (at, own) in notes.iter_mut().enumerate() {
                    (own.pages, own.databases) =
                        (pages.iter().copied().collect(), databases.clone());
                    let before = words(&devices[at].file);
                    let count = [3, 40, 250][random(&mut random_seed, 3)];
                    for _ in 0..count {
                        let result = own.edit();
                        // A refused edit, such as a page that went, changes nothing. A failed write is a bug.
                        let failed =
                            matches!(result, Err(Error::Database(_) | Error::DatabaseStopped));
                        assert!(!failed, "seed {seed}, turn {turn}: {result:?}");
                    }
                    let after = words(&devices[at].file);
                    written.extend(after.difference(&before).cloned());
                }
                let mut order = [0, 1, 2];
                order.swap(0, random(&mut random_seed, 3));
                order.swap(1, 1 + random(&mut random_seed, 2));
                settle(&mut syncers, order, &devices);
                same(&devices[0], &devices[1]);
                same(&devices[1], &devices[2]);
                // The list of the changes that met is the same on all three, and no item tells of an item.
                let count = |sql: &str| -> i64 {
                    devices[0]
                        .file
                        .query_row(sql, [], |row| row.get(0))
                        .unwrap()
                };
                let sql = "SELECT count(*) FROM sync_conflict WHERE kind = 'sync_conflict'";
                assert_eq!(count(sql), 0, "seed {seed}, turn {turn}");
                made_items += count("SELECT count(*) FROM sync_conflict");
                let kept = words(&devices[0].file);
                let mut lost: Vec<_> = written.difference(&kept).collect();
                lost.sort();
                assert!(lost.is_empty(), "seed {seed}, turn {turn}: lost {lost:?}");
            }
        }
        assert!(made_items > 0, "no change met");
    }
}
