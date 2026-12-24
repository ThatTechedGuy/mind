//! What: This file is responsible for the tests of the pictures of the sync: their order before the
//! entries, what the storage can see, a bad line, requests at the same time, and a picture that comes back.
//! Why: a device that shows a page with no picture, a picture that the storage can read, or a large picture
//! that never arrives is a fault that the user sees and cannot repair.
//! How: devices and logs as in the tests of the log, with the server of the test program, which can cut,
//! change, swap, or remove an object. The tests that need no fault also run against a real S3 server.

use std::time::Duration;

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Picture};
use rusqlite::Connection;

use super::{HEAD, Head, PART};
use crate::{
    AssetsService, Error, MAX_ASSET_BYTES, PagesService,
    sync::{
        SyncError,
        log::tests::{Log, device, pictures, same, storages, title, two_devices},
        rows::{Row, mark_agreed},
        test_server::{Fault, TestServer},
        tests::{FullCopy, all_unsent, copy},
    },
};

/// A PNG picture of `size` bytes, whose bytes after the head come from `seed`.
fn photo(seed: u64, size: usize) -> Vec<u8> {
    let mut bytes = crate::sync::random_tests::png(4);
    let mut state = seed | 1;
    while bytes.len() < size {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bytes.extend_from_slice(&state.to_le_bytes());
    }
    bytes.truncate(size);
    bytes
}

/// The data of `copy` but the pictures, which a device keeps when the rest fails.
fn without_pictures(mut copy: FullCopy) -> FullCopy {
    copy.retain(|key, _| key.0 != "asset");
    copy
}

/// A picture goes to the storage before the entry with the page that shows it, and the first object of a
/// large picture after its parts. A device that joins gets the pictures and the page. The storage has no
/// picture, no format, and no id. A swapped, changed, or missing object is refused, and the device that
/// joins then shows no page.
#[test]
fn a_picture_goes_before_its_page_and_the_storage_cannot_read_or_swap_it() {
    let server = TestServer::start();
    for storage in [server.storage()]
        .into_iter()
        .chain(storages().into_iter().skip(1))
    {
        let log = Log::new(storage.clone());
        let first = device();
        let pages = PagesService::new(&first.db);
        let page = block_on(pages.add("Trip", vec!["Tea at 4".into()])).unwrap();
        // A small picture, one in three parts, and one that is just too large to go with no 100-continue.
        for (seed, size) in [(1, 1000), (2, 2 * PART + 5), (3, 70 * 1024)] {
            block_on(AssetsService::new(&first.db).add_to_page(page, photo(seed, size))).unwrap();
        }
        let mut syncer = log.syncer(&first);
        syncer.start().unwrap();
        syncer.round().unwrap();
        let second = device();
        log.syncer(&second).round().unwrap();
        // The person of the second device.
        syncer.round().unwrap();
        same(&first, &second);
        assert_eq!(pictures(&second).len(), 3);
        if storage.address != server.storage().address {
            continue;
        }

        let made = server.made();
        let entry = made
            .iter()
            .position(|name| name.ends_with("/log/1"))
            .unwrap();
        let objects: Vec<&String> = made
            .iter()
            .filter(|name| name.contains("/pictures/"))
            .collect();
        assert_eq!(objects.len(), 6, "{objects:?}");
        assert!(objects.iter().all(|name| made[..entry].contains(name)));
        let at = |name: &str| made.iter().position(|made| made == name).unwrap();
        let firsts: Vec<&String> = objects
            .iter()
            .copied()
            .filter(|name| !name.contains('.'))
            .collect();
        let large = firsts
            .iter()
            .find(|name| made.contains(&format!("{name}.1")))
            .unwrap();
        for part in 1..=3 {
            assert!(at(&format!("{large}.{part}")) < at(large));
        }
        let all = server.objects();
        let found =
            |bytes: &[u8], part: &[u8]| bytes.windows(part.len()).any(|window| window == part);
        for (key, picture) in pictures(&first) {
            for (name, bytes) in &all {
                assert!(!name.contains(&key) && !name.contains(&key.to_lowercase()));
                assert!(!found(bytes, b"\x89PNG\r\n\x1a\n") && !found(bytes, &picture[100..164]));
            }
        }

        // Each case runs on a new device, which has no picture yet.
        let smalls: Vec<&&String> = firsts.iter().filter(|name| **name != *large).collect();
        let (one, two, part) = (smalls[0].as_str(), smalls[1].as_str(), format!("{large}.2"));
        let mut changed = all[&part].clone();
        changed[100] ^= 1;
        let first_part = format!("{large}.1");
        let cases = [
            vec![(one, Some(all[two].clone())), (two, Some(all[one].clone()))],
            vec![
                (first_part.as_str(), Some(all[&part].clone())),
                (part.as_str(), Some(all[&first_part].clone())),
            ],
            vec![(part.as_str(), Some(changed))],
            vec![(part.as_str(), None)],
        ];
        for case in cases {
            for (name, bytes) in &case {
                server.set_object(name, bytes.clone());
            }
            let third = device();
            let before = without_pictures(copy(&third.file));
            let error = log.syncer(&third).round().unwrap_err();
            assert!(
                matches!(error, Error::Sync(SyncError::Damaged)),
                "{error:?}"
            );
            assert_eq!(without_pictures(copy(&third.file)), before);
            for (name, _) in &case {
                server.set_object(name, Some(all[*name].clone()));
            }
        }
        let third = device();
        log.syncer(&third).round().unwrap();
        syncer.round().unwrap();
        same(&first, &third);
    }
}

