//! What: This file is responsible for testing a row that is open as a page. The tests check its fields
//! under the title, in the side peek and in a tab, and the failures of a load and a save.
//! Why: a row is a page, thus the user reads and changes its fields next to its text. A change there must
//! show in the table at once, and a failed save must not look saved.
//! How: the tests open a row from the table, change its fields with the keys only, and read the table and
//! the file. A trigger in the database file makes a write fail, as a full disk does.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Change, FieldKind, Value};
use rusqlite::Connection;

use crate::{
    databases::{Sample, click_cell, click_on_hover, labels, open_database, pick, saved, shown},
    slow_writes::close_alert,
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

#[gpui_kit::test]
fn a_row_opens_as_a_page_with_its_fields(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Choice, FieldKind::Number, FieldKind::Checkbox];
    let rows: [&[&str]; 2] = [&["Dune", "Read", "9", ""], &["Emma", "", "", ""]];
    let sample = Sample::new(&folder, &kinds, &rows);
    // The first row links to the second one.
    let kind = FieldKind::Relation(sample.id);
    let (field, changes) = sample.content().add_field(kind);
    sample.save(changes);
    let pages = Some(Value::Pages(vec![sample.rows[1]]));
    sample.save(vec![Change::Value(sample.rows[0], field, pages)]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // The button of the title opens the row next to the table, with its fields.
    click_on_hover("database-cell-0-0", "database-open-0-0", window, cx);
    wait_until(window, cx, |window| window.try_find("row-fields").is_some());
    assert_eq!(labels("row-field", window, cx), ["Read", "9", "", "Emma"]);

    // Keys only: Tab goes from the title to the fields, and Enter opens a value.
    cx.update_window(window, |_, window, cx| {
        window.within("side-peek").click("page-title", cx);
    })
    .unwrap();
    keys(&["tab", "enter", "'Next", "enter"], window, cx);
    keys(&["down", "enter", "'5", "enter", "enter"], window, cx);
    assert_eq!(
        labels("row-field", window, cx),
        ["Next", "95", "Yes", "Emma"]
    );
    assert_eq!(shown(window, cx)[0], ["Dune", "Next", "95", "Yes", "Emma"]);
    // The page and the table have one Undo.
    keys(&["cmd-z", "cmd-z"], window, cx);
    // Above the first field, the keys go back to the title.
    keys(&["up", "up", "up", "end", "'!"], window, cx);
    let screen = shown(window, cx);
    assert_eq!(screen[0], ["Dune!", "Next", "9", "", "Emma"]);
    assert_eq!(saved(&sample, window, cx), screen);

    // A click on a linked page opens it in the side peek.
    cx.update_window(window, |_, window, cx| {
        window.click("row-field-page-3-0", cx)
    })
    .unwrap();
    wait_until(window, cx, |window| {
        window.try_find("row-fields").is_some()
            && label(window, "page-title").as_deref() == Some("Emma")
    });

    // "Open" in the menu of a row shows it in the tab.
    cx.update_window(window, |_, window, cx| {
        window.right_click("database-cell-0-0", cx);
    })
    .unwrap();
    pick(0, window, cx);
    wait_until(window, cx, |window| {
        window.try_find("database").is_none()
            && window
                .within("page-content")
                .try_find("row-fields")
                .is_some()
    });
}

#[gpui_kit::test]
fn a_failed_save_and_a_failed_load_tell_the_user(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: [&[&str]; 1] = [&["Dune", "Sand"]];
    let sample = Sample::new(&folder, &[FieldKind::Text], &rows);
    block_on(sample.pages.add("Note", Vec::new())).unwrap();
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // The write fails: Mind tells it, and the cell shows the value that the file has.
    file.execute_batch(
        "CREATE TRIGGER no_value BEFORE INSERT ON field_value \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END; \
         CREATE TRIGGER no_change BEFORE UPDATE ON field_value \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    click_cell(0, 1, window, cx);
    keys(&["'Spice", "enter"], window, cx);
    close_alert("Mind could not save the database", cx);
    wait_until(window, cx, |window| {
        label(window, "database-cell-0-1").as_deref() == Some("Sand")
    });
    // The step went out of Undo, because the file does not have it.
    file.execute_batch("DROP TRIGGER no_value; DROP TRIGGER no_change;")
        .unwrap();
    keys(&["cmd-z"], window, cx);
    assert_eq!(shown(window, cx), [["Dune", "Sand"]]);

    // A database that can not load tells it, and the tab does not show an empty table.
    file.execute_batch("ALTER TABLE field_value RENAME TO away")
        .unwrap();
    click(("page-row", 1u32), window, cx);
    click(("page-row", 0u32), window, cx);
    close_alert("Mind could not open the database", cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("database").is_none());
    })
    .unwrap();
}
