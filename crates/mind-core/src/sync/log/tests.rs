//! What: This file is responsible for the tests of the log: devices that send and receive, a device that
//! joins, and stops at each step.
//! Why: devices that end with different notes, a lost change, or a change that comes two times can be
//! repaired only by hand.
//! How: each device is a database file of its own with its own `Syncer`, as after a start of the app. The
//! tests use the server of the test program, and with `MIND_TEST_S3` a real S3 server also. A new `Syncer`
//! after an error is a restart. A trigger that raises an error is a full disk.

use std::{collections::BTreeMap, env, path::PathBuf, time::Duration};

use futures_executor::block_on;
use rusqlite::Connection;
use uuid::Uuid;

use super::{Round, Syncer};
use crate::{
    AssetsService, Database, Error, PageId, PagesService,
    sync::{
        Key, Storage, SyncError,
        random_tests::{Notes, png},
        test_server::{Fault, TestServer},
        tests::{Folder, FullCopy, all_unsent, copy, open},
    },
};

/// A device with sync on.
pub(super) struct Device {
    pub(super) db: Database,
    /// Another connection to the file, for the checks.
    pub(super) file: Connection,
    pub(super) path: PathBuf,
    _folder: Folder,
}

pub(super) fn device() -> Device {
    let (folder, db, file) = open();
    Device {
        path: folder.0.join("mind.db"),
        db,
        file,
        _folder: folder,
    }
}

/// A log that no other test uses.
pub(super) struct Log {
    pub(super) storage: Storage,
    pub(super) key: Key,
    pub(super) folder: String,
}

impl Log {
    pub(super) fn new(storage: Storage) -> Self {
        Self {
            storage,
            key: Key::new(),
            folder: format!("test/{}", Uuid::now_v7()),
        }
    }

    pub(super) fn syncer(&self, device: &Device) -> Syncer {
        Syncer::open(&device.path, &self.storage, self.key.clone(), &self.folder).unwrap()
    }
}

/// The storages to test.
pub(super) fn storages() -> Vec<Storage> {
    let here = TestServer::start().storage();
    let real = env::var("MIND_TEST_S3").ok().map(|address| Storage {
        address,
        ..here.clone()
    });
    [here].into_iter().chain(real).collect()
}

/// Checks that two devices have the same notes, and the same bytes of each picture that both have. A
/// picture that one device removed stays on the other, because a removal of a picture does not sync. The
/// blocks must be the same, thus no block of either device uses such a picture.
#[track_caller]
pub(super) fn same(one: &Device, other: &Device) {
    let (one_bytes, other_bytes) = (pictures(one), pictures(other));
    let (mut one, mut other) = (copy(&one.file), copy(&other.file));
    let both = |key: &(&str, String), there: &FullCopy| key.0 != "asset" || there.contains_key(key);
    let (one_copy, other_copy) = (one.clone(), other.clone());
    one.retain(|key, _| both(key, &other_copy));
    other.retain(|key, _| both(key, &one_copy));
    assert_eq!(one, other);
    for (key, bytes) in &one_bytes {
        if let Some(other) = other_bytes.get(key) {
            assert!(bytes == other, "the picture {key} differs");
        }
    }
}