/// A picture of 20 MB goes up and comes down over a line that stops again and again. Each stop is a
/// restart, and the next round goes on. Nothing is lost, and no part goes up two times. The other device
/// keeps each part that came, and shows the line of the picture with its picture.
#[test]
fn a_large_picture_over_a_bad_line_arrives() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let ([first, second], [mut syncer, mut other], page) = two_devices(&log);
    let picture = photo(7, MAX_ASSET_BYTES);
    block_on(AssetsService::new(&first.db).add_to_page(page, picture.clone())).unwrap();
    // A round first gets the next entry.
    let get = Fault::Wait(Duration::ZERO);
    let line = [
        get,
        Fault::CutInside(PART / 2),
        Fault::CutBefore,
        get,
        Fault::CutAfter,
        Fault::Answer(503, "SlowDown"),
        get,
        Fault::CutInside(PART),
        Fault::CutInside(10),
    ];
    server.fail(line);
    let mut stops = 0;
    while let Err(error) = syncer.round() {
        assert!(
            matches!(&error, Error::Sync(error) if error.passes()),
            "{error:?}"
        );
        stops += 1;
        assert!(stops < 20, "the picture does not arrive");
        syncer = log.syncer(&first);
    }
    assert!(stops >= 2, "{stops}");
    assert_eq!(all_unsent(&first.db), []);
    let mut made = server.made();
    made.sort();
    let count = made.len();
    made.dedup();
    assert_eq!(made.len(), count, "an object went two times");

    // The entry and the first object come, and then the line cuts the gets of the parts, which run at the same
    // time. Each part that came stays, and the round ends with the whole picture.
    server.take_faults();
    let cuts = [
        Fault::CutInside(PART / 3),
        Fault::CutAfter,
        Fault::Answer(500, "InternalError"),
    ];
    server.fail([get, get].into_iter().chain(cuts));
    other.round().unwrap();
    assert_eq!(server.take_faults(), 0, "a cut did not come");
    let sql = "SELECT count(*) FROM block WHERE asset IS NOT NULL";
    let shows: i64 = second.file.query_row(sql, [], |row| row.get(0)).unwrap();
    assert_eq!(shows, 1);
    same(&first, &second);
    assert!(pictures(&second).values().any(|bytes| *bytes == picture));
}

/// Several pictures go up and come down at the same time.
#[test]
fn several_pictures_go_up_and_come_down_at_the_same_time() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let first = device();
    let page = block_on(PagesService::new(&first.db).add("Album", vec![])).unwrap();
    for seed in 0..12 {
        block_on(AssetsService::new(&first.db).add_to_page(page, photo(seed, 100_000))).unwrap();
    }
    let mut syncer = log.syncer(&first);
    syncer.start().unwrap();
    // Each request waits a little, as on a real line.
    server.fail([Fault::Wait(Duration::from_millis(20)); 200]);
    server.most_open();
    syncer.round().unwrap();
    assert!(server.most_open() >= 4);
    let second = device();
    log.syncer(&second).round().unwrap();
    assert!(server.most_open() >= 4);
    syncer.round().unwrap();
    same(&first, &second);
    assert_eq!(pictures(&second).len(), 12);
}

