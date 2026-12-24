//! What: This file is responsible for testing the selection and the copy of cells (step 5.5). The
//! test selects cells with ⇧ and the arrows, a drag, ⇧-click, the row handle, and the column
//! handle. It copies cells, makes them bold, cuts them, removes whole rows, a whole column, and the
//! whole table with Delete, only clears a smaller range, fills cells, and pastes text with tabs
//! that adds a row and a column. It checks the clipboard and the cells after each action, that
//! ⌘Z takes an action back, and that a restart keeps the result.
//! Why: the user selects and copies cells as in a spreadsheet (decision 5 of Slice 5). A wrong
//! range changes cells that the user did not select, and a wrong paste breaks the shape of the
//! table, which shows only after a restart.
//! How: it makes the table with the slash menu on an empty page, and types a letter in each
//! cell. It reads the grid from the labels of the cells, and the clipboard of the test app.
//! Then it closes the window, reads the bold and the fills from the database, and opens the
//! app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, ClipboardItem, Modifiers, TestAppContext,
    test::{ClickOptions, TestWindowExt as _},
};
use mind_core::{Database, PagesService};
use mind_editor::{Colour, Mark};

use crate::{
    support::{TempFolder, click, keys, open_app, wait_until},
    table_menu::{grid, hover_cell, menu, want},
};

/// The index of green and of blue in `Colour::ALL`, as in the ids of the colour menu.
const GREEN: u32 = 5;
const BLUE: u32 = 6;

/// The entry of Fill colour in the menu of a row and in the menu of a column.
const ROW_FILL: usize = 7;
const COLUMN_FILL: usize = 9;

#[gpui_kit::test]
fn cells_select_copy_fill_and_paste_with_an_undo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Cells", vec![String::new()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["'/table", "enter"], window, cx);
    let letters = [
        "'a", "tab", "'b", "tab", "'c", "tab", "'d", "tab", "'e", "tab", "'f",
    ];
    keys(&letters, window, cx);
    // The table is block 0, the rows are blocks 1, 4, and 7, and the cells are after them.
    let start = [["a", "b"], ["c", "d"], ["e", "f"]];
    assert_eq!(grid(window, cx), want(&start));
    let clipboard = |cx: &mut TestAppContext| cx.read_from_clipboard().and_then(|item| item.text());

    // ⇧→ at the end of "a" selects "a" and "b", and ⇧↓ adds the row below. ⌘C copies the
    // cells as text with tabs, and ⌘B makes all four bold.
    click(("cell", 2u32), window, cx);
    keys(&["shift-right", "shift-down", "cmd-c", "cmd-b"], window, cx);
    assert_eq!(clipboard(cx).as_deref(), Some("a\tb\nc\td"));

    // A drag from "a" to "d" selects the same cells, which are two whole rows. Cut clears them,
    // and ⌘Z takes it back. Delete removes the rows, and ⌘Z brings them back in one step.
    let drag = |from: u32, to: u32, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let from = window.find(("cell", from)).bounds().center();
            let to = window.find(("cell", to)).bounds().center();
            window.drag(from, to, cx);
        })
        .unwrap();
    };
    drag(2, 6, cx);
    keys(&["cmd-x"], window, cx);
    assert_eq!(grid(window, cx), want(&[["", ""], ["", ""], ["e", "f"]]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));
    drag(2, 6, cx);
    keys(&["delete"], window, cx);
    assert_eq!(grid(window, cx), want(&[["e", "f"]]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));

    // ⇧-click from "a" to "c" selects a part of a column, and Backspace only clears it.
    let shift_click = |cell: u32, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let shift = ClickOptions::new().with_modifiers(Modifiers::shift());
            window.click_with_options(("cell", cell), shift, cx);
        })
        .unwrap();
    };
    click(("cell", 2u32), window, cx);
    shift_click(5, cx);
    keys(&["backspace"], window, cx);
    assert_eq!(grid(window, cx), want(&[["", "b"], ["", "d"], ["e", "f"]]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));

    // ⇧-click from "a" to "e" selects the first column, and Backspace removes it.
    click(("cell", 2u32), window, cx);
    shift_click(8, cx);
    keys(&["backspace"], window, cx);
    assert_eq!(grid(window, cx), want(&[["b"], ["d"], ["f"]]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));

    // A drag from "a" to "f" selects the whole table, and Delete removes the table.
    drag(2, 9, cx);
    keys(&["delete"], window, cx);
    assert!(grid(window, cx).is_empty());
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));

    // The row handle selects the row of "c", and Fill colour gives it blue. The column handle
    // selects the column of "b", and gives it green. ⌘C then copies the column.
    hover_cell(5, window, cx);
    menu(("row-handle", 4), false, ROW_FILL, window, cx);
    click(("colour-highlight", BLUE), window, cx);
    // A click in the last row ends the selection of the row.
    click(("cell", 9u32), window, cx);
    hover_cell(3, window, cx);
    menu(("column-handle", 3), false, COLUMN_FILL, window, cx);
    click(("colour-highlight", GREEN), window, cx);
    keys(&["cmd-c"], window, cx);
    assert_eq!(clipboard(cx).as_deref(), Some("b\nd\nf"));

    // A paste of two rows of three cells at "e" adds a row and a column. A quoted cell keeps
    // its line break. ⌘Z takes back all of the paste.
    let pasted = "x\ty\tz\n\"1\n2\"\tw\tv\n";
    cx.write_to_clipboard(ClipboardItem::new_string(pasted.to_owned()));
    click(("cell", 8u32), window, cx);
    keys(&["cmd-v"], window, cx);
    let grown = [
        ["a", "b", ""],
        ["c", "d", ""],
        ["x", "y", "z"],
        ["1\n2", "w", "v"],
    ];
    assert_eq!(grid(window, cx), want(&grown));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));
    click(("cell", 8u32), window, cx);
    keys(&["cmd-v"], window, cx);
    assert_eq!(grid(window, cx), want(&grown));

    // The database keeps the text, the bold of the first four cells, and the fills.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let want_cells: Vec<(String, bool, Colour)> = [
        ("a", true, Colour::Default),
        ("b", true, Colour::Green),
        ("", false, Colour::Default),
        ("c", true, Colour::Blue),
        ("d", true, Colour::Green),
        ("", false, Colour::Default),
        ("x", false, Colour::Default),
        ("y", false, Colour::Green),
        ("z", false, Colour::Default),
        ("1\n2", false, Colour::Default),
        ("w", false, Colour::Default),
        ("v", false, Colour::Default),
    ]
    .into_iter()
    .map(|(text, bold, fill)| (text.to_owned(), bold, fill))
    .collect();
    let mut saved = Vec::new();
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        saved = document
            .blocks()
            .iter()
            .filter_map(|block| {
                let bold = block.spans().iter().next().is_some_and(|span| {
                    span.style.marks.contains(Mark::Bold) && span.range.len() == block.text().len()
                });
                let fill = block.kind().fill()?;
                Some((block.text().to_owned(), bold, fill))
            })
            .collect();
        if saved == want_cells {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, want_cells);

    // After a restart, the table shows the same cells.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("cell", 2u32)).is_some()
    });
    assert_eq!(grid(window, cx), want(&grown));
}
