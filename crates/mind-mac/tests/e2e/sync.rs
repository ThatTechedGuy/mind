//! What: This file is responsible for testing sync in the app: the setup in Settings, a bucket of Cloudflare
//! R2, a second Mac that joins with the code, a picture that goes to the other Mac, the icon of each state,
//! "Try again", the code after Touch ID, and turn off.
//! Why: the user sets up sync only in the app. A wrong setup must tell why and change no notes, and Mind
//! must not go online for sync while it is off.
//! How: the S3 server of the test program is the storage, and memory is the Keychain. The second Mac is a
//! second database with the sync of the core, as the iPhone app will have it. A fault of the server that
//! stays shows that no request came.

use std::{
    fs,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use futures_executor::block_on;
use futures_util::FutureExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{
    AssetsService, Database, PageId, PagesService, SetupCode, SyncLoop, SyncService,
    test_server::{Fault, TestServer},
};
use mind_mac::services::{
    keychain::MemorySecrets,
    sync::{SyncShown, Syncing},
};
use rusqlite::Connection;

use crate::support::{TempFolder, click, keys, label, open_app_with_secrets, wait_until};

/// The app with a page "Tea at 4", open on the Sync tab, with the Keychain in `secrets`.
pub(crate) fn open_sync_tab(
    folder: &TempFolder,
    secrets: &Arc<MemorySecrets>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, PageId) {
    let db = Database::open(folder.paths().database).unwrap();
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Tea at 4", vec!["Milk first".into()])).unwrap();
    drop((pages, db));
    cx.executor().allow_parking();
    let (window, _) = open_app_with_secrets(folder.paths(), secrets.clone(), cx);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 0u32)).as_deref() == Some("Tea at 4")
    });
    click("open-settings", window, cx);
    click("tab-sync", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("sync-region").is_some() || window.try_find("sync-state").is_some()
    });
    (window, page)
}

/// Types `text` in the field `id` in place of its text.
pub(crate) fn type_in(
    id: &'static str,
    text: &str,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    click(id, window, cx);
    keys(&["cmd-a", "backspace", &format!("'{text}")], window, cx);
}

/// Picks another S3 storage, types the storage of `server` with `change` on it, and clicks "Turn on sync".
fn start(
    server: &TestServer,
    change: impl Fn(&mut mind_core::Storage),
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    let mut storage = server.storage();
    change(&mut storage);
    click("storage-custom", window, cx);
    type_in("sync-address", &storage.address, window, cx);
    type_in("sync-region", &storage.region, window, cx);
    type_in("sync-bucket", &storage.bucket, window, cx);
    type_in("sync-key-id", &storage.key_id, window, cx);
    type_in("sync-secret", &storage.secret, window, cx);
    click("sync-start", window, cx);
}

/// Waits until the Sync tab shows `state`, such as "Synced".
pub(crate) fn wait_for_state(state: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, "sync-state").as_deref() == Some(state)
    });
}

/// Waits until the tab shows the error `error`.
fn wait_for_error(error: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, "sync-error").as_deref() == Some(error)
    });
}

/// The title of `page` in the file `file`.
pub(crate) fn title(file: &Connection, page: PageId) -> Option<String> {
    let sql = "SELECT title FROM page WHERE hex(id) = ?1";
    let id = page.to_string().replace('-', "").to_uppercase();
    file.query_row(sql, [id], |row| row.get(0)).ok()
}

