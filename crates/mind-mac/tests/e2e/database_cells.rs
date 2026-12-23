//! What: This file is responsible for testing the edit of cells in a table view. The tests type in cells,
//! move with the keys of a spreadsheet, copy and paste ranges, clear them, and take it back.
//! Why: a table that loses a typed value, or puts it in the wrong cell, damages the data of the user.
//! How: each test uses only the keys after one click, reads the cells on the screen, and then reads the
//! same values from the file.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, SharedString, TestAppContext,
    test::TestWindowExt as _,
};
use mind_core::FieldKind;

use crate::{
    databases::{Sample, cells, open_database},
    support::{TempFolder, keys, label, open_app, wait_until},
};

/// Clicks the cell at `line` and `column` of the table.
fn click_cell(line: usize, column: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        let id = SharedString::from(format!("database-cell-{line}-{column}"));
        window.click(id, cx);
    })
    .unwrap();
}

/// The cells of the table on the screen.
fn shown(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Vec<String>> {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        cells(window)
    })
    .unwrap()
}

/// The cells of the database in the file, after all the writes before this read.
fn saved(sample: &Sample, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Vec<String>> {
    let screen = shown(window, cx);
    let read = || -> Vec<Vec<String>> {
        let (tree, content) = (block_on(sample.pages.tree()).unwrap(), sample.content());
        tree.children(Some(sample.id))
            .iter()
            .map(|&row| {
                (content.fields().iter())
                    .map(|field| content.text(&tree, row, field))
                    .collect()
            })
            .collect()
    };
    // The app writes on its own database thread.
    wait_until(window, cx, |_| read() == screen);
    read()
}

#[gpui_kit::test]
fn the_keys_of_a_spreadsheet_edit_the_cells(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Text, FieldKind::Number, FieldKind::Checkbox];
    let rows: [&[&str]; 3] = [
        &["Dune", "Sand", "9.5", "Yes"],
        &["Emma", "Tea", "8", ""],
        &["Ulysses", "", "", ""],
    ];
    let sample = Sample::new(&folder, &kinds, &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // Typed text takes the place of the value, with all its letters. Tab saves and goes right.
    click_cell(0, 1, window, cx);
    keys(&["'Spice", "tab", "'10", "enter"], window, cx);
    assert_eq!(shown(window, cx)[0], ["Dune", "Spice", "10", "Yes"]);

    // Enter went down to the number of "Emma". Enter opens it, with the caret after its text.
    keys(&["enter", "'.25", "down"], window, cx);
    assert_eq!(shown(window, cx)[1], ["Emma", "Tea", "8.25", ""]);

    // Letters are not a number: the input stays open and tells why. Esc keeps the old value.
    keys(&["'many", "enter"], window, cx);
    cx.update_window(window, |_, window, _| {
        let problem = label(window, "database-cell-problem").unwrap();
        assert!(problem.contains("many"), "{problem}");
    })
    .unwrap();
    keys(&["escape"], window, cx);
    assert_eq!(shown(window, cx)[2], ["Ulysses", "", "", ""]);

    // The space bar checks a checkbox. A title is a cell as the others, and renames the page.
    keys(
        &["right", "' ", "left", "left", "left", "'Odyssey", "enter"],
        window,
        cx,
    );
    assert_eq!(shown(window, cx)[2], ["Odyssey", "", "", "Yes"]);

    // ⌘Z takes back one change at a time, also a title, and ⇧⌘Z does it again.
    keys(&["cmd-z", "cmd-z"], window, cx);
    assert_eq!(shown(window, cx)[2], ["Ulysses", "", "", ""]);
    keys(&["shift-cmd-z", "shift-cmd-z"], window, cx);
    assert_eq!(shown(window, cx)[2], ["Odyssey", "", "", "Yes"]);

    let screen = shown(window, cx);
    assert_eq!(saved(&sample, window, cx), screen);
}

#[gpui_kit::test]
fn a_range_copies_pastes_and_clears_in_one_step(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Text, FieldKind::Number];
    let rows: [&[&str]; 3] = [
        &["Dune", "Sand", "9.5"],
        &["Emma", "Tea", "8"],
        &["Ulysses", "Sea", "7"],
    ];
    let sample = Sample::new(&folder, &kinds, &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    let before = shown(window, cx);

    // ⇧ with the arrows selects two rows and two columns.
    click_cell(0, 1, window, cx);
    keys(&["shift-right", "shift-down", "cmd-c"], window, cx);
    let copied = cx.update(|cx| cx.read_from_clipboard()).unwrap().text();
    assert_eq!(copied.as_deref(), Some("Sand\t9.5\nTea\t8"));

    // The paste goes from the first selected cell. The rows past the end of the table stay out.
    keys(&["down", "down", "left"], window, cx);
    click_cell(1, 1, window, cx);
    keys(&["cmd-v"], window, cx);
    let pasted = [
        ["Dune", "Sand", "9.5"],
        ["Emma", "Sand", "9.5"],
        ["Ulysses", "Tea", "8"],
    ];
    assert_eq!(shown(window, cx), pasted);

    // The pasted cells are selected, thus Backspace clears them. Each step has its own Undo.
    keys(&["backspace"], window, cx);
    assert_eq!(
        shown(window, cx)[1..],
        [["Emma", "", ""], ["Ulysses", "", ""]]
    );
    keys(&["cmd-z"], window, cx);
    assert_eq!(shown(window, cx), pasted);
    keys(&["cmd-z"], window, cx);
    assert_eq!(shown(window, cx), before);

    // One copied cell fills the selection. Text that is not a number keeps the old number, and Mind
    // tells the user.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("Sun".to_owned())));
    click_cell(0, 1, window, cx);
    keys(
        &["shift-right", "shift-down", "shift-down", "cmd-v"],
        window,
        cx,
    );
    assert!(
        cx.has_pending_prompt(),
        "Mind tells which cells did not change"
    );
    cx.simulate_prompt_answer("OK");
    let filled = [
        ["Dune", "Sun", "9.5"],
        ["Emma", "Sun", "8"],
        ["Ulysses", "Sun", "7"],
    ];
    assert_eq!(shown(window, cx), filled);
    assert_eq!(saved(&sample, window, cx), filled);
}
