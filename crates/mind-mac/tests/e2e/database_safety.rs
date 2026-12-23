//! What: This file is responsible for testing that no value of a database goes away, and that the keys go on
//! to work. The tests go away from an open value, hide the selected cell, do two things fast, and do a
//! thing while the database file is busy.
//! Why: the user types without a wait and goes from place to place. A lost text, a wrong Undo, or a dead
//! keyboard makes the user stop to trust the app.
//! How: a second connection holds the write lock of the file, thus the answers of the database wait. Two
//! clicks in one update have no frame between them. The tests read the screen and then the file.

use std::time::Duration;

use gpui_kit::{
    AnyWindowHandle, AppContext as _, InputEvent as _, MouseDownEvent, MouseUpEvent, ScrollDelta,
    TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Change, Direction, FieldKind, Filter, FilterTest, Value};
use rusqlite::Connection;

use crate::{
    database_fields::{CHANGE_TYPE, RENAME, field_menu},
    databases::{
        Sample, cells, click_cell, click_on_hover, labels, open_database, pick, saved, shown,
    },
    row_menu::{DUPLICATE, MOVE_TO_TRASH, OPEN_IN_SIDE_PEEK, menu_item},
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// The item "Move to trash" of the menu of a row of a table.
const TRASH_ROW: usize = 3;

/// The rows of the database in the file, without the app.
fn in_file(sample: &Sample, window: AnyWindowHandle, cx: &mut TestAppContext, rows: &[&[&str]]) {
    assert_eq!(shown(window, cx), rows);
    assert_eq!(saved(sample, window, cx), rows);
}

/// Changes the settings of the first view in the file with `edit`.
fn set_view(sample: &Sample, edit: impl FnOnce(&mut mind_core::ViewSettings)) {
    let content = sample.content();
    let view = content.views()[0].id;
    sample.save(content.edit_view(view, |view| edit(&mut view.settings)));
}

#[gpui_kit::test]
fn a_click_in_another_field_of_a_page_keeps_the_typed_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Text, FieldKind::Number];
    let sample = Sample::new(&folder, &kinds, &[&["Dune", "Sand", "9"]]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click_on_hover("database-cell-0-0", "database-open-0-0", window, cx);
    wait_until(window, cx, |window| window.try_find("row-fields").is_some());
    click(("row-field", 0u32), window, cx);
    keys(&["cmd-a", "'Spice"], window, cx);
    click(("row-field", 1u32), window, cx);
    keys(&["cmd-a", "'8"], window, cx);
    click(("row-field", 0u32), window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Spice", "8"]]);
}

#[gpui_kit::test]
fn a_copy_of_a_row_has_its_values_in_the_open_database(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    menu_item(0, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| window.try_find("database").is_some());
    click("open-library", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Dune")
    });
    cx.update_window(window, |_, window, cx| {
        window.right_click(("library-row", 0u32), cx);
    })
    .unwrap();
    pick(DUPLICATE, window, cx);
    wait_until(window, cx, |window| cells(window).len() == 2);
    let rows: [&[&str]; 2] = [&["Dune", "Sand"], &["Dune (1)", "Sand"]];
    in_file(&sample, window, cx, &rows);
}

#[gpui_kit::test]
fn a_second_fast_click_removes_no_other_filter(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let field = sample.content().fields()[1].id;
    let filter = |text: &str| Filter {
        field,
        test: FilterTest::Contains,
        value: Some(Value::Text(text.to_owned())),
    };
    set_view(&sample, |settings| {
        settings.filters = vec![filter("S"), filter("nd")];
    });
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    let two_clicks = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.hover(("filter-remove", 0u32), cx);
            let position = window.mouse_position();
            // `click` draws a frame after each event, and a slow Mac does not.
            for _ in 0..2 {
                let down = MouseDownEvent {
                    position,
                    click_count: 1,
                    ..MouseDownEvent::default()
                };
                let up = MouseUpEvent {
                    position,
                    click_count: 1,
                    ..MouseUpEvent::default()
                };
                window.dispatch_event(down.to_platform_input(), cx);
                window.dispatch_event(up.to_platform_input(), cx);
            }
        })
        .unwrap();
        labels("filter-value", window, cx)
    };
    assert_eq!(two_clicks(cx), ["nd"]);
    assert_eq!(two_clicks(cx), Vec::<String>::new());
}

