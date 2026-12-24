//! What: This file is responsible for testing the widths of a table (step 5.7). The test drags the
//! edge of a column, uses "Fit to page width", and scrolls a table that is wider than the page.
//! It checks that each row shows the new width during the drag, that a width stops at 48 pixels,
//! that each change is one ⌘Z, and that a restart keeps the widths.
//! Why: a width that only one row shows breaks the grid, a scroll that moves only one row breaks
//! it too, and a wrong save shows only after a restart.
//! How: it makes the table with the slash menu on an empty page, and types a letter in each cell.
//! It reads the widths and the places of the cells from their bounds. It drags the edges with
//! the mouse, and turns the wheel to the side on a row. Then it moves a column of the scrolled
//! table with its handle, closes the window, reads the database, and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Pixels, Point, ScrollDelta, TestAppContext, Window, point,
    px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    support::{TempFolder, click, keys, open_app, wait_until},
    table_drag::drag_and_read,
    table_menu::{grid, hover_cell, menu, want},
};

/// The entry of Fit to page width in the menu of a cell: the last one.
const FIT: usize = 14;

/// The width of the cells `cells` in the window.
fn widths(window: &Window, cells: &[u32]) -> Vec<Pixels> {
    let width = |&cell: &u32| window.find(("cell", cell)).bounds().size.width;
    cells.iter().map(width).collect()
}

/// Hovers cell `cell` and drags the edge at its right to `by` pixels from the right side of the
/// cell. Returns the widths of `cells` just before the mouse up.
fn drag_edge(
    cell: u32,
    by: Pixels,
    cells: &[u32],
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Vec<Pixels> {
    hover_cell(cell, window, cx);
    let to = move |from: Point<Pixels>, window: &Window| {
        let right = window.find(("cell", cell)).bounds().right();
        vec![point(right + by, from.y)]
    };
    drag_and_read(("column-edge", cell), to, |w| widths(w, cells), window, cx)
}

/// The widths of `cells` after the last frame.
fn shown(cells: &[u32], window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Pixels> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        widths(window, cells)
    })
    .unwrap()
}

/// The left edge of `id` after the last frame.
fn left(id: (&'static str, u32), window: AnyWindowHandle, cx: &mut TestAppContext) -> Pixels {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find(id).bounds().left()
    })
    .unwrap()
}

#[gpui_kit::test]
fn widths_change_with_a_drag_a_fit_and_a_scroll_with_an_undo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Widths", vec![String::new()])).unwrap();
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
    let first = [2, 5, 8];
    assert_eq!(shown(&first, window, cx), [px(120.); 3]);

    // A drag of the edge of "a" 80 pixels to the right: each row shows the new width during
    // the drag, and the column keeps it after the drop.
    let during = drag_edge(2, px(80.), &first, window, cx);
    assert_eq!(during, [px(200.); 3]);
    assert_eq!(shown(&first, window, cx), [px(200.); 3]);
    // One ⌘Z gives the old width, and ⇧⌘Z gives the new width again.
    keys(&["cmd-z"], window, cx);
    assert_eq!(shown(&first, window, cx), [px(120.); 3]);
    keys(&["cmd-shift-z"], window, cx);
    assert_eq!(shown(&first, window, cx), [px(200.); 3]);
    // A drag to 20 pixels from the left side of the cell stops at the smallest width, and ⌘Z
    // takes it back.
    drag_edge(2, px(-180.), &[2], window, cx);
    assert_eq!(shown(&[2], window, cx), [px(48.)]);
    keys(&["cmd-z"], window, cx);

    // Fit to page width: the two columns fill the room of the page, which is the row of the
    // table block less its padding, and keep the proportion 200 : 120.
    menu(("cell", 2), true, FIT, window, cx);
    let room = cx
        .update_window(window, |_, window, _| {
            window.find(("block", 0u32)).bounds().size.width - px(4.)
        })
        .unwrap();
    let fitted = shown(&[2, 3], window, cx);
    let total = fitted[0] + fitted[1];
    assert!((total - room).abs() <= px(2.), "{fitted:?} in {room:?}");
    let ratio = fitted[0] / fitted[1];
    assert!((ratio - 200. / 120.).abs() < 0.02, "{fitted:?}");

    // The second column 120 pixels wider makes the table wider than the page. A turn of the
    // wheel to the side on the last row moves all the rows 100 pixels to the left, and the
    // column handle stays on its cell.
    drag_edge(3, px(120.), &[3], window, cx);
    let before = [left(("cell", 2), window, cx), left(("cell", 8), window, cx)];
    let side = ScrollDelta::Pixels(point(px(-100.), px(0.)));
    cx.update_window(window, |_, window, cx| {
        window.scroll(("cell", 8u32), side, cx)
    })
    .unwrap();
    let after = [left(("cell", 2), window, cx), left(("cell", 8), window, cx)];
    assert_eq!(after, [before[0] - px(100.), before[1] - px(100.)]);
    hover_cell(3, window, cx);
    let (handle, cell) = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let handle = window.find(("column-handle", 3u32)).bounds().center().x;
            (handle, window.find(("cell", 3u32)).bounds().center().x)
        })
        .unwrap();
    assert!(
        (handle - cell).abs() <= px(1.),
        "{handle:?} is not on {cell:?}"
    );

    // In the scrolled table, the handle of the second column to the left half of the first
    // column: the drop line shows gap 0, and the column goes there.
    let to_first = |from: Point<Pixels>, window: &Window| {
        let first = window.find(("cell", 2u32)).bounds();
        vec![point(first.center().x - px(10.), from.y)]
    };
    let read = |window: &Window| crate::support::label(window, "table-drop-line");
    let line = drag_and_read(("column-handle", 3), to_first, read, window, cx);
    assert_eq!(line.as_deref(), Some("0"));
    let moved = [["b", "a"], ["d", "c"], ["f", "e"]];
    assert_eq!(grid(window, cx), want(&moved));
    let widths_now = shown(&[2, 3], window, cx);
    assert_eq!(widths_now, [fitted[1] + px(120.), fitted[0]]);

    // The database keeps the widths in the table block.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let steps = |width: &Pixels| (f32::from(*width) / 4.).round() as u8;
    let want_widths: Vec<u8> = widths_now.iter().map(steps).collect();
    let mut saved = Vec::new();
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        // Before the save, the page has no table.
        if let Some(values) = document.blocks()[0].kind().table() {
            saved = values.widths[..2].to_vec();
        }
        if saved == want_widths {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, want_widths);

    // After a restart, the table shows the same grid and the same widths.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("cell", 2u32)).is_some()
    });
    assert_eq!(grid(window, cx), want(&moved));
    assert_eq!(shown(&[2, 3], window, cx), widths_now);
}

