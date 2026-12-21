//! What: This file is responsible for testing the sort of a table (step 5.4). The test sorts a
//! column from A to Z with the column handle, and from Z to A with a right-click on a cell. It
//! sorts another column with "/" in a cell. It checks that numbers sort as numbers, that an
//! empty cell goes last, that the header row stays first, that the caret goes with its cell,
//! that ⌘Z gives the old order back, and that a restart keeps the order.
//! Why: a sort changes the order of the rows (decision 3 of Slice 5). When it puts a cell in
//! the wrong row, the user loses the meaning of the table, and a wrong save shows only after a
//! restart.
//! How: it makes the table with the slash menu on an empty page, and types a name and a number
//! in each row. It reads the grid from the labels of the cells, and types a letter after a sort
//! to see where the caret is. Then it closes the window, reads the database, and opens the app
//! again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::BlockKind;

use crate::{
    support::{TempFolder, click, keys, label, open_app, wait_until},
    table_menu::{grid, hover_cell, menu, want},
};

#[gpui_kit::test]
fn a_sort_changes_the_order_of_the_rows_with_an_undo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Sort", vec![String::new()])).unwrap();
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
    // Tab in the last cell adds a row. "fig" has no number, and "100" is more than "9".
    let letters = [
        "'Name", "tab", "'Qty", "tab", "'pear", "tab", "'10", "tab", "'Apple", "tab", "'9", "tab",
        "'fig", "tab", "tab", "'kiwi", "tab", "'100",
    ];
    keys(&letters, window, cx);
    let start = [
        ["Name", "Qty"],
        ["pear", "10"],
        ["Apple", "9"],
        ["fig", ""],
        ["kiwi", "100"],
    ];
    assert_eq!(grid(window, cx), want(&start));

    // Header row on, from the menu of a cell, thus the first row stays where it is.
    menu(("cell", 2), true, 9, window, cx);
    // The column handle of "Qty": Sort A → Z puts 9 before 10 and 100, and the empty cell last.
    hover_cell(3, window, cx);
    menu(("column-handle", 3), false, 7, window, cx);
    let up = [
        ["Name", "Qty"],
        ["Apple", "9"],
        ["pear", "10"],
        ["kiwi", "100"],
        ["fig", ""],
    ];
    assert_eq!(grid(window, cx), want(&up));

    // A right-click on "100": Sort Z → A, with the empty cell still last. The caret goes with
    // "100" to its new row, thus the typed letter shows in it.
    menu(("cell", 12), true, 12, window, cx);
    keys(&["'x"], window, cx);
    let down = [
        ["Name", "Qty"],
        ["kiwi", "x100"],
        ["pear", "10"],
        ["Apple", "9"],
        ["fig", ""],
    ];
    assert_eq!(grid(window, cx), want(&down));
    // ⌘Z takes back the letter, and then the sort.
    keys(&["cmd-z", "cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&up));

    // "/" in a cell shows the sorts, and the first one sorts the column of the cell: the names
    // go in the order of the letters, with no regard to capitals.
    click(("cell", 8u32), window, cx);
    keys(&["'/sort"], window, cx);
    let items = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (0u32..3)
                .filter_map(|item| label(window, ("slash-item", item)))
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(items, ["Sort A → Z", "Sort Z → A"]);
    keys(&["enter"], window, cx);
    let names = [
        ["Name", "Qty"],
        ["Apple", "9"],
        ["fig", ""],
        ["kiwi", "100"],
        ["pear", "10"],
    ];
    assert_eq!(grid(window, cx), want(&names));

    // The database keeps the order of the rows and the cells, and the header row.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let want_texts: Vec<String> = names
        .iter()
        .flatten()
        .map(|text| text.to_string())
        .collect();
    let mut saved = (Vec::new(), false);
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        let blocks = document.blocks();
        let cells = blocks
            .iter()
            .filter(|block| block.kind() == BlockKind::TableCell);
        let header = blocks[0]
            .kind()
            .table()
            .is_some_and(|table| table.header_row);
        saved = (cells.map(|cell| cell.text().to_owned()).collect(), header);
        if saved == (want_texts.clone(), true) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, (want_texts, true));

    // After a restart, the table shows the same order.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("cell", 2u32)).is_some()
    });
    assert_eq!(grid(window, cx), want(&names));
}
