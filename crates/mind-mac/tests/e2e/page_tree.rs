//! What: This file is responsible for testing the page tree in the sidebar. The test checks the
//! chevron, the `+` button of a row, "Add a page inside", and the open pages after a restart.
//! Why: a page inside another page must show under it, and must go to the Trash and come back with
//! the page above it. The tree must look the same after a restart.
//! How: it makes pages inside a page as the user does, closes and opens the page, moves it to the
//! Trash, and takes that back. After each step, it reads the titles and the indents of the rows.
//! Then it opens the app again on the same files.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Pixels, TestAppContext, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_mac::theme::{REM_SIZE, TREE_INDENT};

use crate::{
    row_menu::{ADD_INSIDE, MOVE_TO_TRASH, OPEN_IN_NEW_TAB, menu_item},
    support::{TempFolder, click, label, open_app, wait_until},
};

/// Waits until the tree shows exactly `rows`: the title of each row and its depth.
pub fn wait_for_rows(rows: &[(&str, usize)], window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_for_section("page-row", "page-row-icon", rows, window, cx);
}

/// Waits until the section with the rows `row_id` and the icons `icon_id` shows exactly `rows`.
pub fn wait_for_section(
    row_id: &'static str,
    icon_id: &'static str,
    rows: &[(&str, usize)],
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    let indent = TREE_INDENT.to_pixels(REM_SIZE);
    wait_until(window, cx, |window| {
        let shown: Vec<(String, Pixels)> = (0u32..)
            .map_while(|row| {
                let icon = window.try_find((icon_id, row))?;
                Some((label(window, (row_id, row))?, icon.bounds().left()))
            })
            .collect();
        // The first row is always at the top level.
        shown.len() == rows.len()
            && shown
                .iter()
                .zip(rows)
                .all(|((title, left), (name, depth))| {
                    title == name && *left == shown[0].1 + indent * *depth as f32
                })
    });
}

/// Puts the pointer on the row `row`, which shows its buttons, and clicks the button `button`.
pub fn click_in_row(
    button: &'static str,
    row: u32,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    hover_and_click(("page-row", row), (button, row), window, cx);
}

/// Puts the pointer on `row`, a row of a section, and clicks its button `button`.
pub fn hover_and_click(
    row: (&'static str, u32),
    button: (&'static str, u32),
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| {
        window.hover(row, cx);
        window.render_frame(cx);
        window.click(button, cx);
    })
    .unwrap();
}

/// Types `title` in the row `row`, after a double-click on it.
pub fn name(row: u32, title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.double_click(("page-row", row), cx);
        window.render_frame(cx);
        window.input(title, cx);
        window.press("enter", cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn pages_nest_and_the_tree_stays_after_a_restart(
    cx: &mut TestAppContext,
    restart: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(&folder.paths().database).unwrap());
    for title in ["Home", "Work"] {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Home", 0), ("Work", 0)], window, cx);

    // The `+` button of a row makes a page inside it, and opens the page of the row.
    click_in_row("page-row-add", 0, window, cx);
    wait_for_rows(&[("Home", 0), ("Untitled", 1), ("Work", 0)], window, cx);
    name(1, "Garden", window, cx);
    // "Add a page inside" in the menu does the same, one level deeper.
    menu_item(1, ADD_INSIDE, window, cx);
    wait_for_rows(
        &[("Home", 0), ("Garden", 1), ("Untitled", 2), ("Work", 0)],
        window,
        cx,
    );
    name(2, "Seeds", window, cx);
    // The second page inside Home goes after the first, and after the pages inside it.
    click_in_row("page-row-add", 0, window, cx);
    let all = [
        ("Home", 0),
        ("Garden", 1),
        ("Seeds", 2),
        ("Untitled", 1),
        ("Work", 0),
    ];
    wait_for_rows(&all, window, cx);

    // The chevron closes a page, and does not open its note. A page with no pages inside has no
    // chevron. Garden is still open when Home opens again.
    click_in_row("page-row-chevron", 0, window, cx);
    wait_for_rows(&[("Home", 0), ("Work", 0)], window, cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find(("page-row-chevron", 1u32)).is_none());
        assert_ne!(label(window, ("tab", 0u32)).as_deref(), Some("Home"));
    })
    .unwrap();
    click_in_row("page-row-chevron", 0, window, cx);
    wait_for_rows(&all, window, cx);

    // Home goes to the Trash with all the pages inside it. Undo puts them back.
    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("Work", 0)], window, cx);
    click("undo", window, cx);
    wait_for_rows(&all, window, cx);

    // After a restart, Home is open and Garden is closed, as the user left them. A click on a
    // page inside another page opens its note.
    click_in_row("page-row-chevron", 1, window, cx);
    let closed = [("Home", 0), ("Garden", 1), ("Untitled", 1), ("Work", 0)];
    wait_for_rows(&closed, window, cx);
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    restart.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), restart);
    wait_for_rows(&closed, window, restart);
    menu_item(1, OPEN_IN_NEW_TAB, window, restart);
    wait_until(window, restart, |window| {
        label(window, "page-title").as_deref() == Some("Garden")
    });
}
