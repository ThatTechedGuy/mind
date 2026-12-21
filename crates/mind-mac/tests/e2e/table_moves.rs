//! What: This file is responsible for testing the keys that move in a table (step 5.2). The test
//! checks Tab, ⇧Tab, Enter, ⇧Enter, the arrows, and ⌘A in the cells. It checks that Tab in the
//! last cell and Enter in the last row add a row, and that one ⌘Z takes the row back. It checks
//! that ↓ from the last row of a table at the end of the page adds a line below the table, and
//! that a restart keeps the result.
//! Why: a table moves as a spreadsheet does (decision 2 of Slice 5). When a key goes to the
//! wrong cell, the user types into the wrong place.
//! How: it makes the table with the slash menu on an empty page, thus the table ends the page.
//! It types a letter after each move, and reads the cells from their labels, thus each letter
//! shows where the caret was. Then it closes the window, reads the database, and opens the app
//! again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::{BlockKind, Table};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The text of each cell on the page, in the order of reading.
fn cells(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..20)
            .filter_map(|cell| label(window, ("cell", cell)))
            .collect()
    })
    .unwrap()
}

/// The label of the row of block `block`, or `None` when it has no row.
fn block(window: AnyWindowHandle, block: u32, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(window, |_, window, _| label(window, ("block", block)))
        .unwrap()
}

#[gpui_kit::test]
fn the_keys_move_in_a_table_as_in_a_spreadsheet(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Grid", vec![String::new()])).unwrap();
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

    // Tab goes to the end of the next cell, also in the next row. ⇧Tab goes back one cell.
    let keys_of_tab = ["'a", "tab", "'b", "tab", "'c", "shift-tab", "'B"];
    keys(&keys_of_tab, window, cx);
    assert_eq!(cells(window, cx), ["a", "bB", "c", "", "", ""]);

    // Enter goes to the end of the cell below.
    keys(&["enter", "'d", "enter", "'e"], window, cx);
    assert_eq!(cells(window, cx), ["a", "bB", "c", "d", "", "e"]);

    // Enter in the last row adds a row, and one ⌘Z takes it back. The caret stays in the cell.
    keys(&["enter"], window, cx);
    assert_eq!(cells(window, cx), ["a", "bB", "c", "d", "", "e", "", ""]);
    keys(&["cmd-z", "'E"], window, cx);
    assert_eq!(cells(window, cx), ["a", "bB", "c", "d", "", "Ee"]);

    // Tab in the last cell adds a row, and ⇧Enter adds a line break in the cell.
    keys(&["tab", "'g", "shift-enter", "'h"], window, cx);
    assert_eq!(
        cells(window, cx),
        ["a", "bB", "c", "d", "", "Ee", "g\nh", ""]
    );

    // ↑ goes to the line above in the cell, then to the cell above. → at the end of a cell
    // goes to the next cell, and ← at the start of a cell goes to the cell before. Each key
    // gets a frame, thus the caret moves on the lines of the last frame.
    for key in ["up", "up", "'U", "right", "'R", "left", "left", "'L"] {
        keys(&[key], window, cx);
    }
    assert_eq!(
        cells(window, cx),
        ["a", "bB", "c", "d", "UL", "REe", "g\nh", ""]
    );

    // ↓ from the last row of a table at the end of the page adds a line below the table.
    for key in ["down", "down", "down", "'Z"] {
        keys(&[key], window, cx);
    }
    assert_eq!(block(window, 13, cx).as_deref(), Some("Z"));
    // ↑ from the line goes into the cell under the caret, on its last line.
    for key in ["up", "cmd-left", "'Y"] {
        keys(&[key], window, cx);
    }
    assert_eq!(
        cells(window, cx),
        ["a", "bB", "c", "d", "UL", "REe", "g\nYh", ""]
    );

    // ⌘A selects the text of the cell. Two more select the whole table, and Backspace removes
    // it. ⌘Z brings it back.
    keys(&["cmd-a", "'W"], window, cx);
    assert_eq!(
        cells(window, cx),
        ["a", "bB", "c", "d", "UL", "REe", "W", ""]
    );
    keys(&["cmd-a", "cmd-a", "backspace"], window, cx);
    assert_eq!(cells(window, cx), Vec::<String>::new());
    assert_eq!(block(window, 0, cx).as_deref(), Some("Z"));
    keys(&["cmd-z"], window, cx);
    assert_eq!(
        cells(window, cx),
        ["a", "bB", "c", "d", "UL", "REe", "W", ""]
    );

    // The database keeps the four rows and the line below the table.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let cell = |text: &str| (text.to_owned(), BlockKind::TableCell, 2);
    let row = (String::new(), BlockKind::TableRow, 1);
    let mut want = vec![(String::new(), BlockKind::Table(Table::NEW), 0)];
    for pair in [["a", "bB"], ["c", "d"], ["UL", "REe"], ["W", ""]] {
        want.extend([row.clone(), cell(pair[0]), cell(pair[1])]);
    }
    want.push(("Z".to_owned(), BlockKind::Paragraph, 0));
    let mut saved = Vec::new();
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        saved = document
            .blocks()
            .iter()
            .map(|block| (block.text().to_owned(), block.kind(), block.depth()))
            .collect();
        if saved == want {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, want);

    // After a restart, the table shows its four rows.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("cell", 2u32)).is_some()
    });
    assert_eq!(
        cells(window, cx),
        ["a", "bB", "c", "d", "UL", "REe", "W", ""]
    );
}
