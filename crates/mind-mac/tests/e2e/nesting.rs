//! What: This file is responsible for testing Tab, ⇧Tab, and Enter in nested list items, and the
//! numbers of a nested numbered list.
//! Why: as in Notion, the user nests a block with its children with the keyboard only. The
//! rules of the depth must hold, and the numbers must start again at each level.
//! How: it opens an empty note as the user does, and types a bulleted list. A bullet shows the
//! depth of its item: "•" at the left edge, then "◦" and "▪". It reads the marker of each block
//! after each key. Then it types a numbered list, and after 1 s it reads the depths from the
//! database. A last test deletes and pastes over a selection of many blocks, and checks that
//! the blocks after it keep the rules of the depth, also after Undo.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, TestAppContext, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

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

#[gpui_kit::test]
fn tab_nests_an_item_with_its_children(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Nest", vec![String::new()])).unwrap();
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

    // Tab nests C under B. A second Tab does nothing, because C is already one level deeper
    // than B.
    keys(
        &["'- A", "enter", "'B", "enter", "'C", "tab", "tab"],
        window,
        cx,
    );
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "•"), ("C", "◦")])
    );

    // Tab on B nests it under A, and its child C goes with it. ⇧Tab moves both back, and ⌘Z
    // gives the nest again.
    keys(&["up", "tab"], window, cx);
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "◦"), ("C", "▪")])
    );
    keys(&["shift-tab"], window, cx);
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "•"), ("C", "◦")])
    );
    keys(&["cmd-z"], window, cx);
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "◦"), ("C", "▪")])
    );
    keys(&["shift-cmd-z"], window, cx);

    // Tab on the first block does nothing.
    keys(&["up", "tab"], window, cx);
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "•"), ("C", "◦")])
    );

    // Enter in an empty nested item moves it one level back. At the left edge, Enter makes it
    // a paragraph.
    keys(&["cmd-down", "enter"], window, cx);
    assert_eq!(page(window, cx)[3], ("".to_owned(), "◦".to_owned()));
    keys(&["enter"], window, cx);
    assert_eq!(page(window, cx)[3], ("".to_owned(), "•".to_owned()));
    keys(&["enter"], window, cx);
    assert_eq!(page(window, cx)[3], ("".to_owned(), "".to_owned()));
    assert_eq!(page(window, cx).len(), 4);

    // The numbers start again at each level, and change when an item changes its level.
    keys(&["'1. X", "enter", "tab", "'Y", "enter", "'Z"], window, cx);
    assert_eq!(
        page(window, cx)[3..],
        want(&[("X", "1."), ("Y", "1."), ("Z", "2.")])
    );
    // ⇧Tab moves Y back, and its child Z goes with it.
    keys(&["up", "shift-tab"], window, cx);
    assert_eq!(
        page(window, cx)[3..],
        want(&[("X", "1."), ("Y", "2."), ("Z", "1.")])
    );

    // After 1 s, the database has the depths.
    cx.executor().advance_clock(Duration::from_secs(1));
    let want = [0, 0, 1, 0, 0, 1];
    for _ in 0..100 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        let saved: Vec<_> = document
            .blocks()
            .iter()
            .map(|block| block.depth())
            .collect();
        if saved == want {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the depths {want:?}");
}

#[gpui_kit::test]
fn backspace_and_enter_at_the_start_of_a_block_keep_the_rules(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Join", vec![String::new()])).unwrap();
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
    keys(
        &["'- A", "enter", "tab", "'B", "enter", "tab", "'C"],
        window,
        cx,
    );
    assert_eq!(
        page(window, cx),
        want(&[("A", "•"), ("B", "◦"), ("C", "▪")])
    );

    // At the start of B, Backspace makes B a paragraph, then moves it and its child C one
    // level back, then joins B to A. C stays one level below A, not two.
    keys(&["up", "cmd-left", "backspace"], window, cx);
    assert_eq!(page(window, cx), want(&[("A", "•"), ("B", ""), ("C", "▪")]));
    keys(&["backspace"], window, cx);
    assert_eq!(page(window, cx), want(&[("A", "•"), ("B", ""), ("C", "◦")]));
    keys(&["backspace"], window, cx);
    assert_eq!(page(window, cx), want(&[("AB", "•"), ("C", "◦")]));

    // Enter at the start of a quote puts an empty paragraph above it. The text stays a quote.
    keys(
        &[
            "cmd-down", "enter", "enter", "enter", "'> Q", "cmd-left", "enter",
        ],
        window,
        cx,
    );
    assert_eq!(page(window, cx)[2..], want(&[("", ""), ("Q", "quote")]));
}

#[gpui_kit::test]
fn a_delete_over_many_blocks_keeps_the_rules_of_the_depth(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Cut", vec![String::new()])).unwrap();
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
    // A at the left edge, B and C one and two levels deeper, and D three levels deeper.
    keys(
        &[
            "'- A", "enter", "tab", "'B", "enter", "tab", "'C", "enter", "tab", "'D",
        ],
        window,
        cx,
    );
    let before = page(window, cx);
    assert_eq!(before.len(), 4);
    assert_eq!(before[3].0, "D");

    // Backspace over the end of A to the end of C removes B and joins C to A. D would be three
    // levels below A, thus it moves up to one level below A.
    keys(&["up", "up", "up", "cmd-right"], window, cx);
    keys(&["shift-down", "shift-down", "backspace"], window, cx);
    let after = page(window, cx);
    assert_eq!(after.len(), 2);
    assert_eq!(after[1], ("D".to_owned(), before[1].1.clone()));

    // Undo gives back all four blocks with their depths. A paste over the same selection keeps
    // the rule also.
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), before);
    click(("block", 0u32), window, cx);
    keys(&["cmd-right", "shift-down", "shift-down"], window, cx);
    cx.write_to_clipboard(ClipboardItem::new_string("x".to_owned()));
    keys(&["cmd-v"], window, cx);
    let after = page(window, cx);
    assert_eq!(after.len(), 2);
    assert_eq!(after[1], ("D".to_owned(), before[1].1.clone()));
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), before);
}