#[gpui_kit::test]
fn the_keys_go_on_after_the_selected_or_the_open_cell_goes(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: Vec<[String; 2]> = (0..200)
        .map(|index| [format!("Row {index}"), "Sand".to_owned()])
        .collect();
    let rows: Vec<Vec<&str>> = (rows.iter())
        .map(|row| row.iter().map(String::as_str).collect())
        .collect();
    let rows: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    let sample = Sample::new(&folder, &[FieldKind::Text], &rows);
    let field = sample.content().fields()[1].id;
    set_view(&sample, |settings| {
        settings.sort_by(field, Some(Direction::Ascending));
        settings.filters = vec![Filter {
            field,
            test: FilterTest::Contains,
            value: Some(Value::Text("a".to_owned())),
        }];
    });
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // The filter hides the row of the cut value. The next key changes nothing, and Undo works.
    click_cell(1, 1, window, cx);
    keys(&["cmd-x"], window, cx);
    assert_eq!(shown(window, cx)[1][0], "Row 2");
    keys(&["'x", "cmd-z"], window, cx);
    assert_eq!(shown(window, cx)[1], ["Row 1", "Sand"]);

    // The open cell goes off the screen with a scroll. Its text saves, and the cells get the keys. GPUI
    // tells an input only in the active window that it lost the focus.
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    click_cell(1, 1, window, cx);
    keys(&["enter", "'a"], window, cx);
    cx.update_window(window, |_, window, cx| {
        let down = ScrollDelta::Pixels(point(px(0.), px(-3000.)));
        window.scroll("database-table", down, cx);
        window.render_frame(cx);
    })
    .unwrap();
    let value = |sample: &Sample| {
        let content = sample.content();
        content.value(sample.rows[1], field).cloned()
    };
    let text = |text: &str| Some(Value::Text(text.to_owned()));
    wait_until(window, cx, |_| value(&sample) == text("Sanda"));
    keys(&["cmd-z"], window, cx);
    wait_until(window, cx, |_| value(&sample) == text("Sand"));
}

#[gpui_kit::test]
fn undo_takes_the_steps_back_in_the_order_of_the_user(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // The new row comes after the edit, but the user asked for it first.
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click("database-add-row", window, cx);
    click_cell(0, 1, window, cx);
    keys(&["'Spice", "enter"], window, cx);
    file.execute_batch("COMMIT").unwrap();
    wait_until(window, cx, |window| cells(window).len() == 2);
    keys(&["escape", "cmd-z"], window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Sand"], &["", ""]]);
    keys(&["cmd-z"], window, cx);
    wait_until(window, cx, |window| cells(window).len() == 1);

    // An Undo while the row is on its way waits for it.
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click("database-add-row", window, cx);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z"], window, cx);
    file.execute_batch("COMMIT").unwrap();
    let in_trash = "SELECT count(*) FROM page WHERE trashed_at IS NOT NULL";
    wait_until(window, cx, |window| {
        let count: i64 = file.query_row(in_trash, (), |row| row.get(0)).unwrap();
        count == 2 && cells(window).len() == 1
    });

    // An edit after that Undo stays. The Undo takes the new row back, and not the edit.
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click("database-add-row", window, cx);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z", "'Salt", "enter"], window, cx);
    file.execute_batch("COMMIT").unwrap();
    wait_until(window, cx, |window| {
        let count: i64 = file.query_row(in_trash, (), |row| row.get(0)).unwrap();
        count == 3 && cells(window).len() == 1
    });
    // The cells still have the keys: no editor opened on the row that went.
    in_file(&sample, window, cx, &[&["Dune", "Salt"]]);
    keys(&["cmd-z"], window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Sand"]]);

    // The Undo bar brings the row back, and ⌘Z then takes back the step before.
    click_cell(0, 1, window, cx);
    keys(&["'Spice", "enter"], window, cx);
    cx.update_window(window, |_, window, cx| {
        window.right_click("database-cell-0-0", cx);
    })
    .unwrap();
    pick(TRASH_ROW, window, cx);
    wait_until(window, cx, |window| cells(window).is_empty());
    click("undo", window, cx);
    wait_until(window, cx, |window| cells(window).len() == 1);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z"], window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Sand"]]);
}

