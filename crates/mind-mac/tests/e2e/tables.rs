//! What: This file is responsible for testing a new table in a note (step 5.1). The test checks
//! that `/table` makes 2 columns and 3 rows, that the user types in a cell, that a key in a cell
//! draws again only its row, that the keys that could break a table do nothing in a cell, that ⌘Z
//! takes back typed text, and that a restart keeps the table.
//! Why: a table is blocks in the flat page, and each row of the list draws the cells of one row.
//! A key that splits, joins, indents, or turns a cell breaks the table at once, and the user
//! loses the shape of the grid.
//! How: it makes the table with the slash menu, as the user does, and types and presses keys in
//! the cells. It reads the rows and the cells from their labels. Then it closes the window, reads
//! the database, and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, Keystroke, TestAppContext,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_editor::{BlockKind, Table};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The block indexes of the cells of a new table that starts at block 0: two in each row.
const CELLS: [u32; 6] = [2, 3, 5, 6, 8, 9];

/// The number of paragraphs after the table, thus many rows are on the screen.
const LINES: usize = 12;

/// The text of each cell, and whether each row of the table shows. `None` for a cell that does
/// not show.
fn cells(window: AnyWindowHandle, cx: &mut TestAppContext) -> (Vec<Option<String>>, bool) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let rows = [0u32, 1, 4, 7]
            .iter()
            .all(|&row| window.try_find(("block", row)).is_some());
        let cells = CELLS.map(|cell| label(window, ("cell", cell))).to_vec();
        (cells, rows)
    })
    .unwrap()
}

/// `Some` text for each cell.
fn texts(texts: [&str; 6]) -> (Vec<Option<String>>, bool) {
    (texts.map(|text| Some(text.to_owned())).to_vec(), true)
}

#[gpui_kit::test]
fn a_table_takes_text_in_its_cells_and_keeps_its_shape(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let lines = (0..LINES).map(|line| format!("Line {line}"));
    let id =
        block_on(service.add("Table", [String::new()].into_iter().chain(lines).collect())).unwrap();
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

    // The slash menu makes a table of 3 rows with 2 empty cells, and the caret is in the first
    // cell. A cell has no row of its own.
    click(("block", 0u32), window, cx);
    keys(&["'/table", "enter", "'Pea"], window, cx);
    assert_eq!(cells(window, cx), texts(["Pea", "", "", "", "", ""]));

    // A key in a cell draws again only the row of the cell. The other rows on the screen come
    // from the last frame. The key goes in as on a real keyboard.
    let shown = cx
        .update_window(window, |_, window, cx| {
            window.reset_layout_stats();
            let mut key = Keystroke::parse("r").unwrap();
            key.key_char = Some("r".to_owned());
            window.dispatch_keystroke(key, cx);
            (0u32..30)
                .filter(|block| window.try_find(("block", *block)).is_some())
                .count()
        })
        .unwrap();
    cx.run_until_parked();
    let reused = cx
        .update_window(window, |_, window, _| {
            window.layout_stats().views_reused as usize
        })
        .unwrap();
    assert!(shown > LINES, "only {shown} rows are on the screen");
    assert!(
        reused >= shown - 1,
        "{reused} rows drawn from the last frame, of {shown}"
    );
    assert_eq!(cells(window, cx), texts(["Pear", "", "", "", "", ""]));
    // Enter moves the caret to the cell below, and draws again only the rows of the two cells.
    cx.update_window(window, |_, window, cx| {
        window.reset_layout_stats();
        window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let reused = cx
        .update_window(window, |_, window, _| {
            window.layout_stats().views_reused as usize
        })
        .unwrap();
    assert!(
        reused >= shown - 2,
        "{reused} rows drawn from the last frame, of {shown}"
    );
    keys(&["up"], window, cx);
    let row_of_a_cell = cx
        .update_window(window, |_, window, _| window.try_find(("block", 2u32)))
        .unwrap();
    assert!(row_of_a_cell.is_none());

    // Backspace at the start of the cell changes nothing, and the caret stays in the cell.
    keys(&["cmd-left", "backspace", "'x"], window, cx);
    assert_eq!(cells(window, cx), texts(["xPear", "", "", "", "", ""]));

    // A typed shortcut and a "/" stay text in a cell. The slash menu shows the actions of the
    // table, not the kinds, which would break the table, and Esc closes it.
    click(("cell", 3u32), window, cx);
    keys(&["'# 3/"], window, cx);
    assert_eq!(cells(window, cx), texts(["xPear", "# 3/", "", "", "", ""]));
    let first = cx
        .update_window(window, |_, window, _| label(window, ("slash-item", 0u32)))
        .unwrap();
    assert_eq!(first.as_deref(), Some("Insert above"));
    keys(&["escape"], window, cx);

    // Lines on the clipboard go down the column, one line in each cell, as in a spreadsheet.
    // The third line adds a row.
    click(("cell", 6u32), window, cx);
    cx.write_to_clipboard(ClipboardItem::new_string("a\nb\nc".to_owned()));
    keys(&["cmd-v"], window, cx);
    assert_eq!(
        cells(window, cx),
        texts(["xPear", "# 3/", "", "a", "", "b"])
    );
    let added = cx
        .update_window(window, |_, window, _| label(window, ("cell", 12u32)))
        .unwrap();
    assert_eq!(added.as_deref(), Some("c"));

    // ⌘Z takes back the paste and the typed text of the second cell, and the table stays.
    keys(&["cmd-z", "cmd-z"], window, cx);
    assert_eq!(cells(window, cx), texts(["xPear", "", "", "", "", ""]));

    // The database keeps the table, its rows, and its cells.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let cell = |text: &str| (text.to_owned(), BlockKind::CELL, 2);
    let row = (String::new(), BlockKind::TableRow, 1);
    let mut want = vec![(String::new(), BlockKind::Table(Table::NEW), 0)];
    want.extend([row.clone(), cell("xPear"), cell("")]);
    want.extend([row.clone(), cell(""), cell(""), row, cell(""), cell("")]);
    want.extend((0..LINES).map(|line| (format!("Line {line}"), BlockKind::Paragraph, 0)));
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

    // After a restart, the table shows its rows and the text of its cells.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("cell", 2u32)).is_some()
    });
    assert_eq!(cells(window, cx), texts(["xPear", "", "", "", "", ""]));
}
