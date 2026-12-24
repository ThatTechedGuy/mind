//! What: This file is responsible for the tests of the full copies: a device that joins from a copy, stops
//! while a device makes or reads a copy, copies that a person changed, and a storage that lost entries.
//! Why: a device that joins with wrong notes, or a copy that loses a row, can be repaired only by hand. A
//! storage that lost entries must stop the sync before a device splits the log.
//! How: devices of `log::tests`, with the server of the test program, and with `MIND_TEST_S3` a real S3
//! server also. The tests read `sync_log` to see where a device is. A trigger that raises an error is a full
//! disk.

use std::{
    collections::HashMap,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use futures_executor::block_on;

use super::{head_name, part_name};
use crate::{
    Error, PageId, PagesService, SyncService,
    sync::{
        SyncError,
        log::{
            Syncer,
            tests::{Device, Log, device, same, storages, title, two_devices},
        },
        random_tests::Notes,
        test_server::{Fault, TestServer},
        tests::copy,
    },
};

/// The last entry that `device` took, the last entry in its newest copy, and the parts of it that it took.
fn place(device: &Device) -> (i64, i64, i64) {
    let sql = "SELECT seen, copy_seen, copy_taken FROM sync_log";
    let row = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
    device.file.query_row(sql, [], row).unwrap()
}

/// A page with three lines of 3 MiB, thus a send and a copy have several parts.
fn long_page(device: &Device) -> PageId {
    let lines = (0..3)
        .map(|line| line.to_string().repeat(3 * 1024 * 1024))
        .collect();
    block_on(PagesService::new(&device.db).add("Trip", lines)).unwrap()
}

/// Random edits of `notes`.
fn edit(notes: &mut Notes, count: usize) {
    for _ in 0..count {
        let result = notes.edit();
        let failed = matches!(result, Err(Error::Database(_) | Error::DatabaseStopped));
        assert!(!failed, "{result:?}");
    }
}

/// The error of a round that must fail.
#[track_caller]
fn fails(syncer: &mut Syncer) -> Error {
    syncer.round().unwrap_err()
}

/// A device that joins after a copy reads the copy and then only the entries after it. It ends with the same
/// notes as a device that read the whole log, and as the device that made the copy.
#[test]
fn a_new_device_reads_the_copy_and_then_only_the_entries_after_it() {
    for storage in storages() {
        let log = Log::new(storage);
        let (first, from_log) = (device(), device());
        let mut notes = Notes::new(&first.db, 11);
        notes.start();
        let (mut syncer, mut reader) = (log.syncer(&first), log.syncer(&from_log));
        syncer.copy_every(3);
        syncer.start().unwrap();
        // The first send has fewer entries than a copy needs.
        assert!(syncer.round().unwrap().sent < 3);
        syncer.wait_copy().unwrap();
        assert_eq!(place(&first).1, 0);
        reader.round().unwrap();

        let page = long_page(&first);
        assert!(syncer.round().unwrap().sent >= 3);
        syncer.wait_copy().unwrap();
        let (seen, in_copy, _) = place(&first);
        assert_eq!(in_copy, seen);
        edit(&mut notes, 20);
        let after = syncer.round().unwrap().sent;
        assert!(after >= 1);

        let joining = device();
        let mut joiner = log.syncer(&joining);
        let got = joiner.round().unwrap();
        // The joining device took only the entries after the copy, and all the parts of the copy.
        assert_eq!(got.received, after);
        let (_, joined_copy, parts) = place(&joining);
        assert_eq!(joined_copy, in_copy);
        assert!(parts >= 3, "{parts} parts");

        reader.round().unwrap();
        syncer.round().unwrap();
        reader.round().unwrap();
        same(&first, &joining);
        same(&from_log, &joining);
        assert_eq!(title(&joining, page), "Trip");
    }
}

/// A stop while a device makes a copy leaves no head, thus a new device reads the log and never the parts.
/// A later copy works. A stop while a device reads a copy, and a full disk, go on with the next part after a
/// restart. The stop of the loop stops a read.
#[test]
fn a_stop_while_a_copy_goes_up_or_comes_down_loses_nothing() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let first = device();
    Notes::new(&first.db, 12).start();
    long_page(&first);
    let mut syncer = log.syncer(&first);
    syncer.copy_every(3);
    syncer.start().unwrap();
    syncer.round().unwrap();
    // The copy waits for the storage, and stops when the `Syncer` goes.
    server.fail([Fault::Wait(Duration::from_millis(300)); 4]);
    drop(syncer);
    server.take_faults();
    let head = head_name(&log.folder, 1);
    assert!(!server.objects().contains_key(&head));

    let from_log = device();
    log.syncer(&from_log).round().unwrap();
    assert_eq!(place(&from_log).1, 0);

    let mut syncer = log.syncer(&first);
    syncer.copy_every(3);
    syncer.round().unwrap();
    syncer.wait_copy().unwrap();
    assert!(server.objects().contains_key(&head));
    same(&first, &from_log);
    let copy_end = place(&first).1;

    // A full disk in the take of the second part keeps the first one.
    let joining = device();
    joining
        .file
        .execute_batch(
            "CREATE TRIGGER full_disk BEFORE UPDATE OF copy_taken ON sync_log \
             WHEN new.copy_taken = 2 BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END",
        )
        .unwrap();
    assert!(matches!(
        fails(&mut log.syncer(&joining)),
        Error::Database(_)
    ));
    let (seen, _, taken) = place(&joining);
    assert_eq!((seen, taken), (0, 1));
    joining
        .file
        .execute_batch("DROP TRIGGER full_disk")
        .unwrap();

    // The stop of the loop stops the read before the next part.
    let mut stopped = log.syncer(&joining);
    stopped.stop_with(Arc::new(AtomicBool::new(true)));
    let error = fails(&mut stopped);
    assert!(
        matches!(error, Error::Sync(SyncError::Stopped)),
        "{error:?}"
    );
    assert_eq!(place(&joining).2, 1);

    log.syncer(&joining).round().unwrap();
    let (_, in_copy, parts) = place(&joining);
    assert!(
        in_copy == copy_end && parts >= 3,
        "{in_copy} {copy_end} {parts}"
    );
    syncer.round().unwrap();
    same(&first, &joining);
}