/// The Trash gets a row while the Redo of its title waits. That Redo does nothing, and the next Undo
/// takes back the edit before it.
#[gpui_kit::test]
fn a_redo_of_a_row_in_the_trash_does_not_stop_undo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: [&[&str]; 2] = [&["Dune", "Sand"], &["Emma", "Tea"]];
    let sample = Sample::new(&folder, &[FieldKind::Text], &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    menu_item(0, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| window.try_find("database").is_some());
    click_cell(0, 1, window, cx);
    keys(&["'Spice", "enter"], window, cx);
    click_cell(1, 0, window, cx);
    keys(&["'Persuasion", "enter", "cmd-z"], window, cx);
    assert_eq!(shown(window, cx), [["Dune", "Spice"], ["Emma", "Tea"]]);
    click("open-library", window, cx);
    let row = |window: &gpui_kit::Window| {
        (0u32..3).find(|row| label(window, ("library-row", *row)).as_deref() == Some("Emma"))
    };
    wait_until(window, cx, |window| row(window).is_some());
    cx.update_window(window, |_, window, cx| {
        let row = row(window).unwrap();
        window.right_click(("library-row", row), cx);
    })
    .unwrap();
    pick(MOVE_TO_TRASH, window, cx);
    wait_until(window, cx, |window| cells(window).len() == 1);
    click_cell(0, 1, window, cx);
    keys(&["shift-cmd-z", "cmd-z"], window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Sand"]]);
    // The row in the Trash keeps its title.
    let file = Connection::open(folder.paths().database).unwrap();
    let title = "SELECT title FROM page WHERE trashed_at IS NOT NULL";
    let title: String = file.query_row(title, (), |row| row.get(0)).unwrap();
    assert_eq!(title, "Emma");
}

#[gpui_kit::test]
fn a_row_that_does_not_save_leaves_no_step(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click_cell(0, 1, window, cx);
    keys(&["'Spice", "enter"], window, cx);
    file.execute_batch(
        "CREATE TRIGGER no_page BEFORE INSERT ON page BEGIN SELECT RAISE(ABORT, 'disk is full'); END; \
         CREATE TRIGGER no_trash BEFORE UPDATE OF trashed_at ON page \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    click("database-add-row", window, cx);
    crate::slow_writes::close_alert("Mind could not add the row", cx);
    cx.update_window(window, |_, window, cx| {
        window.right_click("database-cell-0-0", cx);
    })
    .unwrap();
    pick(TRASH_ROW, window, cx);
    crate::slow_writes::close_alert("Mind could not move the note to the Trash", cx);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z"], window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Sand"]]);
}

#[gpui_kit::test]
fn a_name_saves_when_the_user_clicks_a_view(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Choice], &[&["Dune", "Read"]]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    field_menu(1, RENAME, window, cx);
    keys(&["'Progress"], window, cx);
    click(("tab-name", 0u32), window, cx);
    assert_eq!(labels("database-column", window, cx), ["Name", "Progress"]);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("database-name").is_none());
    })
    .unwrap();

    // A board whose field gets another type tells what it needs, and a click adds it.
    click("tab-add", window, cx);
    pick(2, window, cx);
    assert_eq!(labels("board-column", window, cx), ["", "Read"]);
    click(("tab-name", 0u32), window, cx);
    field_menu(1, CHANGE_TYPE, window, cx);
    pick(1, window, cx);
    click(("tab-name", 1u32), window, cx);
    assert_eq!(labels("board-column", window, cx), Vec::<String>::new());
    click("board-add-field", window, cx);
    assert_eq!(
        labels("board-column", window, cx),
        ["", "Not started", "In progress", "Done"]
    );
    let names = || -> Vec<String> {
        let content = sample.content();
        content
            .fields()
            .iter()
            .map(|field| field.name.clone())
            .collect()
    };
    wait_until(window, cx, |_| names() == ["Name", "Progress", "Status"]);
}