/// The bytes of each picture of `device`, by key.
pub(super) fn pictures(device: &Device) -> BTreeMap<String, Vec<u8>> {
    let mut rows = device
        .file
        .prepare("SELECT hex(id), bytes FROM asset")
        .unwrap();
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

/// The title of `page` on `device`.
pub(super) fn title(device: &Device, page: PageId) -> String {
    let sql = "SELECT title FROM page WHERE id = ?1";
    device
        .file
        .query_row(sql, [page.0], |row| row.get(0))
        .unwrap()
}

/// Random edits on two devices, as the user and as an assistant, through each service. Each device sends,
/// and the other receives. The second device joins after the first one has notes. Both end with the same
/// notes, and nothing to send.
#[test]
fn two_devices_end_with_the_same_notes() {
    for storage in storages() {
        for seed in 0..6 {
            let log = Log::new(storage.clone());
            let devices = [device(), device()];
            let mut notes = [
                Notes::new(&devices[0].db, seed),
                Notes::new(&devices[1].db, seed + 1000),
            ];
            notes[0].start();
            let mut syncers = [log.syncer(&devices[0]), log.syncer(&devices[1])];
            syncers[0].start().unwrap();
            // The entries that each device made, and the entries that it took.
            let (mut made, mut taken) = ([0; 2], [0; 2]);
            for turn in 0..8 {
                let (this, other) = (turn % 2, 1 - turn % 2);
                // The second device joins in turn 1, before its first edit.
                for _ in 0..(if turn == 1 { 0 } else { 15 }) {
                    let result = notes[this].edit();
                    // A refused edit, such as a page that went, changes nothing. A failed write is a bug.
                    let failed = matches!(result, Err(Error::Database(_) | Error::DatabaseStopped));
                    assert!(!failed, "seed {seed}: {result:?}");
                }
                for device in [this, other] {
                    let round = syncers[device].round().unwrap();
                    made[device] += round.sent;
                    taken[device] += round.received;
                    assert_eq!(all_unsent(&devices[device].db), [], "seed {seed}");
                }
                (notes[other].pages, notes[other].databases) =
                    (notes[this].pages.clone(), notes[this].databases.clone());
            }
            // The last round of the second device can have sent rows that moved out of the way.
            taken[0] += syncers[0].round().unwrap().received;
            assert_eq!(taken, [made[1], made[0]], "seed {seed}");
            same(&devices[0], &devices[1]);
        }
    }
}

/// A device that joins gets all the notes, also a send of many entries. A wrong key and a folder with no
/// log are refused, and the device takes nothing.
#[test]
fn a_device_that_joins_gets_all_the_notes() {
    for storage in storages() {
        let (log, first) = (Log::new(storage.clone()), device());
        let pages = PagesService::new(&first.db);
        // Each line is too long for the entry of the one before.
        let lines = (0..3)
            .map(|line| line.to_string().repeat(3 * 1024 * 1024))
            .collect();
        let page = block_on(pages.add("Trip", lines)).unwrap();
        block_on(AssetsService::new(&first.db).add_to_page(page, png(3))).unwrap();
        let mut syncer = log.syncer(&first);
        syncer.start().unwrap();
        let sent = syncer.round().unwrap();
        assert!(sent.sent >= 3, "{sent:?}");

        // A new device has its own person.
        let joining = device();
        let before = copy(&joining.file);
        let (storage, folder) = (&log.storage, &log.folder);
        let wrong_key = Syncer::open(&joining.path, storage, Key::new(), folder).unwrap();
        let no_log = Syncer::open(&joining.path, storage, log.key.clone(), "test/none").unwrap();
        for (mut syncer, wanted) in [(wrong_key, "Damaged"), (no_log, "NotStarted")] {
            let error = syncer.round().unwrap_err();
            assert!(format!("{error:?}").contains(wanted), "{error:?}");
        }
        assert_eq!(copy(&joining.file), before);

        let got = log.syncer(&joining).round().unwrap();
        assert_eq!(
            got,
            Round {
                received: sent.sent,
                sent: 1
            }
        );
        assert_eq!(
            syncer.round().unwrap(),
            Round {
                received: 1,
                sent: 0
            }
        );
        same(&first, &joining);
        assert_eq!(title(&joining, page), "Trip");
    }
}

/// Two devices that agree on a page, each with its `Syncer`.
pub(super) fn two_devices(log: &Log) -> ([Device; 2], [Syncer; 2], PageId) {
    let devices = [device(), device()];
    let pages = PagesService::new(&devices[0].db);
    let page = block_on(pages.add("Trip", vec!["Tea at 4".into()])).unwrap();
    let mut syncers = [log.syncer(&devices[0]), log.syncer(&devices[1])];
    syncers[0].start().unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    // The person of the second device.
    syncers[0].round().unwrap();
    (devices, syncers, page)
}

/// A stop at each step of a send or a receive: a cut connection before and after the upload, a busy storage,
/// a full disk after the upload and in the receive, and a cut in a download. Each time, the next round after
/// a restart goes on where it stopped. Nothing is lost, and nothing comes two times.
#[test]
fn a_stop_at_any_step_loses_nothing_and_sends_nothing_twice() {
    let server = TestServer::start();
    let log = Log::new(server.storage());
    let ([first, second], [mut syncer, mut other], page) = two_devices(&log);
    let pages = PagesService::new(&first.db);
    // A round gets the next entry, checks the last one that it took, and then makes the next one.
    let get = Fault::Wait(Duration::ZERO);
    let stops = [
        (Fault::CutBefore, 1),
        (Fault::CutAfter, 0),
        (Fault::Answer(503, "SlowDown"), 1),
    ];
    for (turn, (fault, sent)) in stops.into_iter().enumerate() {
        block_on(pages.rename(page, &format!("Trip {turn}"))).unwrap();
        server.fail([get, get, fault]);
        let error = syncer.round().unwrap_err();
        assert!(
            matches!(&error, Error::Sync(error) if error.passes()),
            "{error:?}"
        );
        syncer = log.syncer(&first);
        assert_eq!(syncer.round().unwrap().sent, sent, "{fault:?}");
        assert_eq!(all_unsent(&first.db), []);
        assert_eq!(
            other.round().unwrap(),
            Round {
                received: 1,
                sent: 0
            }
        );
        same(&first, &second);
    }

    // The storage hides the entry of the other device two times. The round stops with an error that
    // passes, and the next round takes the entry and sends.
    block_on(PagesService::new(&second.db).rename(page, "Trip 4")).unwrap();
    other.round().unwrap();
    block_on(pages.add("Plan", vec![])).unwrap();
    let hidden = Fault::Answer(404, "NoSuchKey");
    server.fail([hidden, get, get, hidden]);
    let error = syncer.round().unwrap_err();
    assert!(
        matches!(error, Error::Sync(SyncError::Busy(412))),
        "{error:?}"
    );
    assert_eq!(
        syncer.round().unwrap(),
        Round {
            received: 1,
            sent: 1
        }
    );
    other.round().unwrap();
    same(&first, &second);

    // A full disk after the upload: the entry is there, and the rows are not agreed.
    let full_disk = |device: &Device, table: &str, on: bool| {
        let sql = match on {
            true => format!(
                "CREATE TRIGGER full_disk BEFORE DELETE ON {table} \
                 BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END"
            ),
            false => "DROP TRIGGER full_disk".into(),
        };
        device.file.execute_batch(&sql).unwrap();
    };
    block_on(pages.rename(page, "Trip 3")).unwrap();
    full_disk(&first, "sync_row", true);
    assert!(matches!(syncer.round(), Err(Error::Database(_))));
    full_disk(&first, "sync_row", false);
    assert_eq!(all_unsent(&first.db).len(), 1);
    syncer = log.syncer(&first);
    assert_eq!(syncer.round().unwrap(), Round::default());
    assert_eq!(all_unsent(&first.db), []);

    // A full disk in the receive writes nothing, and a cut download takes nothing.
    second
        .file
        .execute_batch(
            "CREATE TRIGGER full_disk BEFORE UPDATE ON page \
             BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END",
        )
        .unwrap();
    assert!(matches!(other.round(), Err(Error::Database(_))));
    assert_eq!(title(&second, page), "Trip 4");
    full_disk(&second, "", false);
    server.fail([Fault::CutAfter]);
    assert!(matches!(
        other.round(),
        Err(Error::Sync(SyncError::Offline(_)))
    ));
    other = log.syncer(&second);
    assert_eq!(
        other.round().unwrap(),
        Round {
            received: 1,
            sent: 0
        }
    );
    same(&first, &second);
    assert_eq!(title(&second, page), "Trip 3");
}

/// Both devices change different pages offline. Each round takes the change of the other device, and both
/// end with the same notes.
#[test]
fn changes_of_different_pages_on_both_devices_meet() {
    let log = Log::new(TestServer::start().storage());
    let ([first, second], [mut syncer, mut other], page) = two_devices(&log);
    block_on(PagesService::new(&first.db).rename(page, "Trip A")).unwrap();
    let plan = block_on(PagesService::new(&second.db).add("Plan", vec!["Milk".into()])).unwrap();
    assert_eq!(
        syncer.round().unwrap(),
        Round {
            received: 0,
            sent: 1
        }
    );
    assert_eq!(
        other.round().unwrap(),
        Round {
            received: 1,
            sent: 1
        }
    );
    assert_eq!(
        syncer.round().unwrap(),
        Round {
            received: 1,
            sent: 0
        }
    );
    same(&first, &second);
    assert_eq!(
        (title(&second, page), title(&first, plan)),
        ("Trip A".into(), "Plan".into())
    );
}
