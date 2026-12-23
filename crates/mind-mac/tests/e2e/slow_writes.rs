//! What: This file is responsible for testing what the user sees when the database is slow or refuses
//! a write.
//! Why: the sidebar shows a change before the database has it, and the user goes on while a write
//! waits. The sidebar and the database must then still have the same tree, and no text, title, or
//! page can go away.
//! How: a second connection holds the write lock of the database, thus the writes of the app wait. A
//! trigger refuses a write, as a full disk does. Each test does steps in the app during that time,
//! then lets the writes go on, and reads the rows.

use std::{path::Path, thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PageId, PagesService};
use rusqlite::Connection;

use crate::{
    page_drag::{Part, drag},
    page_tree::{click_in_row, name, wait_for_rows},
    row_menu::{DUPLICATE, MOVE_TO_TRASH, menu_item},
    support::{TempFolder, click, label, open_app, text_key, wait_for_saved, wait_until},
};

/// Makes the pages `titles` at the top level, all with one order key, thus a copy between two of
/// them gives new keys to the pages after it. Returns their ids and a second connection.
fn pages(database: &Path, titles: &[&str]) -> (Vec<PageId>, Connection) {
    let service = PagesService::new(&Database::open(database).unwrap());
    let ids = titles
        .iter()
        .map(|title| block_on(service.add(title, Vec::new())).unwrap())
        .collect();
    let other = Connection::open(database).unwrap();
    other
        .execute("UPDATE page SET tree_key = '00000001'", [])
        .unwrap();
    (ids, other)
}

/// Waits until `sql` gives 1, and lets no work of the app run.
pub fn wait_for_database(other: &Connection, sql: &str) {
    for _ in 0..1000 {
        if other
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap()
            == 1
        {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have: {sql}");
}

/// Waits until the app shows an alert, and closes it.
pub fn close_alert(message: &str, cx: &mut TestAppContext) {
    for _ in 0..1000 {
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(cx.pending_prompt().unwrap().0, message);
    cx.simulate_prompt_answer("OK");
}

#[gpui_kit::test]
fn a_move_that_fails_keeps_a_newer_title(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, other) = pages(&folder.paths().database, &["A", "B"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0), ("B", 0)], window, cx);
    other
        .execute_batch(
            "CREATE TRIGGER no_moves BEFORE UPDATE OF tree_key ON page \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();

    // The move fails, and the app reads the tree again after the title "One", which waits.
    drag(1, 0, Part::Top, window, cx);
    thread::sleep(Duration::from_millis(100));
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    name(1, "One", window, cx);
    close_alert("Mind could not move the note", cx);
    // The title "Two" comes after that read.
    name(1, "Two", window, cx);
    other.execute_batch("COMMIT").unwrap();
    wait_for_rows(&[("Two", 0), ("B", 0)], window, cx);
}

#[gpui_kit::test]
fn a_page_made_just_before_its_parent_goes_to_the_trash_goes_with_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, other) = pages(&folder.paths().database, &["A", "B"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0), ("B", 0)], window, cx);

    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    click_in_row("page-row-add", 0, window, cx);
    cx.run_until_parked();
    menu_item(0, MOVE_TO_TRASH, window, cx);
    other.execute_batch("COMMIT").unwrap();
    // The two answers are ready before the app looks at one of them.
    wait_for_database(
        &other,
        "SELECT count(*) = 2 FROM page WHERE trashed_at IS NOT NULL",
    );
    thread::sleep(Duration::from_millis(100));
    wait_for_rows(&[("B", 0)], window, cx);
    click("undo", window, cx);
    wait_for_rows(&[("A", 0), ("Untitled", 1), ("B", 0)], window, cx);
}

#[gpui_kit::test]
fn a_copy_does_not_take_back_a_newer_move(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, other) = pages(&folder.paths().database, &["A", "B", "C"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0), ("B", 0), ("C", 0)], window, cx);

    // The copy of A gives B a new key, and B goes into C before the copy is there.
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    menu_item(0, DUPLICATE, window, cx);
    drag(1, 2, Part::Middle, window, cx);
    wait_for_rows(&[("A", 0), ("C", 0), ("B", 1)], window, cx);
    other.execute_batch("COMMIT").unwrap();
    let rows = [("A", 0), ("A (1)", 0), ("C", 0), ("B", 1)];
    wait_for_rows(&rows, window, cx);
}

#[gpui_kit::test]
fn undo_of_a_move_puts_the_page_in_front_of_its_next_page_also_after_copies(
    cx: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    pages(&folder.paths().database, &["A", "B", "C", "D"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0), ("B", 0), ("C", 0), ("D", 0)], window, cx);
    drag(1, 3, Part::Bottom, window, cx);
    wait_for_rows(&[("A", 0), ("C", 0), ("D", 0), ("B", 0)], window, cx);
    let copies = [("A", 0), ("A (1)", 0), ("C", 0), ("D", 0), ("B", 0)];
    menu_item(0, DUPLICATE, window, cx);
    wait_for_rows(&copies, window, cx);
    click("undo", window, cx);
    let back = [("A", 0), ("A (1)", 0), ("B", 0), ("C", 0), ("D", 0)];
    wait_for_rows(&back, window, cx);
}