/// The user turns sync on in Settings, and sees the code with the advice to keep it. A second Mac joins with
/// the code and gets the notes. A new page in the app reaches it, and its new title shows in the app in less
/// than 5 s. Before the setup, Mind sends no request to the storage.
#[gpui_kit::test]
fn a_second_mac_joins_with_the_code_and_gets_the_notes(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let (window, page) = open_sync_tab(&folder, &secrets, cx);
    assert!(!window_has(window, cx, "sync-icon"));
    server.fail([Fault::CutBefore]);
    thread::sleep(Duration::from_secs(3));
    assert_eq!(server.take_faults(), 1, "no request while sync is off");

    start(&server, |_| {}, window, cx);
    wait_for_state("Synced", window, cx);
    let code = secrets
        .code
        .lock()
        .unwrap()
        .clone()
        .expect("the code is in the Keychain");
    let shown = cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        [label(window, "sync-code"), label(window, "sync-keep-code")]
    });
    let [shown, keep] = shown.unwrap();
    assert_eq!(shown.as_deref(), Some(code.as_str()));
    assert!(keep.unwrap().contains("password manager"));
    assert_eq!(label_of(window, cx, "sync-icon").as_deref(), Some("Synced"));
    assert!(!in_database(&folder, "mind-secret") && !in_database(&folder, &code));

    let other = TempFolder::new();
    let other_db = Database::open(other.paths().database).unwrap();
    let code = SetupCode::parse(&code).unwrap();
    block_on(SyncService::new(&other_db).check(&code, false)).unwrap();
    block_on(SyncService::new(&other_db).turn_on()).unwrap();
    let _sync = SyncLoop::start(other.paths().database, code, |_| {});
    let other_file = Connection::open(other.paths().database).unwrap();
    wait_until(window, cx, |_| {
        title(&other_file, page).as_deref() == Some("Tea at 4")
    });

    click("settings-close", window, cx);
    click("create-page", window, cx);
    wait_until(window, cx, |_| {
        let sql = "SELECT count(*) FROM page";
        other_file
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap()
            == 2
    });

    block_on(PagesService::new(&other_db).rename(page, "Tea at 5")).unwrap();
    let renamed = Instant::now();
    // The app looks for the changes of other programs on the clock of the test, thus the clock goes on.
    let shows = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_millis(250));
        let rows = label_of(window, cx, ("page-row", 0u32)).into_iter();
        let rows = rows.chain(label_of(window, cx, ("page-row", 1u32)));
        rows.into_iter().any(|row| row == "Tea at 5")
    };
    while !shows(cx) {
        assert!(
            renamed.elapsed() < Duration::from_secs(5),
            "the new title came late"
        );
        thread::sleep(Duration::from_millis(20));
    }
    eprintln!("the new title showed after {:?}", renamed.elapsed());
}

/// Each wrong setup tells what is wrong, and leaves sync off, the Keychain empty, and the notes as they were:
/// empty fields, a text that is no code, a code with no log, wrong keys, no bucket, and a key that cannot list
/// the bucket.
#[gpui_kit::test]
fn a_wrong_setup_tells_why_and_changes_nothing(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let (window, page) = open_sync_tab(&folder, &secrets, cx);

    click("sync-start", window, cx);
    wait_for_error("Fill in the region, the bucket, and both keys.", window, cx);
    click("sync-other", window, cx);
    type_in("sync-join-code", "hello", window, cx);
    click("sync-join", window, cx);
    wait_for_error(
        "This is not a complete setup code of Mind. Copy all of the code again.",
        window,
        cx,
    );
    let no_log = SetupCode::new(server.storage()).text();
    type_in("sync-join-code", &no_log, window, cx);
    click("sync-join", window, cx);
    wait_for_error(
        "The storage has no notes of Mind at this place. Check the setup code.",
        window,
        cx,
    );
    click("sync-first", window, cx);
    start(
        &server,
        |storage| storage.key_id = "other".into(),
        window,
        cx,
    );
    wait_for_error(
        "The storage does not accept the access key or its secret.",
        window,
        cx,
    );
    start(
        &server,
        |storage| storage.bucket = "other".into(),
        window,
        cx,
    );
    wait_for_error("The storage has no bucket with this name.", window, cx);
    server.forbid_listing();
    start(&server, |_| {}, window, cx);
    wait_for_error(
        "The access key must be able to list the bucket, and to read and write its objects.",
        window,
        cx,
    );

    let db = Database::open(folder.paths().database).unwrap();
    assert!(!block_on(SyncService::new(&db).is_on()).unwrap());
    assert_eq!(*secrets.code.lock().unwrap(), None);
    let file = Connection::open(folder.paths().database).unwrap();
    assert_eq!(title(&file, page).as_deref(), Some("Tea at 4"));
    assert!(!window_has(window, cx, "sync-icon"));
}

/// The user picks Cloudflare R2, and gives only the S3 API address of the bucket and the keys. An address with no
/// bucket at its end tells what is missing. Sync then starts, and the code has the bucket and the region `auto`.
#[gpui_kit::test]
fn a_cloudflare_r2_bucket_needs_only_its_address_and_the_keys(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let (window, _) = open_sync_tab(&folder, &secrets, cx);
    click("storage-r2", window, cx);
    for gone in ["sync-region", "sync-bucket", "sync-address"] {
        assert!(!window_has(window, cx, gone), "{gone}");
    }
    let storage = server.storage();
    type_in("sync-r2-address", &storage.address, window, cx);
    type_in("sync-key-id", &storage.key_id, window, cx);
    type_in("sync-secret", &storage.secret, window, cx);
    click("sync-start", window, cx);
    let error = "Fill in the S3 API address with the bucket at its end, and both keys.";
    wait_for_error(error, window, cx);

    let address = format!("{}/mind/", storage.address);
    type_in("sync-r2-address", &address, window, cx);
    click("sync-start", window, cx);
    wait_for_state("Synced", window, cx);
    let code = SetupCode::parse(secrets.code.lock().unwrap().as_ref().unwrap()).unwrap();
    let made = code.storage();
    let made = (
        made.address.as_str(),
        made.region.as_str(),
        made.bucket.as_str(),
    );
    assert_eq!(made, (storage.address.as_str(), "auto", "mind"));
}

