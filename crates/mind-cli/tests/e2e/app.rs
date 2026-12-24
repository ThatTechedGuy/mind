//! What: This file is responsible for testing the real `mind` program while the real app has the same notes
//! open.
//! Why: the user sees each change of an assistant at once, with the text that the user types at the same
//! time, and can take the change back.
//! How: the test opens the app on the file of a temporary HOME, and runs the program as Claude Code does.
//! The clock of the test goes on until the app looks for changes.

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, TestAppContext, Window};

use crate::{
    program::{Home, all},
    support::{click, keys, label, open_app, wait_for_saved, wait_until},
};

/// The time until the app looks for changes, and the time until the save of a note.
const LOOK: Duration = Duration::from_millis(250);
const SAVE: Duration = Duration::from_millis(300);

/// The labels of the elements `name` with the numbers 0, 1, and so on.
fn labels(window: &Window, name: &'static str) -> Vec<String> {
    (0u32..20)
        .map_while(|number| label(window, (name, number)))
        .collect()
}

/// Waits until the app shows the elements `name` with the labels `expected`.
fn shows(name: &'static str, expected: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| labels(window, name) == expected);
}

/// The assistant makes, renames, moves, and trashes pages, and takes its change back. Each step shows in the
/// sidebar of the open app.
#[gpui_kit::test]
fn the_open_app_shows_each_command(cx: &mut TestAppContext) {
    let home = Home::new();
    cx.executor().allow_parking();
    let (window, _) = open_app(home.paths(), cx);
    let trip = home.made(&["page", "new", "Trip", "--text", "# Days"]);
    shows("page-row", &["Trip"], window, cx);
    let plan = home.made(&["page", "new", "Plan"]);
    home.mind(&["page", "rename", &trip, "Holiday"]);
    shows("page-row", &["Holiday", "Plan"], window, cx);
    home.mind(&["page", "move", &plan, "--before", &trip]);
    shows("page-row", &["Plan", "Holiday"], window, cx);
    home.mind(&["page", "move", &plan, "--inside", &trip]);
    shows("page-row", &["Holiday"], window, cx);
    click(("page-row", 0u32), window, cx);
    shows("block", &["Days"], window, cx);
    home.mind(&["page", "trash", &trip]);
    shows("page-row", &[], window, cx);
    let last = &all(&home.json(&["change", "list"]), "changes", "id")[0];
    home.mind(&["change", "undo", last]);
    shows("page-row", &["Holiday"], window, cx);
}

/// The user types in a block, and the text is not saved. The program changes the same block and adds one.
/// Both changes stay, the caret stays, and the block has the mark of the assistant. Undo of the new block takes back
/// only that block, and Undo of the text in which the user wrote changes nothing.
#[gpui_kit::test]
fn a_command_during_typing_keeps_both(cx: &mut TestAppContext) {
    let home = Home::new();
    let id = home.made(&["page", "new", "Trip", "--text", "one\n\ntwo"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(home.paths(), cx);
    shows("page-row", &["Trip"], window, cx);
    click(("page-row", 0u32), window, cx);
    shows("block", &["one", "two"], window, cx);
    click(("block", 1u32), window, cx);
    keys(&["cmd-right", "' typed"], window, cx);
    home.mind(&["page", "edit", &id, "two", "good two"]);
    home.mind(&["block", "add", &id, "three"]);
    shows("block", &["one", "good two typed", "three"], window, cx);
    keys(&["'!"], window, cx);
    shows("block", &["one", "good two typed!", "three"], window, cx);
    wait_until(window, cx, |window| {
        let mark = label(window, ("change-bar", 1u64));
        mark.as_deref() == Some("Changed by Claude Code")
    });
    cx.executor().advance_clock(SAVE);
    let page = uuid::Uuid::parse_str(&id).unwrap().into();
    wait_for_saved(&home.pages(), page, &["one", "good two typed!", "three"]);

    wait_until(window, cx, |window| {
        label(window, "undo-toast").as_deref() == Some("Claude Code changed “Trip”")
    });
    let changes = all(&home.json(&["change", "list"]), "changes", "id");
    let error = home.error(&["change", "undo", &changes[1]]);
    assert!(error.contains("Nothing was taken back"), "{error}");
    home.mind(&["change", "undo", &changes[0]]);
    shows("block", &["one", "good two typed!"], window, cx);
}

/// The program adds a row and a filter to the database that the app shows.
#[gpui_kit::test]
fn the_open_table_shows_a_new_row_and_a_filter(cx: &mut TestAppContext) {
    let home = Home::new();
    let db = home.made(&["database", "new", "Tasks"]);
    home.mind(&["field", "new", &db, "Status", "one choice"]);
    home.mind(&["row", "new", &db, "Tent", "--values", "Status=Done"]);
    cx.executor().allow_parking();
    let (window, _) = open_app(home.paths(), cx);
    shows("page-row", &["Tasks"], window, cx);
    click(("page-row", 0u32), window, cx);
    let shows_rows = |expected: &[&str], cx: &mut TestAppContext| {
        cx.executor().advance_clock(LOOK);
        wait_until(window, cx, |window| {
            let cells = ["database-cell-0-0", "database-cell-1-0"];
            let rows = cells.into_iter().filter_map(|cell| label(window, cell));
            rows.collect::<Vec<_>>() == expected
        });
    };
    shows_rows(&["Tent"], cx);
    home.mind(&["row", "new", &db, "Stove", "--values", "Status=Open"]);
    shows_rows(&["Tent", "Stove"], cx);
    home.mind(&["view", "edit", &db, "Table", "--filters", "Status is Open"]);
    shows_rows(&["Stove"], cx);
}
