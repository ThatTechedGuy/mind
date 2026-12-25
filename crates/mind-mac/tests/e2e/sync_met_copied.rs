//! What: This file is responsible for testing the changes that met on a Mac that did not merge them. The Mac
//! shows the same item and the same mark on the line. It offers no other version, and its removal of an item
//! goes from the other device also.
//! Why: the user can look on either Mac. Only the device that merged has the other version in its history,
//! thus the other Mac must not offer a version that it does not have.
//! How: the devices of `sync_met`. The app sends its change first, thus the other device merges, and the app
//! gets the merged rows and the list.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, Window, test::TestWindowExt as _};
use mind_core::test_server::TestServer;
use rusqlite::Connection;

use crate::{
    support::{click, label},
    sync_met::{Devices, edit_line, items, page, sync_once, wait_for},
};

/// The number of the items, and of their unsent changes, in the database `file`.
fn items_and_unsent(file: &std::path::Path) -> (i64, i64) {
    let file = Connection::open(file).unwrap();
    let count = |sql: &str| -> i64 { file.query_row(sql, [], |row| row.get(0)).unwrap() };
    (
        count("SELECT count(*) FROM sync_conflict"),
        count("SELECT count(*) FROM sync_row WHERE kind = 'sync_conflict'"),
    )
}

/// The other device merges the same words of a line. The app shows the item with the words of the other
/// device, less the page history, and with no button for the other version, and the line has the mark. A
/// removal in the app goes from the other device.
#[gpui_kit::test]
fn a_mac_that_did_not_merge_shows_the_list_and_its_removal_syncs(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let devices = Devices::new(&server, |pages| {
        let lines = vec!["Tea at 4".into(), "the cat sat".into()];
        block_on(pages.add("Trip", lines)).unwrap();
    });
    let (db, pages) = devices.pages(false);
    let trip = page(&pages, "Trip");
    edit_line(&pages, trip, 1, "the cart sat");
    drop((pages, db));
    sync_once(devices.app.paths().database, &devices.code);
    let (db, other) = devices.pages(true);
    edit_line(&other, trip, 1, "the cast sat");
    drop((other, db));

    let window = devices.open_app(cx);
    assert_eq!(items_and_unsent(&devices.other.paths().database).0, 1);
    wait_for(window, cx, |window| {
        label(window, "sync-icon")
            .is_some_and(|tip| tip.ends_with("1 change met: click to see it."))
    });
    click("sync-icon", window, cx);
    let item = "Both devices changed the same words in “Trip”., Both versions are in the line.";
    wait_for(window, cx, |window| items(window) == [item]);
    let has_version = |window: &mut Window| window.try_find(("met-version", 0u32)).is_some();
    assert!(
        !cx.update_window(window, |_, window, _| has_version(window))
            .unwrap()
    );
    click(("met-item", 0u32), window, cx);
    let mark = "Both versions of the same words are in this line";
    wait_for(window, cx, |window| {
        window.try_find("settings").is_none()
            && label(window, ("change-bar", 1u64)).as_deref() == Some(mark)
    });

    click("sync-icon", window, cx);
    wait_for(window, cx, |window| items(window) == [item]);
    click(("met-remove", 0u32), window, cx);
    wait_for(window, cx, |window| window.try_find("met-list").is_none());
    let app = devices.app.paths().database;
    // The sync of the app sends the removal.
    wait_for(window, cx, |_| items_and_unsent(&app) == (0, 0));
    sync_once(devices.other.paths().database, &devices.code);
    assert_eq!(items_and_unsent(&devices.other.paths().database), (0, 0));
}
