//! What: This file is responsible for testing the drags of a table (step 5.6). The test moves a
//! row with its row handle and a column with its column handle, and adds rows and columns with a
//! drag of the corner. It checks that the format toolbar over the first row does not cover the
//! column handles, that a drag back of the corner takes away only what the same drag added, that
//! each drag is one ⌘Z, and that a restart keeps the table.
//! Why: a drag that puts a cell in the wrong row or column loses the meaning of the table, and a
//! wrong save shows only after a restart.
//! How: it makes the table with the slash menu on an empty page, and types a letter in each cell.
//! It drags the handles with the mouse, step by step, and reads the drop line or the new cells
//! while the button is down. It reads the grid from the labels of the cells. Then it closes the
//! window, reads the database, and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, InputEvent as _, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, Window, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    support::{TempFolder, click, keys, label, open_app, wait_until},
    table_menu::{grid, hover_cell, want},
};

/// The width of a new column at 100%.
const COLUMN: Pixels = px(120.);

/// Presses the mouse at the centre of `handle`, moves it through each point of `path`, which
/// gets the centre of the handle, in 8 steps to each, and lets it go at the last point. Returns
/// the label of `shown` just before the mouse up.
fn drag(
    handle: (&'static str, u32),
    path: impl Fn(Point<Pixels>, &Window) -> Vec<Point<Pixels>>,
    shown: &'static str,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Option<String> {
    drag_and_read(handle, path, |window| label(window, shown), window, cx)
}

/// Drags `handle` as `drag` does, and returns what `read` reads in the window just before the
/// mouse up.
pub(crate) fn drag_and_read<T>(
    handle: (&'static str, u32),
    path: impl Fn(Point<Pixels>, &Window) -> Vec<Point<Pixels>>,
    read: impl FnOnce(&Window) -> T,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> T {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find(handle).bounds().center();
        let modifiers = Modifiers::default();
        let send = |event, window: &mut Window, cx: &mut gpui_kit::App| {
            window.dispatch_event(event, cx);
            window.render_frame(cx);
        };
        // A real pointer moves onto the handle before the press, and the handle draws its hover.
        let onto = MouseMoveEvent {
            position: from,
            pressed_button: None,
            modifiers,
        };
        send(onto.to_platform_input(), window, cx);
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers,
            click_count: 1,
            first_mouse: false,
        };
        send(down.to_platform_input(), window, cx);
        let mut at = from;
        for target in path(from, window) {
            for step in 1..=8 {
                let fraction = step as f32 / 8.;
                let moved = MouseMoveEvent {
                    position: at + (target - at) * fraction,
                    pressed_button: Some(MouseButton::Left),
                    modifiers,
                };
                send(moved.to_platform_input(), window, cx);
            }
            at = target;
        }
        let shown = read(window);
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: 1,
        };
        send(up.to_platform_input(), window, cx);
        shown
    })
    .unwrap()
}

/// The bounds of `id` in the window.
fn bounds(
    id: impl Into<gpui_kit::ElementId>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Bounds<Pixels> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find(id).bounds()
    })
    .unwrap()
}

#[gpui_kit::test]
fn drags_move_rows_and_columns_and_add_cells_with_an_undo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Drag", vec![String::new()])).unwrap();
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

    // The handle of the first row, to the lower half of the last row: the drop line shows gap
    // 3, after the last row, and the row goes there with its cells.
    hover_cell(2, window, cx);
    let below = |from: Point<Pixels>, window: &Window| {
        let last = window.find(("cell", 8u32)).bounds();
        vec![point(from.x, last.bottom() - px(4.))]
    };
    let line = drag(("row-handle", 1), below, "table-drop-line", window, cx);
    assert_eq!(line.as_deref(), Some("3"));
    let rows = [["c", "d"], ["e", "f"], ["a", "b"]];
    assert_eq!(grid(window, cx), want(&rows));

    // ⇧→ selects the cells of the first row, and the format toolbar shows over them, but not
    // over the column handles. The handle of the first column, to the right half of the second
    // column: the column goes there with its cells.
    click(("cell", 2u32), window, cx);
    keys(&["shift-right"], window, cx);
    hover_cell(2, window, cx);
    wait_until(window, cx, |window| {
        window.try_find("format-toolbar").is_some()
    });
    let toolbar = bounds("format-toolbar", window, cx);
    let handle = bounds(("column-handle", 2u32), window, cx);
    assert!(
        !toolbar.intersects(&handle),
        "{toolbar:?} covers {handle:?}"
    );
    let right = |from: Point<Pixels>, window: &Window| {
        let second = window.find(("cell", 3u32)).bounds();
        vec![point(second.center().x + px(10.), from.y)]
    };
    let line = drag(("column-handle", 2), right, "table-drop-line", window, cx);
    assert_eq!(line.as_deref(), Some("2"));
    let columns = [["d", "c"], ["f", "e"], ["b", "a"]];
    assert_eq!(grid(window, cx), want(&columns));

    // The corner, two rows down and one column right, shows a table of 5 × 3. Back by one row,
    // it shows 4 × 3, and the drop adds one empty row and one empty column.
    hover_cell(8, window, cx);
    let row = bounds(("cell", 8u32), window, cx).size.height;
    let out_and_back = move |from: Point<Pixels>, _: &Window| {
        vec![
            point(from.x + COLUMN, from.y + row * 2.),
            point(from.x + COLUMN, from.y + row),
        ]
    };
    let out = move |from: Point<Pixels>, window: &Window| out_and_back(from, window)[..1].to_vec();
    let size = drag(("table-corner", 7), out, "table-grow", window, cx);
    assert_eq!(size.as_deref(), Some("5 × 3"));
    // That drag dropped 5 × 3: ⌘Z takes it back as one action.
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&columns));
    hover_cell(8, window, cx);
    let size = drag(("table-corner", 7), out_and_back, "table-grow", window, cx);
    assert_eq!(size.as_deref(), Some("4 × 3"));
    let grown = [["d", "c", ""], ["f", "e", ""], ["b", "a", ""], ["", "", ""]];
    assert_eq!(grid(window, cx), want(&grown));

    // Each drag is one ⌘Z, and ⇧⌘Z does them again.
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&columns));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&rows));
    keys(&["cmd-z"], window, cx);
    assert_eq!(grid(window, cx), want(&start));
    keys(&["cmd-shift-z", "cmd-shift-z", "cmd-shift-z"], window, cx);
    assert_eq!(grid(window, cx), want(&grown));

    // The database keeps the order of the cells and the new cells.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let want_texts: Vec<String> = grown.iter().flatten().map(|t| t.to_string()).collect();
    let mut saved = Vec::new();
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        let cells = document
            .blocks()
            .iter()
            .filter(|block| block.kind().is_cell());
        saved = cells.map(|cell| cell.text().to_owned()).collect();
        if saved == want_texts {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, want_texts);

    // After a restart, the table shows the same grid.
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
