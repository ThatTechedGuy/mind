//! What: This file is responsible for testing the block handle. The test checks its menu with Turn
//! into, Duplicate, and Delete, its `+` button, and Backspace after a divider.
//! Why: as in Notion, the user changes, copies, deletes, and adds whole blocks with the mouse.
//! A block goes with its children, and ⌘Z brings a deleted block back.
//! How: it opens an empty note as the user does, types a small list, and clicks the handle and
//! the items of its menu. A marker shows the kind and the depth of a block: "•" at the left
//! edge, "◦" one level deeper, and "1." for a numbered item. It reads the text and the marker
//! of each block after each step, and after 1 s, the text from the database.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, keys, label, open_app, wait_for_saved, wait_until};

/// The items of the menu of a block, by their place in it.
const TURN_INTO: usize = 0;
const DUPLICATE: usize = 1;
const DELETE: usize = 2;

/// The place of "Numbered list" in the Turn into menu: the order of `BlockKind::ALL`.
const NUMBERED: usize = 6;

/// The text and the marker label of each block on the page, from the top. A block with no
/// marker has an empty label.
fn page(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(String, String)> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|block| {
                let text = label(window, ("block", block))?;
                let marker = label(window, ("block-marker", block)).unwrap_or_default();
                Some((text, marker))
            })
            .collect()
    })
    .unwrap()
}

/// The page that `page` returns, from string slices.
fn want(blocks: &[(&str, &str)]) -> Vec<(String, String)> {
    blocks
        .iter()
        .map(|(text, marker)| (text.to_string(), marker.to_string()))
        .collect()
}

/// Opens the menu of block `block` with its drag handle, and clicks the item at `item`.
fn menu_item(block: u32, item: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.click(("block-handle", block), cx);
        window.render_frame(cx);
        window.within("popup-menu").click(item, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_block_handle_changes_copies_deletes_and_adds_blocks(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Handle", vec![String::new()])).unwrap();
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
    // A with its child B, and the paragraph C. The second Enter moves the empty item back, and
    // the third makes it a paragraph.
    keys(
        &[
            "'- A", "enter", "'B", "tab", "enter", "enter", "enter", "'C",
        ],
        window,
        cx,
    );
    assert_eq!(page(window, cx), want(&[("A", "•"), ("B", "◦"), ("C", "")]));

    // Turn into, then Numbered list, changes the kind of C.
    cx.update_window(window, |_, window, cx| {
        window.click(("block-handle", 2u32), cx);
        window.render_frame(cx);
        window.within("popup-menu").hover(TURN_INTO, cx);
        window.render_frame(cx);
        window.within("submenu").click(NUMBERED, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| window.try_find("popup-menu").is_none());
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "◦"), ("C", "1.")])
    );

    // Duplicate copies A with its child, below the child.
    menu_item(0, DUPLICATE, window, cx);
    let copied = want(&[("A", "•"), ("B", "◦"), ("A", "•"), ("B", "◦"), ("C", "1.")]);
    assert_eq!(page(window, cx), copied);

    // Delete removes the copy with its child, and ⌘Z brings both back.
    menu_item(2, DELETE, window, cx);
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "◦"), ("C", "1.")])
    );
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), copied);

    // `+` adds a paragraph below A and its child, and opens the slash menu in it.
    click(("block-add", 0u32), window, cx);
    assert!(label_of(("slash-item", 0u32), window, cx).is_some());
    assert_eq!(page(window, cx)[2], ("/".to_owned(), String::new()));
    keys(&["'quo", "enter"], window, cx);
    assert_eq!(page(window, cx)[2], (String::new(), "quote".to_owned()));

    // A divider, then Backspace at the start of the paragraph after it removes the divider.
    keys(&["'-- ", "'D", "left", "backspace"], window, cx);
    assert_eq!(
        page(window, cx),
        want(&[
            ("A", "•"),
            ("B", "◦"),
            ("D", ""),
            ("A", "•"),
            ("B", "◦"),
            ("C", "1."),
        ])
    );

    // After 1 s, the database has the same blocks.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    wait_for_saved(&service, id, &["A", "B", "D", "A", "B", "C"]);
}

/// The label of the element `id`, or `None` when it is not on the screen.
fn label_of(
    id: (&'static str, u32),
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, id)
    })
    .unwrap()
}
