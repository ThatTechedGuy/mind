//! What: This file is responsible for testing a database while its file is busy or gives errors. The tests
//! open a database that loads for long or does not load, and press ⌘Z when a row can not come back from
//! the Trash.
//! Why: another program can use the file, and a disk can be full. The user must see what the app does, must
//! have a way to go on, and must not lose a step of Undo.
//! How: a second connection holds the lock of the file, takes a table away, or adds a trigger that
//! refuses a write. The tests then read the screen, make the file good again, and go on.

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::FieldKind;
use rusqlite::Connection;

use crate::{
    databases::{Sample, cells, click_cell, open_database, pick, saved, shown},
    row_menu::{OPEN_IN_SIDE_PEEK, menu_item},
    slow_writes::close_alert,
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// The item "Move to trash" of the menu of a row of a table.
const TRASH_ROW: usize = 3;

/// Makes each move out of the Trash fail.
const NO_RESTORE: &str = "CREATE TRIGGER no_restore BEFORE UPDATE OF trashed_at ON page \
                          BEGIN SELECT RAISE(ABORT, 'disk is full'); END;";

/// The text in the place of a database that is not there.
fn wait_text(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, "database-wait")
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_database_tells_that_it_loads_and_loads_again_after_an_error(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });

    // The file is busy. The tab says so after a moment, and not at once.
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click(("page-row", 0u32), window, cx);
    assert_eq!(wait_text(window, cx), None);
    cx.executor().advance_clock(Duration::from_millis(300));
    assert_eq!(wait_text(window, cx).as_deref(), Some("Loading…"));
    file.execute_batch("COMMIT").unwrap();
    wait_until(window, cx, |window| window.try_find("database").is_some());
    assert_eq!(wait_text(window, cx), None);
    assert_eq!(saved(&sample, window, cx), [["Dune", "Sand"]]);

    // The database does not load. The tab and the side peek say so, and "Try again" loads it.
    file.execute_batch("ALTER TABLE field_value RENAME TO away")
        .unwrap();
    let (window, _) = open_app(folder.paths(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    for in_peek in [false, true] {
        match in_peek {
            false => click(("page-row", 0u32), window, cx),
            true => {
                click("open-library", window, cx);
                menu_item(0, OPEN_IN_SIDE_PEEK, window, cx);
            }
        }
        close_alert("Mind could not open the database", cx);
        let failed = Some("This database did not load");
        assert_eq!(wait_text(window, cx).as_deref(), failed);
        click("database-load-again", window, cx);
        close_alert("Mind could not open the database", cx);
        assert_eq!(wait_text(window, cx).as_deref(), failed);
        file.execute_batch("ALTER TABLE away RENAME TO field_value")
            .unwrap();
        click("database-load-again", window, cx);
        wait_until(window, cx, |window| window.try_find("database").is_some());
        assert_eq!(shown(window, cx), [["Dune", "Sand"]]);
        cx.update_window(window, |_, window, _| {
            assert_eq!(window.try_find("side-peek").is_some(), in_peek);
        })
        .unwrap();
        file.execute_batch("ALTER TABLE field_value RENAME TO away")
            .unwrap();
    }
}

/// The row stays in the Trash because of an error. The Undo of its title must wait for the row, and must
/// not go away. The Undo bar and ⌘Z both try again.
#[gpui_kit::test]
fn a_row_that_can_not_come_back_keeps_the_steps_of_undo(cx: &mut TestAppContext) {
    for with_bar in [false, true] {
        let folder = TempFolder::new();
        let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
        let file = Connection::open(folder.paths().database).unwrap();
        cx.executor().allow_parking();
        let (window, _) = open_app(folder.paths(), cx);
        open_database(window, cx);
        click_cell(0, 0, window, cx);
        keys(&["'Emma", "enter"], window, cx);
        cx.update_window(window, |_, window, cx| {
            window.right_click("database-cell-0-0", cx);
        })
        .unwrap();
        pick(TRASH_ROW, window, cx);
        wait_until(window, cx, |window| cells(window).is_empty());

        file.execute_batch(NO_RESTORE).unwrap();
        match with_bar {
            true => click("undo", window, cx),
            false => keys(&["cmd-z"], window, cx),
        }
        close_alert("Mind could not take the note out of the Trash", cx);
        keys(&["cmd-z"], window, cx);
        close_alert("Mind could not take the note out of the Trash", cx);

        file.execute_batch("DROP TRIGGER no_restore").unwrap();
        keys(&["cmd-z"], window, cx);
        wait_until(window, cx, |window| cells(window).len() == 1);
        assert_eq!(shown(window, cx), [["Emma", "Sand"]]);
        keys(&["cmd-z"], window, cx);
        assert_eq!(saved(&sample, window, cx), [["Dune", "Sand"]]);
        // Redo does both steps again.
        keys(&["shift-cmd-z"], window, cx);
        assert_eq!(shown(window, cx), [["Emma", "Sand"]]);
        keys(&["shift-cmd-z"], window, cx);
        wait_until(window, cx, |window| cells(window).is_empty());
    }
}

/// The user takes a new row and its title back, and the Undo bar can not bring the row out of the Trash. ⇧⌘Z
/// then still brings back both.
#[gpui_kit::test]
fn a_new_row_that_can_not_come_back_keeps_the_steps_of_redo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click("database-add-row", window, cx);
    wait_until(window, cx, |window| cells(window).len() == 2);
    keys(&["'Emma", "enter", "cmd-z", "cmd-z"], window, cx);
    wait_until(window, cx, |window| cells(window).len() == 1);
    file.execute_batch(NO_RESTORE).unwrap();
    click("undo", window, cx);
    close_alert("Mind could not take the note out of the Trash", cx);
    click_cell(0, 0, window, cx);
    keys(&["shift-cmd-z"], window, cx);
    close_alert("Mind could not take the note out of the Trash", cx);
    file.execute_batch("DROP TRIGGER no_restore").unwrap();
    keys(&["shift-cmd-z", "shift-cmd-z"], window, cx);
    wait_until(window, cx, |window| cells(window).len() == 2);
    assert_eq!(saved(&sample, window, cx), [["Dune", "Sand"], ["Emma", ""]]);
}