/// A device removes a picture that none of its blocks uses, and the other device uses it again: in a new
/// line, and in a page that the first device deleted and the other one changed. The picture comes back from
/// the storage, and both devices end with it.
#[test]
fn a_removed_picture_comes_back_from_the_storage() {
    for storage in storages() {
        let log = Log::new(storage);
        let ([first, second], [mut syncer, mut other], page) = two_devices(&log);
        let pages = PagesService::new(&first.db);
        let remove = |page| {
            let pages = PagesService::new(&second.db);
            block_on(pages.trash(vec![page])).unwrap();
            block_on(pages.delete(page)).unwrap();
            let removed = block_on(AssetsService::new(&second.db).remove_unused()).unwrap();
            assert_eq!(removed, 1);
        };

        let album = block_on(pages.add("Album", vec![])).unwrap();
        let photo_one = photo(1, 5000);
        let one = block_on(AssetsService::new(&first.db).add_to_page(album, photo_one)).unwrap();
        syncer.round().unwrap();
        other.round().unwrap();
        remove(album);
        other.round().unwrap();
        syncer.round().unwrap();
        let kind = BlockKind::Image(Picture::new(one.id, one.size));
        let block = Block::new(BlockId::new(), String::new()).with_kind(kind, 0);
        block_on(pages.save_blocks(page, vec![(block, None)], vec![])).unwrap();
        syncer.round().unwrap();
        other.round().unwrap();
        same(&first, &second);
        assert_eq!(pictures(&second).len(), 1);

        let garden = block_on(pages.add("Garden", vec!["Roses".into()])).unwrap();
        let photo_two = photo(2, PART + 1);
        block_on(AssetsService::new(&first.db).add_to_page(garden, photo_two)).unwrap();
        syncer.round().unwrap();
        other.round().unwrap();
        remove(garden);
        block_on(pages.rename(garden, "Garden 2")).unwrap();
        syncer.round().unwrap();
        other.round().unwrap();
        syncer.round().unwrap();
        same(&first, &second);
        assert_eq!(title(&second, garden), "Garden 2");
        assert_eq!(pictures(&second).len(), 2);
    }
}

/// The app removes a picture while its row goes up, such as at its start. The row then becomes agreed, but a
/// removal of a picture does not sync, thus no send removes it on the other devices.
#[test]
fn a_picture_that_goes_during_its_send_sends_no_removal() {
    let first = device();
    let pages = PagesService::new(&first.db);
    let page = block_on(pages.add("Trip", vec![])).unwrap();
    block_on(AssetsService::new(&first.db).add_to_page(page, photo(1, 1000))).unwrap();
    let read: Vec<Row> = all_unsent(&first.db)
        .into_iter()
        .map(|change| change.row)
        .collect();
    block_on(pages.trash(vec![page])).unwrap();
    block_on(pages.delete(page)).unwrap();
    assert_eq!(
        block_on(AssetsService::new(&first.db).remove_unused()).unwrap(),
        1
    );
    block_on(
        first
            .db
            .write(move |db: &Connection| Ok(mark_agreed(db, &read)?)),
    )
    .unwrap();
    let left = all_unsent(&first.db);
    assert!(
        left.iter().all(|change| change.row.table.name != "asset"),
        "{left:?}"
    );
}

/// The head comes back exactly. A picture of `PART` bytes is in the first object, and one more byte makes
/// two parts. A cut, a wrong length, a newer version, and a size that this Mind cannot keep are refused.
#[test]
fn a_head_gives_back_its_picture() {
    let head = Head {
        format: 3,
        size: PART,
    };
    let picture = vec![7; PART];
    let text = [head.encode(), picture.clone()].concat();
    assert_eq!(Head::decode(&text).unwrap(), (head, &picture[..]));
    assert_eq!(head.parts(), 0);
    let large = Head {
        size: PART + 1,
        ..head
    };
    assert_eq!((large.parts(), large.range(2)), (2, PART..PART + 1));
    assert_eq!(Head::decode(&large.encode()).unwrap().0, large);
    for end in [0, 1, HEAD - 1, HEAD, text.len() - 1] {
        assert!(matches!(
            Head::decode(&text[..end]),
            Err(SyncError::Damaged)
        ));
    }
    assert!(Head::decode(&[large.encode(), vec![1]].concat()).is_err());
    let mut newer = text.clone();
    newer[0] = 2;
    assert!(matches!(Head::decode(&newer), Err(SyncError::NewerFormat)));
    let huge = Head {
        size: MAX_ASSET_BYTES + 1,
        ..large
    };
    assert!(matches!(
        Head::decode(&huge.encode()),
        Err(SyncError::NewerFormat)
    ));
    assert_eq!(head.encode().len(), HEAD);
}
