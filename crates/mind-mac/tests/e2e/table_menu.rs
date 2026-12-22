//! What: This file is responsible for testing the rows and the columns of a table (step 5.3). The
//! test opens the table menu with the row handle, the column handle, a right-click on a cell, and
//! "/" in a cell, and it adds a row and a column with the `+` bars. It also duplicates and
//! deletes the whole table from the menu. A second test selects many rows and columns with ⇧
//! and the handles, and deletes them. It checks the cells after each action, that ⌘Z takes
//! an action back, and that a restart keeps the result.
//! Why: the user changes the rows and the columns of a table with the mouse, with no new
//! shortcut (decision 9 of Slice 5). Each way must open the same menu and give the same ops.
//! How: it makes the table with the slash menu on an empty page, types a letter in each cell,
//! and moves the pointer over a cell, thus the controls of the table show. It reads the grid
//! from the labels of the rows and the cells. Then it closes the window, reads the database,
//! and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, Modifiers, TestAppContext,
    test::{ClickOptions, TestWindowExt as _},
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The text of each cell on the page, row by row. A row block starts a row.
pub(crate) fn grid(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Vec<String>> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut rows: Vec<Vec<String>> = Vec::new();
        for block in 1u32..60 {
            if let Some(text) = label(window, ("cell", block)) {
                rows.last_mut().expect("a cell is in a row").push(text);
            } else if window.try_find(("block", block)).is_some() {
                rows.push(Vec::new());
            }
        }
        rows
    })
    .unwrap()
}

/// The grid that `grid` returns, from string slices.
pub(crate) fn want<const N: usize>(rows: &[[&str; N]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|row| row.iter().map(|text| text.to_string()).collect())
        .collect()
}

/// Moves the pointer over cell `cell`, thus its table shows its controls.
pub(crate) fn hover_cell(cell: u32, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.hover(("cell", cell), cx))
        .unwrap();
}

/// Clicks or right-clicks `id`, which opens the table menu, and clicks the entry at `entry`.
pub(crate) fn menu(
    id: (&'static str, u32),
    right: bool,
    entry: usize,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| match right {
        true => window.right_click(id, cx),
        false => window.click(id, cx),
    })
    .unwrap();
    wait_until(window, cx, |window| window.try_find("popup-menu").is_some());
    cx.update_window(window, |_, window, cx| {
        window.within("popup-menu").click(entry, cx)
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_table_menu_changes_rows_and_columns(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Menu", vec![String::new()])).unwrap();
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
    assert_eq!(
        grid(window, cx),
        want(&[["a", "b"], ["c", "d"], ["e", "f"]])
    );

    // The controls show only on the table under the pointer: the handle of the row of "c", and
    // the handle of its column on the first row.
    let shown = |id: (&'static str, u32), cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, _| window.try_find(id).is_some())
            .unwrap()
    };
    assert!(!shown(("row-handle", 4), cx));
    hover_cell(5, window, cx);
    assert!(shown(("row-handle", 4), cx) && shown(("column-handle", 2), cx));
    assert!(!shown(("row-handle", 1), cx));

    // The row handle: Insert below adds an empty row, and the caret goes into it.
    menu(("row-handle", 4), false, 1, window, cx);
    keys(&["'g"], window, cx);
    let rows = [["a", "b"], ["c", "d"], ["g", ""], ["e", "f"]];
    assert_eq!(grid(window, cx), want(&rows));

    // The column handle: Duplicate column copies "b" and its column to the right.
    hover_cell(3, window, cx);
    menu(("column-handle", 3), false, 2, window, cx);
    keys(&["'h"], window, cx);
    let rows = [
        ["a", "b", "hb"],
        ["c", "d", "d"],
        ["g", "", ""],
        ["e", "f", "f"],
    ];
    assert_eq!(grid(window, cx), want(&rows));

    // A right-click on a cell: Delete row removes the row of "g". Header row makes the first
    // row a header. Delete column removes the first column.
    menu(("cell", 11), true, 7, window, cx);
    let rows = [["a", "b", "hb"], ["c", "d", "d"], ["e", "f", "f"]];
    assert_eq!(grid(window, cx), want(&rows));
    menu(("cell", 7), true, 9, window, cx);
    menu(("cell", 6), true, 8, window, cx);
    assert_eq!(
        grid(window, cx),
        want(&[["b", "hb"], ["d", "d"], ["f", "f"]])
    );

    // "/" in a cell shows the table actions, and the typed text finds them. A pick removes the
    // typed text and does the action: Duplicate row copies the row of "d" below it.
    click(("cell", 5u32), window, cx);
    keys(&["'/"], window, cx);
    let first = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            label(window, ("slash-item", 0u32))
        })
        .unwrap();
    assert_eq!(first.as_deref(), Some("Insert above"));
    keys(&["'dup"], window, cx);
    let items = cx
        .update_window(window, |_, window, _| {
            (0u32..3)
                .filter_map(|item| label(window, ("slash-item", item)))
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(
        items,
        ["Duplicate row", "Duplicate column", "Duplicate table"]
    );
    keys(&["enter"], window, cx);
    let rows = [["b", "hb"], ["d", "d"], ["d", "d"], ["f", "f"]];
    assert_eq!(grid(window, cx), want(&rows));

    // The `+` bars add a row at the end and a column at the right. ⌘Z takes back each one.
    hover_cell(2, window, cx);
    click(("table-add-row", 10u32), window, cx);
    hover_cell(2, window, cx);
    click(("table-add-column", 1u32), window, cx);
    let rows = [
        ["b", "hb", ""],
        ["d", "d", ""],
        ["d", "d", ""],
        ["f", "f", ""],
        ["", "", ""],
    ];
    assert_eq!(grid(window, cx), want(&rows));
    keys(&["cmd-z", "cmd-z"], window, cx);
    let rows = [["b", "hb"], ["d", "d"], ["d", "d"], ["f", "f"]];
    assert_eq!(grid(window, cx), want(&rows));

    // Duplicate table, at the end of the menu of a cell, puts a copy below the table. Delete
    // table, at the end of the menu of a row, removes the table. ⌘Z takes back each one.
    menu(("cell", 2), true, 15, window, cx);
    // The table block of the copy shows as an empty row.
    let mut two = want(&rows);
    two.push(Vec::new());
    two.extend(want(&rows));
    assert_eq!(grid(window, cx), two);
    keys(&["cmd-z"], window, cx);
    hover_cell(2, window, cx);
    menu(("row-handle", 1), false, 10, window, cx);
    assert_eq!(grid(window, cx), Vec::<Vec<String>>::new());
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&rows));

    // The database keeps the grid and the header row.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let want_texts = ["b", "hb", "d", "d", "d", "d", "f", "f"];
    let mut saved = (Vec::new(), false);
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        let blocks = document.blocks();
        let cells = blocks.iter().filter(|block| block.kind().is_cell());
        let header = blocks[0]
            .kind()
            .table()
            .is_some_and(|table| table.header_row);
        saved = (cells.map(|cell| cell.text().to_owned()).collect(), header);
        if saved == (want_texts.map(str::to_owned).to_vec(), true) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, (want_texts.map(str::to_owned).to_vec(), true));

    // After a restart, the table shows the same grid.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("cell", 2u32)).is_some()
    });
    assert_eq!(grid(window, cx), want(&rows));
}