/// A second setup while the first one checks the storage is refused at once. Two setups at the same time could
/// join this Mac to one log and show the code of another. The first one ends with sync on and its code in the
/// Keychain.
#[gpui_kit::test]
fn a_second_setup_is_refused_while_the_first_runs(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let db = Database::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let sync = cx.new(|cx| Syncing::new(&db, folder.paths().database, secrets.clone(), cx));
    let started = Instant::now();
    let shown = |cx: &mut TestAppContext| {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the setup did not end"
        );
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(10));
        cx.read(|cx| sync.read(cx).shown().clone())
    };
    while shown(cx) == SyncShown::Loading {}

    let (first, second) = sync.update(cx, |sync, cx| {
        let first = sync.start_new(server.storage(), cx);
        (first, sync.start_new(server.storage(), cx))
    });
    assert!(matches!(second.now_or_never(), Some(Err(_))));
    let first = cx.spawn(async move |_| first.await.unwrap());
    while shown(cx) == SyncShown::Off {}
    cx.run_until_parked();
    let code = first.now_or_never().expect("the first setup ended");
    assert_eq!(secrets.code.lock().unwrap().as_deref(), Some(code.as_str()));
    assert!(block_on(SyncService::new(&db).is_on()).unwrap());
}

/// A lost connection shows "Offline" with the next try, and "Try again" goes on. A revoked key stops sync
/// until "Try again". The code shows again only after Touch ID. Turn off asks first, and then stops sync:
/// no more requests, and no code in the Keychain.
#[gpui_kit::test]
fn the_icon_shows_each_state_and_turn_off_stops_sync(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let (window, _) = open_sync_tab(&folder, &secrets, cx);
    start(&server, |_| {}, window, cx);
    wait_for_state("Synced", window, cx);
    click("sync-show-code", window, cx);
    wait_until(window, cx, |window| window.try_find("sync-code").is_none());

    server.fail([Fault::CutBefore; 100]);
    wait_for_state("Offline", window, cx);
    let reason = label_of(window, cx, "sync-reason").unwrap();
    assert!(
        reason.starts_with("Mind cannot reach the storage"),
        "{reason}"
    );
    assert!(reason.contains("Mind tries again in 2 seconds"), "{reason}");
    let icon = label_of(window, cx, "sync-icon").unwrap();
    assert!(
        icon.starts_with("Offline: Mind cannot reach the storage"),
        "{icon}"
    );
    server.take_faults();
    click("sync-try-again", window, cx);
    wait_for_state("Synced", window, cx);

    server.fail([Fault::Answer(403, "InvalidAccessKeyId")]);
    wait_for_state("Sync stopped", window, cx);
    assert_eq!(
        label_of(window, cx, "sync-reason").as_deref(),
        Some(
            "The storage does not accept the access key or its secret. Your changes stay on this Mac."
        )
    );
    click("sync-try-again", window, cx);
    wait_for_state("Synced", window, cx);

    *secrets.refuse_owner.lock().unwrap() = true;
    click("sync-show-code", window, cx);
    thread::sleep(Duration::from_millis(200));
    assert!(!window_has(window, cx, "sync-code"));
    *secrets.refuse_owner.lock().unwrap() = false;
    click("sync-show-code", window, cx);
    let code = secrets.code.lock().unwrap().clone();
    wait_until(window, cx, |window| label(window, "sync-code") == code);

    click("sync-turn-off", window, cx);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    thread::sleep(Duration::from_millis(200));
    wait_for_state("Synced", window, cx);
    click("sync-turn-off", window, cx);
    cx.simulate_prompt_answer("Turn Off");
    wait_until(window, cx, |window| {
        window.try_find("sync-region").is_some()
    });
    assert_eq!(*secrets.code.lock().unwrap(), None);
    let db = Database::open(folder.paths().database).unwrap();
    assert!(!block_on(SyncService::new(&db).is_on()).unwrap());
    assert!(!window_has(window, cx, "sync-icon"));
    server.fail([Fault::CutBefore]);
    thread::sleep(Duration::from_secs(3));
    assert_eq!(server.take_faults(), 1, "no request after turn off");
}

