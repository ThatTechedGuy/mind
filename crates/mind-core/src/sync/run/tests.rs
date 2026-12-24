//! What: This file is responsible for the tests of the loop of sync: when it runs a round, the state that it
//! shows, and two devices with a loop each.
//! Why: a loop that waits too long makes the other device late. A loop that does not wait sends a request at
//! each tick to a storage that is offline. A loop that does not stop sends the notes after sync went off.
//! How: the rules of the wait get exact times. The loops run on real threads against the server of the test
//! program, and with `MIND_TEST_S3` a real S3 server also. A channel gets their states.

use std::{
    env,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

use futures_executor::block_on;
use rusqlite::Connection;

use super::{FIRST_WAIT, LONGEST_WAIT, SyncLoop, SyncState, TICK, Timing, wait_after};
use crate::{
    Database, Error, PageId, PagesService, SetupCode, SyncError, SyncService,
    sync::{
        Storage,
        test_server::{Fault, TestServer},
        tests::Folder,
    },
};

/// The plan of the rounds: a look every 2 s, a round 1 s after a change, longer waits after each failure
/// that passes, and no round after another failure until "Try again".
#[test]
fn the_rounds_come_when_planned() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut timing = Timing::new(start);
    assert!(timing.due(start) && timing.shows_work());

    assert_eq!(timing.after(Ok(()), start), SyncState::Synced);
    assert!(!timing.due(at(1999)) && timing.due(at(2000)) && !timing.shows_work());
    // A change comes 1 s later than now, and the look waits for no change.
    timing.changed(at(500));
    assert!(!timing.due(at(1499)) && timing.due(at(1500)) && timing.shows_work());
    timing.after(Ok(()), at(1500));
    timing.changed(at(3000));
    assert_eq!(timing.next, Some(at(3500)), "the look comes first");

    let offline = || Err(Error::Sync(SyncError::Busy(503)));
    let mut waits = Vec::new();
    for failure in 0..10 {
        let now = at(10_000 + failure);
        let SyncState::Offline { retry_in, reason } = timing.after(offline(), now) else {
            panic!("a busy storage is offline");
        };
        assert!(reason.contains("busy"), "{reason}");
        assert_eq!(timing.next, Some(now + retry_in));
        waits.push(retry_in.as_secs());
    }
    assert_eq!(waits, [2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
    assert_eq!(wait_after(u32::MAX), LONGEST_WAIT);
    // A change does not cut the wait, and the icon keeps "Offline" during the try.
    let next = timing.next;
    timing.changed(at(10_100));
    assert_eq!(timing.next, next);
    assert!(!timing.shows_work());
    assert_eq!(timing.after(Ok(()), at(20_000)), SyncState::Synced);
    assert_eq!(timing.failures, 0);

    let state = timing.after(Err(Error::Sync(SyncError::WrongKeys)), at(30_000));
    assert!(matches!(state, SyncState::Failed { reason } if reason.contains("access key")));
    assert!(!timing.due(at(10_000_000)));
    assert_eq!(timing.wait(at(30_000)), TICK);
    timing.changed(at(30_100));
    assert!(!timing.due(at(10_000_000)), "only Try again goes on");
    timing.try_again(at(40_000));
    assert!(timing.due(at(40_000)) && timing.shows_work());
    assert_eq!(timing.wait(at(40_000)), Duration::ZERO);
}

/// A device with its notes, its loop, and the states of the loop.
struct Device {
    db: Database,
    path: PathBuf,
    states: Receiver<SyncState>,
    sync: Option<SyncLoop>,
    _folder: Folder,
}

impl Device {
    /// A new device that starts sync with `code`, as the app does: check, then turn on, then the loop.
    fn new(code: &SetupCode, first: bool) -> Self {
        let folder = Folder(env::temp_dir().join(format!("mind-run-{}", uuid::Uuid::now_v7())));
        let path = folder.0.join("mind.db");
        let db = Database::open(&path).unwrap();
        let service = SyncService::new(&db);
        block_on(service.check(code, first)).unwrap();
        block_on(service.turn_on()).unwrap();
        let (tell, states) = mpsc::channel();
        let sync = SyncLoop::start(path.clone(), code.clone(), move |state| {
            let _ = tell.send(state);
        });
        Self {
            db,
            path,
            states,
            sync: Some(sync),
            _folder: folder,
        }
    }

    /// Waits up to `limit` for a state that `wanted` takes, and returns it.
    #[track_caller]
    fn wait_for(&self, limit: Duration, wanted: impl Fn(&SyncState) -> bool) -> SyncState {
        let end = Instant::now() + limit;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let state = self
                .states
                .recv_timeout(left)
                .expect("the state comes in time");
            if wanted(&state) {
                return state;
            }
        }
    }

    /// The title of `page`, or `None` when the device does not have it.
    fn title(&self, page: PageId) -> Option<String> {
        let file = Connection::open(&self.path).unwrap();
        let sql = "SELECT title FROM page WHERE id = ?1";
        file.query_row(sql, [page.0], |row| row.get(0)).ok()
    }

    /// Waits up to `limit` until `page` has `title`, and returns the time that it took.
    #[track_caller]
    fn wait_for_title(&self, page: PageId, title: &str, limit: Duration) -> Duration {
        let start = Instant::now();
        while self.title(page).as_deref() != Some(title) {
            assert!(
                start.elapsed() < limit,
                "{title:?} did not come in {limit:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        start.elapsed()
    }
}

/// The storages to test.
fn storages() -> Vec<Storage> {
    let here = TestServer::start().storage();
    let real = env::var("MIND_TEST_S3").ok().map(|address| Storage {
        address,
        ..here.clone()
    });
    [here].into_iter().chain(real).collect()
}

/// With both loops on, a new title on one device shows on the other in less than 5 s, in both directions.
/// The icon shows the work of the first round and of a change, and "Synced" after it.
#[test]
fn a_change_reaches_the_other_device_in_less_than_5_seconds() {
    for storage in storages() {
        let code = SetupCode::new(storage);
        let first = Device::new(&code, true);
        let pages = PagesService::new(&first.db);
        let page = block_on(pages.create(None)).unwrap().id();
        block_on(pages.rename(page, "Tea at 4")).unwrap();
        first.wait_for(Duration::from_secs(5), |state| *state == SyncState::Syncing);
        first.wait_for(Duration::from_secs(5), |state| *state == SyncState::Synced);

        let second = Device::new(&SetupCode::parse(&code.text()).unwrap(), false);
        second.wait_for_title(page, "Tea at 4", Duration::from_secs(10));
        second.wait_for(Duration::from_secs(5), |state| *state == SyncState::Synced);

        block_on(pages.rename(page, "Tea at 5")).unwrap();
        let took = second.wait_for_title(page, "Tea at 5", Duration::from_secs(5));
        eprintln!("a change took {took:?}");
        first.wait_for(Duration::from_secs(5), |state| *state == SyncState::Syncing);

        block_on(PagesService::new(&second.db).rename(page, "Tea at 6")).unwrap();
        first.wait_for_title(page, "Tea at 6", Duration::from_secs(5));
    }
}

/// A lost connection shows "Offline", and the loop tries again with longer waits, with no work of the user.
/// A wrong key stops the loop until "Try again". When the loop goes, it sends no more requests.
#[test]
fn offline_passes_and_an_error_waits_for_try_again() {
    let server = TestServer::start();
    let code = SetupCode::new(server.storage());
    let mut device = Device::new(&code, true);
    device.wait_for(Duration::from_secs(5), |state| *state == SyncState::Synced);

    server.fail([Fault::CutBefore; 2]);
    let offline = |state: &SyncState| matches!(state, SyncState::Offline { .. });
    let wait = Duration::from_secs(10);
    let first = device.wait_for(wait, offline);
    let second = device.wait_for(wait, offline);
    let retry = |state| match state {
        SyncState::Offline { retry_in, reason } => {
            assert!(reason.contains("cannot reach"), "{reason}");
            retry_in
        }
        _ => unreachable!(),
    };
    assert_eq!((retry(first), retry(second)), (FIRST_WAIT, FIRST_WAIT * 2));
    device.wait_for(wait, |state| *state == SyncState::Synced);

    // The access key of the storage changes, as when the user revokes it. The loop stops at once.
    server.fail([Fault::Answer(403, "InvalidAccessKeyId")]);
    let failed = device.wait_for(wait, |state| matches!(state, SyncState::Failed { .. }));
    assert!(matches!(failed, SyncState::Failed { reason } if reason.contains("access key")));
    // A fault that stays shows that no request came.
    let no_request = |server: &TestServer| {
        server.fail([Fault::CutBefore]);
        std::thread::sleep(LOOK_TWICE);
        server.take_faults() == 1
    };
    assert!(no_request(&server), "no round after an error");
    device.sync.as_ref().unwrap().try_again();
    device.wait_for(wait, |state| *state == SyncState::Synced);

    device.sync = None;
    // The round that ran at the stop ends.
    std::thread::sleep(LOOK_TWICE);
    assert!(no_request(&server), "no round after the stop");
}

/// Longer than two looks of the loop.
const LOOK_TWICE: Duration = Duration::from_millis(4500);