/// Hovers cell `cell`, clicks `handle` with `modifiers`, and returns the label of the entry at
/// `entry` of the menu that opens. The menu stays open.
fn open_with(
    (handle, cell): ((&'static str, u32), u32),
    modifiers: Modifiers,
    entry: usize,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Option<String> {
    hover_cell(cell, window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let options = ClickOptions::new().with_modifiers(modifiers);
        window.click_with_options(handle, options, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| window.try_find("popup-menu").is_some());
    cx.update_window(window, |_, window, _| {
        let item = window.within("popup-menu").find(entry);
        item.label().map(str::to_owned)
    })
    .unwrap()
}

#[gpui_kit::test]
fn shift_click_on_the_handles_selects_rows_and_columns_to_delete(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Many", vec![String::new()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["'/table", "enter"], window, cx);
    let text = "a\tb\tc\nd\te\tf\ng\th\ti";
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    keys(&["cmd-v"], window, cx);
    // The rows are blocks 1, 5, and 9, and the cells are after them.
    let start = [["a", "b", "c"], ["d", "e", "f"], ["g", "h", "i"]];
    assert_eq!(grid(window, cx), want(&start));
    // The entry of Delete row in the menu of a row, and of Delete column in that of a column.
    let delete = 4;
    let pick = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.within("popup-menu").click(delete, cx)
        })
        .unwrap();
    };
    let (plain, shift) = (Modifiers::default(), Modifiers::shift());

    // After the paste, all the table is selected, but a click on the first row handle selects one
    // row. Escape closes its menu, and ⇧-click on the second handle selects both rows. The menu
    // deletes both, and one ⌘Z gives them back.
    let row = (("row-handle", 1), 2);
    let label = open_with(row, plain, delete, window, cx);
    assert_eq!(label.as_deref(), Some("Delete row"));
    keys(&["escape"], window, cx);
    let label = open_with((("row-handle", 5), 6), shift, delete, window, cx);
    assert_eq!(label.as_deref(), Some("Delete 2 rows"));
    pick(cx);
    assert_eq!(grid(window, cx), want(&[["g", "h", "i"]]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));

    // From the caret in "i", ⇧-click on the handle of the second column selects the last two
    // columns. A click on the handle of one of them keeps both, and the menu deletes both.
    click(("cell", 12u32), window, cx);
    let label = open_with((("column-handle", 3), 3), shift, delete, window, cx);
    assert_eq!(label.as_deref(), Some("Delete 2 columns"));
    keys(&["escape"], window, cx);
    let label = open_with((("column-handle", 4), 4), plain, delete, window, cx);
    assert_eq!(label.as_deref(), Some("Delete 2 columns"));
    pick(cx);
    assert_eq!(grid(window, cx), want(&[["a"], ["d"], ["g"]]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));

    // A click on a handle out of the selected columns selects only its column.
    open_with((("column-handle", 3), 3), plain, delete, window, cx);
    keys(&["escape"], window, cx);
    let label = open_with((("column-handle", 2), 2), plain, delete, window, cx);
    assert_eq!(label.as_deref(), Some("Delete column"));
    pick(cx);
    assert_eq!(
        grid(window, cx),
        want(&[["b", "c"], ["e", "f"], ["h", "i"]])
    );
}
