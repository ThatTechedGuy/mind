//! What: This file is responsible for testing the selection: a drag, a double-click, a
//! triple-click, Shift with the arrows, and ⌘A.
//! Why: the user selects text to replace it, and later to copy, cut, and delete it. A
//! selection over many paragraphs must remove them all, also in the database.
//! How: it selects text in each way and types over it, then reads the page. The typed text
//! replaces only the selected text, thus the page shows what was selected. At the end, it
//! reads the database.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, TestAppContext,
    test::{ClickOptions, TestWindowExt as _},
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, open_app, type_keys, wait_until};

#[gpui_kit::test]
fn each_way_to_select_selects_the_correct_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = ["One two three", "Four five", "Six", "Seven"];
    let paragraphs = paragraphs.map(str::to_owned).to_vec();
    let id = block_on(service.add("Plan", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 3u32)).is_some()
    });
    let click_count = |block: u32, count, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let options = ClickOptions::new().with_count(count);
            window.click_with_options(("block", block), options, cx);
        })
        .unwrap();
    };

    // A double-click after the end of a paragraph selects its last word.
    click_count(1, 1, cx);
    click_count(1, 2, cx);
    let blocks = type_keys(&[], "5", window, cx);
    assert_eq!(blocks, ["One two three", "Four 5", "Six", "Seven"]);
    // A triple-click selects the paragraph.
    click_count(0, 1, cx);
    click_count(0, 2, cx);
    click_count(0, 3, cx);
    let blocks = type_keys(&[], "1", window, cx);
    assert_eq!(blocks, ["1", "Four 5", "Six", "Seven"]);
    // Shift with → selects characters, and Shift with ↓ and ⌘→ goes into the next paragraph.
    click(("block", 2u32), window, cx);
    let blocks = type_keys(
        &["cmd-left", "shift-right", "shift-right"],
        "Ma",
        window,
        cx,
    );
    assert_eq!(blocks, ["1", "Four 5", "Max", "Seven"]);
    let keys = ["shift-down", "shift-cmd-right"];
    let blocks = type_keys(&keys, "!", window, cx);
    assert_eq!(blocks, ["1", "Four 5", "Ma!"]);
    // A drag from the start of a paragraph to the end of the next selects both.
    cx.update_window(window, |_, window, cx| {
        let from = window.find(("block", 0u32)).bounds();
        let to = window.find(("block", 1u32)).bounds();
        let start = gpui_kit::point(from.left() + gpui_kit::px(1.), from.center().y);
        window.drag(start, to.center(), cx);
    })
    .unwrap();
    let blocks = type_keys(&[], "D", window, cx);
    assert_eq!(blocks, ["D", "Ma!"]);
    // ⌘A selects all the text.
    let blocks = type_keys(&["cmd-a"], "All", window, cx);
    assert_eq!(blocks, ["All"]);

    // The database has the same text: the removed paragraphs are not in it.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    for _ in 0..100 {
        let (_, document) = block_on(service.open(id)).unwrap();
        let texts: Vec<_> = document.blocks().iter().map(|block| block.text()).collect();
        if texts == ["All"] {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the text after the selections");
}