/// The user types a value of each type with the keys only. The app then opens again and shows the same.
#[gpui_kit::test]
fn a_value_of_each_type_loads_again(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(
        &folder,
        &FieldKind::SIMPLE,
        &[&["Dune", "", "", "", "", "", "", ""]],
    );
    let (link, changes) = sample.content().add_field(FieldKind::Relation(sample.id));
    sample.save(changes);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click_cell(0, 0, window, cx);
    keys(&["right"], window, cx);
    for kind in FieldKind::SIMPLE
        .into_iter()
        .chain([FieldKind::Relation(sample.id)])
    {
        let edit: &[&str] = match kind {
            FieldKind::Title | FieldKind::Text => &["'Spice", "tab"],
            FieldKind::Number => &["'1,234.5", "tab"],
            FieldKind::Choice => &["'Read", "enter", "right"],
            FieldKind::Choices => &["'Sand", "enter", "'Space", "enter", "escape", "right"],
            FieldKind::Date => &["'2026-03-14", "tab"],
            FieldKind::Checkbox => &["space", "right"],
            FieldKind::Link => &["'example.com", "tab"],
            FieldKind::Relation(_) => &["'Du", "enter", "escape"],
        };
        keys(edit, window, cx);
    }
    let row: Vec<&str> = FieldKind::SIMPLE
        .into_iter()
        .map(|kind| match kind {
            FieldKind::Title | FieldKind::Text => "Spice",
            FieldKind::Number => "1234.5",
            FieldKind::Choice => "Read",
            FieldKind::Choices => "Sand, Space",
            FieldKind::Date => "Mar 14, 2026",
            FieldKind::Checkbox => "Yes",
            FieldKind::Link => "example.com",
            FieldKind::Relation(_) => "Dune",
        })
        .collect();
    let row = [&["Dune"], &row[..], &["Dune"]].concat();
    let itself = Change::Value(
        sample.rows[0],
        link,
        Some(Value::Pages(vec![sample.rows[0]])),
    );
    wait_until(window, cx, |_| {
        let content = sample.content();
        Change::Value(
            sample.rows[0],
            link,
            content.value(sample.rows[0], link).cloned(),
        ) == itself
    });
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    let content = sample.content();
    let screen = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            cells(window)
        })
        .unwrap();
    assert_eq!(screen[0].len(), content.fields().len());
    assert_eq!(screen[0], row);
}

/// The database is busy when the user adds a row, takes it back, and quits. The row must not come back at
/// the next start.
#[gpui_kit::test]
fn an_undo_of_a_new_row_holds_when_the_app_stops(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let _sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    click("database-add-row", window, cx);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z"], window, cx);
    // `quit` waits for the database, thus another thread lets the file go.
    let busy = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        file.execute_batch("COMMIT").unwrap();
        file
    });
    // In a test, GPUI stops each wait after a random number of polls. This is the most.
    cx.executor().set_block_on_ticks(1000..=1000);
    cx.quit();
    let file = busy.join().unwrap();
    let count = "SELECT count(*) FROM page WHERE trashed_at IS NOT NULL";
    let in_trash: i64 = file.query_row(count, (), |row| row.get(0)).unwrap();
    assert_eq!(in_trash, 1, "the row is back");
}

/// The row is on its way out of the Trash when the user presses ⇧⌘Z again. The typed title must not go away.
#[gpui_kit::test]
fn a_fast_redo_of_a_new_row_keeps_its_title(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let file = Connection::open(folder.paths().database).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click("database-add-row", window, cx);
    wait_until(window, cx, |window| cells(window).len() == 2);
    keys(&["'Emma", "enter"], window, cx);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z", "cmd-z"], window, cx);
    wait_until(window, cx, |window| cells(window).len() == 1);
    click_cell(0, 1, window, cx);
    file.execute_batch("BEGIN IMMEDIATE").unwrap();
    keys(&["shift-cmd-z", "shift-cmd-z"], window, cx);
    file.execute_batch("COMMIT").unwrap();
    wait_until(window, cx, |window| cells(window).len() == 2);
    keys(&["shift-cmd-z"], window, cx);
    in_file(&sample, window, cx, &[&["Dune", "Sand"], &["Emma", ""]]);
}
