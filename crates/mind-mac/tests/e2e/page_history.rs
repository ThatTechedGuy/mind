//! What: This file is responsible for testing the history of a page. The tests look at the old versions,
//! restore them, and take a restore back.
//! Why: a restore changes all the text of a page. The user must not lose the text that the page has, in
//! any window, also when the database refuses a write.
//! How: a page is open in two windows. The tests edit it, open the history from its two menus, select a
//! version, and restore it. Then they read the page in both windows and in the database. A second
//! connection keeps the file busy, or adds a trigger that refuses a write.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, TestAppContext, Window, test::TestWindowExt as _,
};
use mind_core::{Database, PageId, PagesService};
use mind_editor::page_links;
use mind_mac::app::commands::{NewWindow, OpenPageHistory};
use rusqlite::Connection;

use crate::{
    row_menu::{PAGE_HISTORY, menu_item},
    slow_writes::close_alert,
    support::{TempFolder, click, keys, label, open_app, wait_for_saved, wait_until},
};

/// Makes the page "Trip" with the text "one", and opens it in the app.
fn open_trip(
    folder: &TempFolder,
    cx: &mut TestAppContext,
) -> (PagesService, PageId, Connection, AnyWindowHandle) {
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Trip", vec!["one".into()])).unwrap();
    let file = Connection::open(&paths.database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    show_trip(window, cx);
    (service, id, file, window)
}

/// Opens the first page of the sidebar in `window`.
fn show_trip(window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
}

/// Opens the history from the `…` menu of the page bar.
fn open_history(window: AnyWindowHandle, cx: &mut TestAppContext) {
    click("page-menu", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(0usize, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        window.try_find(("version", 0u32)).is_some()
    });
}

/// Whether the preview shows a version with this title and this text.
fn previews(window: &mut Window, title: &str, text: &str) -> bool {
    let panel = window.within("page-history");
    let shows = |id: ElementId, text: &str| {
        let element = panel.try_find(id);
        element.is_some_and(|element| element.label() == Some(text))
    };
    shows("page-title".into(), title) && shows(("block", 0u32).into(), text)
}

/// Waits until the page has this title and this text in each of `windows`.
fn wait_for_page(title: &str, text: &str, windows: &[AnyWindowHandle], cx: &mut TestAppContext) {
    for window in windows {
        wait_until(*window, cx, |window| {
            window.try_find("page-history").is_none()
                && label(window, "page-title").as_deref() == Some(title)
                && label(window, ("page-row", 0u32)).as_deref() == Some(title)
                && label(window, ("block", 0u32)).as_deref() == Some(text)
                && window.try_find(("block", 1u32)).is_none()
        });
    }
}

#[gpui_kit::test]
fn a_restore_shows_in_each_window_and_can_be_taken_back(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (service, id, _, first) = open_trip(&folder, cx);
    cx.update_window(first, |_, window, cx| {
        window.dispatch_action(Box::new(NewWindow), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let second = *cx.windows().iter().find(|other| **other != first).unwrap();
    show_trip(second, cx);

    // The first edit ends the version "one". The text of the second window is not saved when the history
    // opens there, and it must be in the history also.
    click(("block", 0u32), first, cx);
    keys(&["cmd-right", "' two"], first, cx);
    cx.update_window(first, |_, window, cx| {
        window.click("page-title", cx);
        window.input(" 2", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&service, id, &["one two"]);
    click(("block", 0u32), second, cx);
    keys(&["cmd-right", "' three"], second, cx);
    open_history(second, cx);
    wait_until(second, cx, |window| {
        previews(window, "Trip 2", "one two three")
            && label(window, ("version", 0u32)).as_deref() == Some("Now, You")
            && window.try_find(("version", 2u32)).is_none()
    });

    // The preview is only to read, and ↓ selects the old version.
    cx.update_window(second, |_, window, cx| {
        window.within("page-history").click(("block", 0u32), cx);
        window.input("X", cx);
    })
    .unwrap();
    // The window with the keys is the active one, as in macOS.
    cx.update_window(second, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    // Tab does not give the keys to the title or the text of the preview, or to the page under the panel.
    for _ in 0..12 {
        keys(&["tab", "' X", "enter", "' Y"], second, cx);
    }
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    wait_for_saved(&service, id, &["one two three"]);
    assert!(
        cx.update_window(second, |_, window, _| previews(
            window,
            "Trip 2",
            "one two three"
        ))
        .unwrap()
    );
    keys(&["down"], second, cx);
    wait_until(second, cx, |window| previews(window, "Trip", "one"));
    // Tab goes from the list to "Restore".
    keys(&["tab", "enter"], second, cx);
    wait_for_page("Trip", "one", &[first, second], cx);

    // The text from before the restore is the last version. The menu of the row also opens the history.
    menu_item(0, PAGE_HISTORY, first, cx);
    wait_until(first, cx, |window| {
        window.try_find(("version", 2u32)).is_some() && window.try_find(("version", 3u32)).is_none()
    });
    click(("version", 1u32), first, cx);
    wait_until(first, cx, |window| {
        previews(window, "Trip 2", "one two three")
    });
    click("version-restore", first, cx);
    wait_for_page("Trip 2", "one two three", &[first, second], cx);

    // ⌘Z takes the text of a restore back also, and the database has it.
    click(("block", 0u32), first, cx);
    keys(&["cmd-z"], first, cx);
    wait_for_page("Trip 2", "one", &[first, second], cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&service, id, &["one"]);
}

#[gpui_kit::test]
fn the_history_tells_when_it_is_empty_or_fails_and_loses_no_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (service, id, file, window) = open_trip(&folder, cx);

    // A page with no change has only the version of now, which has nothing to restore. Esc closes the
    // panel, and the caret is where it was.
    click(("block", 0u32), window, cx);
    keys(&["cmd-right"], window, cx);
    open_history(window, cx);
    wait_until(window, cx, |window| {
        window.try_find("no-versions").is_some() && window.try_find(("version", 1u32)).is_none()
    });
    click("version-restore", window, cx);
    keys(&["escape", "' two"], window, cx);
    wait_for_page("Trip", "one two", &[window], cx);

    // The file is busy, thus the panel says that it loads.
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click("page-menu", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(0usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_until(window, cx, |window| {
        label(window, "version-wait").as_deref() == Some("Loading…")
    });
    file.execute_batch("COMMIT").unwrap();
    wait_until(window, cx, |window| previews(window, "Trip", "one two"));

    // A version does not load, and "Try again" loads it.
    file.execute_batch("ALTER TABLE version_block RENAME TO away")
        .unwrap();
    click(("version", 1u32), window, cx);
    close_alert("Mind could not load the version", cx);
    file.execute_batch("ALTER TABLE away RENAME TO version_block")
        .unwrap();
    wait_until(window, cx, |window| {
        label(window, "version-wait").as_deref() == Some("This version did not load.")
    });
    // The keys alone load it. Tab goes from the list to "Restore", and then to "Try again".
    keys(&["tab", "tab", "enter"], window, cx);
    wait_until(window, cx, |window| previews(window, "Trip", "one"));
    keys(&["up"], window, cx);
    wait_until(window, cx, |window| previews(window, "Trip", "one two"));
    keys(&["down"], window, cx);
    wait_until(window, cx, |window| previews(window, "Trip", "one"));

    // The restore fails, and the page stays as it is.
    file.execute_batch(
        "CREATE TRIGGER no_version BEFORE INSERT ON version_block \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    click("version-restore", window, cx);
    close_alert("Mind could not restore the version", cx);
    wait_for_page("Trip", "one two", &[window], cx);
    file.execute_batch("DROP TRIGGER no_version").unwrap();

    // The text of now cannot be saved, thus no restore takes its place. It is saved later.
    file.execute_batch(
        "CREATE TRIGGER no_save BEFORE UPDATE ON block \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    keys(&["'!"], window, cx);
    open_history(window, cx);
    close_alert("Mind could not save the note", cx);
    click(("version", 1u32), window, cx);
    wait_until(window, cx, |window| previews(window, "Trip", "one"));
    click("version-restore", window, cx);
    close_alert("Mind could not save the note", cx);
    wait_for_page("Trip", "one two!", &[window], cx);
    file.execute_batch("DROP TRIGGER no_save").unwrap();
    cx.executor().advance_clock(Duration::from_secs(5));
    wait_for_saved(&service, id, &["one two!"]);
}

/// A save of the first window waits for the file when the user clicks Restore in the second one. The save
/// then fails, thus the text of now is not in the database, and no restore takes its place.
#[gpui_kit::test]
fn a_restore_does_not_start_while_an_earlier_save_can_fail(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (service, id, file, first) = open_trip(&folder, cx);
    click(("block", 0u32), first, cx);
    keys(&["cmd-right", "' two"], first, cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&service, id, &["one two"]);
    cx.update_window(first, |_, window, cx| {
        window.dispatch_action(Box::new(NewWindow), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let second = *cx.windows().iter().find(|other| **other != first).unwrap();
    show_trip(second, cx);
    open_history(second, cx);
    click(("version", 1u32), second, cx);
    wait_until(second, cx, |window| previews(window, "Trip", "one"));

    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    keys(&["' three"], first, cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    click("version-restore", second, cx);
    cx.run_until_parked();
    file.execute_batch(
        "CREATE TRIGGER no_save BEFORE UPDATE ON block WHEN new.text = 'one two three' \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END; COMMIT;",
    )
    .unwrap();
    close_alert("Mind could not save the note", cx);
    // The restore can try the save one more time after the first one failed. The library takes the answers of
    // the database in order, thus a new page of another program shows after that try. Without this wait, the
    // try can come after the trigger goes, and the restore then runs.
    block_on(service.add("Sign", Vec::new())).unwrap();
    for _ in 0..1000 {
        cx.executor().advance_clock(Duration::from_millis(250));
        wait_until(second, cx, |_| true);
        let row = cx.update_window(second, |_, window, _| label(window, ("page-row", 1u32)));
        if row.unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    wait_for_page("Trip", "one two three", &[first, second], cx);
    file.execute_batch("DROP TRIGGER no_save").unwrap();
    cx.executor().advance_clock(Duration::from_secs(5));
    wait_for_saved(&service, id, &["one two three"]);

    // Now the database has all the text, and a restore works.
    open_history(second, cx);
    click(("version", 1u32), second, cx);
    wait_until(second, cx, |window| previews(window, "Trip", "one"));
    click("version-restore", second, cx);
    wait_for_page("Trip", "one", &[first, second], cx);
}

/// The links to a new title change right after the user clicks Restore. The save of the typed text waits for
/// that job, and the restore waits for the save.
#[gpui_kit::test]
fn a_restore_during_a_change_of_the_links_waits_for_the_typed_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (service, id, file, first) = open_trip(&folder, cx);
    click(("block", 0u32), first, cx);
    keys(&["cmd-right", "' two"], first, cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&service, id, &["one two"]);
    cx.update_window(first, |_, window, cx| {
        window.dispatch_action(Box::new(NewWindow), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let second = *cx.windows().iter().find(|other| **other != first).unwrap();
    show_trip(second, cx);
    open_history(second, cx);
    click(("version", 1u32), second, cx);
    wait_until(second, cx, |window| previews(window, "Trip", "one"));

    // The job starts one second after the new title.
    cx.update_window(first, |_, window, cx| {
        window.click("page-title", cx);
        window.input(" 2", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(900));
    click(("block", 0u32), first, cx);
    keys(&["cmd-right", "' three"], first, cx);
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click("version-restore", second, cx);
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    file.execute_batch("COMMIT").unwrap();
    wait_for_page("Trip", "one", &[first, second], cx);
    open_history(first, cx);
    click(("version", 1u32), first, cx);
    wait_until(first, cx, |window| {
        previews(window, "Trip 2", "one two three")
    });
}

/// "Trip" had a link to "Lisbon". A restore of "Trip", which no tab shows, gives "Lisbon" its backlink.
#[gpui_kit::test]
fn a_restore_of_a_closed_page_shows_its_links_again(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(folder.paths().database).unwrap());
    let lisbon = block_on(service.add("Lisbon", Vec::new())).unwrap();
    let trip = block_on(service.add("Trip", vec![String::new()])).unwrap();
    let (_, empty) = block_on(service.open(trip)).unwrap();
    let mut linked = empty.clone();
    for op in page_links::insert(&empty, 0, 0..0, lisbon.into(), "Lisbon") {
        linked.apply(&op);
    }
    let block = vec![empty.blocks()[0].id()];
    block_on(service.save_changes(trip, &linked, block.clone())).unwrap();
    Connection::open(folder.paths().database)
        .unwrap()
        .execute("UPDATE page_version SET started_at = 0", [])
        .unwrap();
    block_on(service.save_changes(trip, &empty, block)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    show_trip(window, cx);
    cx.update_window(window, |_, window, cx| {
        assert_eq!(label(window, "page-title").as_deref(), Some("Lisbon"));
        assert!(window.try_find("backlinks").is_none());
        window.dispatch_action(Box::new(OpenPageHistory(trip, None)), cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        window.try_find(("version", 1u32)).is_some()
    });
    click(("version", 1u32), window, cx);
    wait_until(window, cx, |window| previews(window, "Trip", "Lisbon"));
    click("version-restore", window, cx);
    wait_until(window, cx, |window| {
        label(window, "backlinks").as_deref() == Some("1 backlink")
    });
}
