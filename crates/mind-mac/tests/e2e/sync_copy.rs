//! What: This file is responsible for testing, in the app, a Mac that joins from a full copy of the notes, and
//! a storage that lost entries.
//! Why: a new Mac must get the notes of a large library fast, and keep its own notes. A storage that was put
//! back to an older state must stop sync with a reason that the user can act on, before a send splits the log.
//! How: the S3 server of the test program is the storage, and memory is the Keychain. The first device is a
//! database with the sync of the core, which makes the copy. The app joins with the code, as the user does.

use std::sync::Arc;

use futures_executor::block_on;
use gpui_kit::TestAppContext;
use mind_core::{Database, PagesService, SetupCode, SyncService, Syncer, test_server::TestServer};
use mind_mac::services::keychain::MemorySecrets;
use rusqlite::Connection;

use crate::{
    support::{TempFolder, click, wait_until},
    sync::{label_of, open_sync_tab, title, type_in, wait_for_state},
};

/// A Mac with a page of its own joins with the code. It reads the full copy that the first device made, and then
/// the entry after the copy, and both devices end with both pages. When the storage is put back to an older
/// state, the next send of the app stops sync with the reason, sends nothing, and changes no notes.
#[gpui_kit::test]
fn a_new_mac_joins_from_the_full_copy_and_a_lost_storage_stops_sync(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let first = TempFolder::new();
    let first_db = Database::open(first.paths().database).unwrap();
    let pages = PagesService::new(&first_db);
    let trip = block_on(pages.add("Trip", vec!["Tea at 4".into()])).unwrap();
    let code = SetupCode::new(server.storage());
    let sync = SyncService::new(&first_db);
    block_on(sync.check(&code, true)).unwrap();
    block_on(sync.turn_on()).unwrap();
    let mut syncer = Syncer::with_code(&first.paths().database, &code).unwrap();
    syncer.copy_every(1);
    syncer.round().unwrap();
    syncer.wait_copy().unwrap();
    syncer.copy_every(1_000);
    block_on(pages.rename(trip, "Trip to Goa")).unwrap();
    syncer.round().unwrap();

    let (folder, secrets) = (TempFolder::new(), Arc::new(MemorySecrets::default()));
    let (window, own) = open_sync_tab(&folder, &secrets, cx);
    click("sync-other", window, cx);
    type_in("sync-join-code", &code.text(), window, cx);
    click("sync-join", window, cx);
    wait_for_state("Synced", window, cx);
    let file = Connection::open(folder.paths().database).unwrap();
    wait_until(window, cx, |_| {
        title(&file, trip).as_deref() == Some("Trip to Goa")
    });
    let sql = "SELECT seen, copy_seen, copy_taken FROM sync_log";
    let (seen, in_copy, parts): (i64, i64, i64) = file
        .query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap();
    assert!(
        in_copy == 1 && parts == 1 && seen > in_copy,
        "{seen} {in_copy} {parts}"
    );
    let first_file = Connection::open(first.paths().database).unwrap();
    syncer.round().unwrap();
    assert_eq!(title(&first_file, own).as_deref(), Some("Tea at 4"));

    let older = server.objects();
    block_on(pages.rename(trip, "Trip to Pune")).unwrap();
    syncer.round().unwrap();
    wait_until(window, cx, |_| {
        title(&file, trip).as_deref() == Some("Trip to Pune")
    });
    for name in server.objects().keys() {
        if !older.contains_key(name) {
            server.set_object(name, None);
        }
    }
    let app_db = Database::open(folder.paths().database).unwrap();
    block_on(PagesService::new(&app_db).rename(own, "Tea at 5")).unwrap();
    wait_for_state("Sync stopped", window, cx);
    let reason = label_of(window, cx, "sync-reason").unwrap();
    assert!(
        reason.starts_with("The storage lost changes that this device got before"),
        "{reason}"
    );
    assert_eq!(server.objects().len(), older.len());
    assert_eq!(title(&file, trip).as_deref(), Some("Trip to Pune"));
}