/// The left edge and the right edge of the room of the cells of a table that is block 0 of the
/// page, after the last frame: the row of the table block, less its padding.
fn room(window: AnyWindowHandle, cx: &mut TestAppContext) -> (Pixels, Pixels) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find(("block", 0u32)).bounds();
        (row.left() + px(2.), row.right() - px(2.))
    })
    .unwrap()
}

/// True when cell `cell` shows all of it in `room`, the left edge and the right edge of the room.
fn cell_shows(
    cell: u32,
    (left, right): (Pixels, Pixels),
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let cell = window.find(("cell", cell)).bounds();
        cell.left() >= left - px(1.) && cell.right() <= right + px(1.)
    })
    .unwrap()
}

#[gpui_kit::test]
fn tab_into_a_hidden_cell_scrolls_the_table(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Wide", vec![String::new()])).unwrap();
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
    // 8 columns of 120 pixels are wider than the page. The first row is block 1, and its cells
    // are blocks 2 to 9.
    let room = room(window, cx);
    for last in 3..9 {
        // The new column gets the caret, thus the last cell of the first row shows.
        hover_cell(last, window, cx);
        click(("table-add-column", 1u32), window, cx);
    }
    // A new column gets the caret, thus the last cell shows. ⇧Tab goes back to the first cell,
    // and Tab goes again to the last cell of the row: each cell that gets the caret shows.
    assert!(cell_shows(9, room, window, cx) && !cell_shows(2, room, window, cx));
    for cell in (2..=8).rev() {
        keys(&["shift-tab"], window, cx);
        assert!(cell_shows(cell, room, window, cx), "cell {cell} is hidden");
    }
    assert!(!cell_shows(9, room, window, cx));
    for cell in 3..=9 {
        keys(&["tab"], window, cx);
        assert!(cell_shows(cell, room, window, cx), "cell {cell} is hidden");
    }

    // In the scrolled table, the drop line of a row shows only on the part of the table that
    // shows: in the room, and in the margin of the `+` bar at its right. The last row is block
    // 19.
    hover_cell(9, window, cx);
    let below = |from: Point<Pixels>, window: &Window| {
        let last = window.find(("cell", 27u32)).bounds();
        vec![point(from.x, last.bottom() - px(4.))]
    };
    let read = |window: &Window| window.find("table-drop-line").bounds();
    let line = drag_and_read(("row-handle", 1), below, read, window, cx);
    let thick = line.size.height;
    assert!(
        line.left() >= room.0 - thick && line.right() <= room.1 + px(40.),
        "{line:?} is out of {room:?}"
    );
}