/// After a restart, sync goes on with the code in the Keychain. With no code there, it stops and tells what
/// to do.
#[gpui_kit::test]
fn a_restart_goes_on_with_the_code_in_the_keychain(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let folder = TempFolder::new();
    let code = SetupCode::new(server.storage());
    let db = Database::open(folder.paths().database).unwrap();
    block_on(SyncService::new(&db).check(&code, true)).unwrap();
    block_on(SyncService::new(&db).turn_on()).unwrap();
    drop(db);
    let secrets = Arc::new(MemorySecrets::default());
    let (window, _) = open_sync_tab(&folder, &secrets, cx);
    wait_for_state("Sync stopped", window, cx);
    let reason = label_of(window, cx, "sync-reason").unwrap();
    assert!(
        reason.starts_with("The Keychain of this Mac has no setup code. Turn sync off"),
        "{reason}"
    );

    *secrets.code.lock().unwrap() = Some(code.text());
    click("sync-try-again", window, cx);
    wait_for_state("Synced", window, cx);
    assert_eq!(label_of(window, cx, "sync-icon").as_deref(), Some("Synced"));
}

/// A picture of 5 MB that another program adds to a page while the app syncs reaches the second Mac with its
/// page, and a picture of the second Mac reaches the file of the app. The storage has neither picture.
#[gpui_kit::test]
fn a_picture_reaches_the_other_mac_with_its_page(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let (window, page) = open_sync_tab(&folder, &secrets, cx);
    start(&server, |_| {}, window, cx);
    wait_for_state("Synced", window, cx);
    let code = secrets.code.lock().unwrap().clone().unwrap();
    let code = SetupCode::parse(&code).unwrap();
    let other = TempFolder::new();
    let other_db = Database::open(other.paths().database).unwrap();
    block_on(SyncService::new(&other_db).check(&code, false)).unwrap();
    block_on(SyncService::new(&other_db).turn_on()).unwrap();
    let _sync = SyncLoop::start(other.paths().database, code, |_| {});

    let (here, there) = (picture(1, 5 << 20), picture(2, 100_000));
    let db = Database::open(folder.paths().database).unwrap();
    block_on(AssetsService::new(&db).add_to_page(page, here.clone())).unwrap();
    // The picture comes first, and then the line that shows it.
    let other_file = Connection::open(other.paths().database).unwrap();
    let blocks = "SELECT count(*) FROM block WHERE asset IS NOT NULL";
    wait_until(window, cx, |_| {
        let used: i64 = other_file.query_row(blocks, [], |row| row.get(0)).unwrap();
        used == 1
    });
    assert_eq!(pictures(&other_file), std::slice::from_ref(&here));

    block_on(AssetsService::new(&other_db).add_to_page(page, there.clone())).unwrap();
    let file = Connection::open(folder.paths().database).unwrap();
    wait_until(window, cx, |_| pictures(&file).len() == 2);
    assert!(pictures(&file).contains(&there));
    let objects = server.objects();
    for bytes in objects.values() {
        assert!(!bytes.windows(64).any(|part| part == &here[1000..1064]));
        assert!(!bytes.windows(64).any(|part| part == &there[1000..1064]));
    }
    assert!(objects.keys().any(|name| name.contains("/pictures/")));
}

/// A PNG picture of `size` bytes, whose bytes after the head come from `seed`.
fn picture(seed: u64, size: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x04\0\0\0\x02".to_vec();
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

/// The bytes of each picture in `file`, in the order of their ids.
fn pictures(file: &Connection) -> Vec<Vec<u8>> {
    let mut rows = file.prepare("SELECT bytes FROM asset ORDER BY id").unwrap();
    let rows = rows.query_map([], |row| row.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

/// The label of the element `id`, after a new frame.
pub(crate) fn label_of(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    id: impl Into<gpui_kit::ElementId>,
) -> Option<String> {
    let id = id.into();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, id)
    })
    .unwrap()
}

/// Whether the window shows the element `id`, after a new frame.
fn window_has(window: AnyWindowHandle, cx: &mut TestAppContext, id: &'static str) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap()
}

/// Whether the database file or its log has the bytes of `text`.
fn in_database(folder: &TempFolder, text: &str) -> bool {
    let file = folder.paths().database;
    let log = file.with_extension("db-wal");
    [file, log].iter().any(|path| {
        let bytes = fs::read(path).unwrap_or_default();
        bytes
            .windows(text.len())
            .any(|part| part == text.as_bytes())
    })
}