/// A copy with a changed head, two swapped parts, a cut part, a missing part, or a head at the number of
/// another copy is refused. The device takes nothing of a bad part, and goes on when the copy is whole again.
#[test]
fn a_changed_swapped_or_cut_copy_is_refused() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let first = device();
    Notes::new(&first.db, 13).start();
    long_page(&first);
    let mut syncer = log.syncer(&first);
    syncer.copy_every(3);
    syncer.start().unwrap();
    syncer.round().unwrap();
    syncer.wait_copy().unwrap();

    let whole = server.objects();
    let head = head_name(&log.folder, 1);
    let mut parts: Vec<&String> = whole
        .keys()
        .filter(|name| name.starts_with(&format!("{head}.")))
        .collect();
    parts.sort_by_key(|name| name.rsplit('.').next().unwrap().parse::<i64>().unwrap());
    assert!(parts.len() >= 3);
    // The names come from the head, thus they are the ones that a device reads.
    let id = parts[0].split('.').nth(1).unwrap();
    assert_eq!(parts[1], &part_name(&head, &hex_id(id), 2));

    let joining = device();
    let before = copy(&joining.file);
    let changed = |bytes: &[u8]| {
        let mut bytes = bytes.to_vec();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        bytes
    };
    let cut = |bytes: &[u8]| bytes[..bytes.len() - 1].to_vec();
    let other_head = head_name(&log.folder, 2);
    let bad: [(&str, Changes, i64); 5] = [
        (
            "a changed head",
            [(head.as_str(), Some(changed(&whole[&head])))].into(),
            0,
        ),
        (
            "swapped parts",
            [
                (parts[0].as_str(), Some(whole[parts[1]].clone())),
                (parts[1].as_str(), Some(whole[parts[0]].clone())),
            ]
            .into(),
            0,
        ),
        (
            "a head at another number",
            [(other_head.as_str(), Some(whole[&head].clone()))].into(),
            0,
        ),
        (
            "a cut part",
            [(parts[1].as_str(), Some(cut(&whole[parts[1]])))].into(),
            1,
        ),
        ("a missing part", [(parts[2].as_str(), None)].into(), 2),
    ];
    for (what, objects, taken) in bad {
        for (name, bytes) in &objects {
            server.set_object(name, bytes.clone());
        }
        let error = fails(&mut log.syncer(&joining));
        assert!(
            matches!(error, Error::Sync(SyncError::Damaged)),
            "{what}: {error:?}"
        );
        let (seen, _, taken_now) = place(&joining);
        assert_eq!((seen, taken_now), (0, taken), "{what}");
        if taken == 0 {
            assert_eq!(copy(&joining.file), before, "{what}");
        }
        for name in objects.keys() {
            server.set_object(name, whole.get(*name).cloned());
        }
    }
    log.syncer(&joining).round().unwrap();
    syncer.round().unwrap();
    same(&first, &joining);
}

/// The new bytes of some objects of the storage, or `None` for an object that goes.
type Changes<'a> = HashMap<&'a str, Option<Vec<u8>>>;

/// The bytes of the id `hex` of the name of a part.
fn hex_id(hex: &str) -> [u8; 16] {
    let byte = |at: usize| u8::from_str_radix(&hex[2 * at..2 * at + 2], 16).unwrap();
    std::array::from_fn(byte)
}