#[gpui_kit::test]
fn undo_stays_when_a_page_cannot_come_back_from_the_trash(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, other) = pages(&folder.paths().database, &["A", "B"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0), ("B", 0)], window, cx);
    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("B", 0)], window, cx);
    other
        .execute_batch(
            "CREATE TRIGGER no_restore BEFORE UPDATE OF trashed_at ON page \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();
    click("undo", window, cx);
    close_alert("Mind could not take the note out of the Trash", cx);
    other.execute_batch("DROP TRIGGER no_restore").unwrap();
    wait_until(window, cx, |window| window.try_find("undo").is_some());
    click("undo", window, cx);
    wait_for_rows(&[("A", 0), ("B", 0)], window, cx);
}

/// Waits until the tab, the bar, and the title input show `title`.
fn wait_for_title(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some(title)
            && label(window, "header-title").as_deref() == Some(title)
            && label(window, ("tab", 0u32)).as_deref() == Some(title)
    });
}

#[gpui_kit::test]
fn a_note_that_still_loads_gets_its_new_title(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, other) = pages(&folder.paths().database, &["Old"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Old", 0)], window, cx);

    // The load keeps the time of the open first, thus it waits for the lock.
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    click(("page-row", 0u32), window, cx);
    name(0, "New", window, cx);
    other.execute_batch("COMMIT").unwrap();
    wait_for_title("New", window, cx);
}

#[gpui_kit::test]
fn a_note_that_does_not_open_shows_an_alert(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, other) = pages(&folder.paths().database, &["A"]);
    // No version of Mind has this kind of block.
    other.execute("UPDATE block SET kind = 250", []).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0)], window, cx);
    click(("page-row", 0u32), window, cx);
    close_alert("Mind could not open the note", cx);
}

#[gpui_kit::test]
fn the_app_waits_for_the_last_text_before_it_stops(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let (_, other) = pages(&database, &["A"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0)], window, cx);
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    cx.update_window(window, |_, window, cx| {
        window.click(("block", 0u32), cx);
        window.input("Last words", cx);
    })
    .unwrap();

    // The window closes, thus the note sends its text. The database is busy for longer than the 200 ms
    // that GPUI waits.
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let busy = thread::spawn(move || {
        thread::sleep(Duration::from_millis(400));
        other.execute_batch("COMMIT").unwrap();
    });
    // In a test, GPUI stops each wait after a random number of polls. This is the most.
    cx.executor().set_block_on_ticks(1000..=1000);
    cx.quit();
    let text: String = Connection::open(&database)
        .unwrap()
        .query_row("SELECT text FROM block", [], |row| row.get(0))
        .unwrap();
    assert_eq!(text, "Last words");
    busy.join().unwrap();
}

#[gpui_kit::test]
fn text_that_was_not_saved_at_the_close_of_its_note_stays(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let (ids, other) = pages(&database, &["A", "B"]);
    let service = PagesService::new(&Database::open(&database).unwrap());
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("A", 0), ("B", 0)], window, cx);
    let refuse = "CREATE TRIGGER no_text BEFORE UPDATE OF text ON block \
                  BEGIN SELECT RAISE(ABORT, 'disk is full'); END;";
    let accept = "DROP TRIGGER no_text";
    let open = |row: u32, title: &str, text: &str, cx: &mut TestAppContext| {
        click(("page-row", row), window, cx);
        wait_until(window, cx, |window| {
            label(window, "page-title").as_deref() == Some(title)
                && label(window, ("block", 0u32)).as_deref() == Some(text)
        });
    };
    let type_text = |text: &str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.click(("block", 0u32), cx);
            window.press(text_key("cmd-right"), cx);
            window.input(text, cx);
        })
        .unwrap();
    };

    // The save at the close of the note fails. The note opens again with its text, and a later save
    // writes it, also when the note is closed.
    open(0, "A", "", cx);
    type_text("One", cx);
    other.execute_batch(refuse).unwrap();
    open(1, "B", "", cx);
    close_alert("Mind could not save the note", cx);
    open(0, "A", "One", cx);
    open(1, "B", "", cx);
    other.execute_batch(accept).unwrap();
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    wait_for_saved(&service, ids[0], &["One"]);

    // The save is on its way when the note closes, and then fails.
    open(0, "A", "One", cx);
    type_text(" two", cx);
    other.execute_batch(refuse).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    click(("page-row", 1u32), window, cx);
    cx.run_until_parked();
    other.execute_batch("COMMIT").unwrap();
    close_alert("Mind could not save the note", cx);
    open(0, "A", "One two", cx);
    open(1, "B", "", cx);

    // The end of the app also saves the text of a closed note.
    other.execute_batch(accept).unwrap();
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    cx.quit();
    wait_for_saved(&service, ids[0], &["One two"]);
}