/// A storage that was emptied, put back to an older state, or that has another entry at the place of the last
/// one that a device took, is found at the next send and at a start. Sync stops with `SyncError::Lost`, sends
/// nothing, and changes no notes.
#[test]
fn a_storage_that_lost_entries_stops_the_sync() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let ([first, second], [mut syncer, mut other], page) = two_devices(&log);
    let older = server.objects();
    block_on(PagesService::new(&first.db).rename(page, "Trip 2")).unwrap();
    syncer.round().unwrap();
    other.round().unwrap();
    let newer = server.objects();
    let put_back = |objects: &HashMap<String, Vec<u8>>| {
        for name in server.objects().keys() {
            server.set_object(name, None);
        }
        for (name, bytes) in objects {
            server.set_object(name, Some(bytes.clone()));
        }
    };
    let lost = |syncer: &mut Syncer, device: &Device| {
        let (notes, made) = (copy(&device.file), server.made().len());
        let error = fails(syncer);
        assert!(matches!(error, Error::Sync(SyncError::Lost)), "{error:?}");
        assert_eq!(copy(&device.file), notes);
        assert_eq!(server.made().len(), made);
    };

    // An older state: the next send, and the start of a device with nothing to send.
    put_back(&older);
    block_on(PagesService::new(&first.db).rename(page, "Trip 3")).unwrap();
    lost(&mut syncer, &first);
    lost(&mut log.syncer(&second), &second);

    // Another entry at the place of the last one.
    let (seen, ..) = place(&second);
    let last = crate::sync::log::entry_name(&log.folder, seen);
    let before = crate::sync::log::entry_name(&log.folder, seen - 1);
    put_back(&newer);
    server.set_object(&last, Some(newer[&before].clone()));
    lost(&mut log.syncer(&second), &second);

    // An empty storage.
    put_back(&HashMap::new());
    lost(&mut log.syncer(&first), &first);
    lost(&mut log.syncer(&second), &second);

    // The storage is whole again, and sync goes on.
    put_back(&newer);
    log.syncer(&first).round().unwrap();
    log.syncer(&second).round().unwrap();
    same(&first, &second);
    assert_eq!(title(&second, page), "Trip 3");
}

/// A send of many pages, each in the page after it in the list, goes in several entries and in several parts
/// of a copy, each page after its parent. A device with notes of its own joins from the copy, and a device
/// that turns sync off and on again joins with the same notes. No page comes two times, and a change made
/// after the start of sync reaches the other devices.
#[test]
fn many_pages_go_in_parts_and_a_device_with_notes_joins() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let (first, from_log) = (device(), device());
    let pages = PagesService::new(&first.db);
    let mut syncer = log.syncer(&first);
    syncer.copy_every(3);
    syncer.start().unwrap();
    syncer.round().unwrap();
    log.syncer(&from_log).round().unwrap();

    // Each page goes into the page made after it, thus the order of the keys puts each child first.
    let title = "Long ".repeat(140_000);
    let made: Vec<PageId> = (0..12)
        .map(|_| block_on(pages.add(&title, vec![])).unwrap())
        .collect();
    for pair in made.windows(2) {
        first
            .file
            .execute(
                "UPDATE page SET parent_id = ?2 WHERE id = ?1",
                (pair[0].0, pair[1].0),
            )
            .unwrap();
    }
    assert!(syncer.round().unwrap().sent >= 3);
    syncer.wait_copy().unwrap();
    assert!(log.syncer(&from_log).round().unwrap().received >= 3);
    same(&first, &from_log);

    let mine = device();
    let own = block_on(PagesService::new(&mine.db).add("Mine", vec!["Milk".into()])).unwrap();
    let mut joiner = log.syncer(&mine);
    joiner.round().unwrap();
    assert!(place(&mine).2 >= 3, "{:?}", place(&mine));
    syncer.round().unwrap();
    same(&first, &mine);
    assert_eq!(super::super::tests::title(&first, own), "Mine");

    // The first device turns sync off and on, and joins again with the same notes.
    let count = |device: &Device| -> i64 {
        let sql = "SELECT count(*) FROM page";
        device.file.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    let pages_before = count(&first);
    drop(syncer);
    let sync = SyncService::new(&first.db);
    block_on(sync.turn_off()).unwrap();
    block_on(sync.turn_on()).unwrap();
    block_on(pages.rename(made[0], "Renamed after the start")).unwrap();
    let mut syncer = log.syncer(&first);
    syncer.round().unwrap();
    joiner.round().unwrap();
    syncer.round().unwrap();
    assert_eq!(count(&first), pages_before);
    same(&first, &mine);
    assert_eq!(
        super::super::tests::title(&mine, made[0]),
        "Renamed after the start"
    );
}
