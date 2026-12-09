//! What: the test of Enter, which cuts a paragraph in two, and of Backspace at the start of a
//! paragraph, which joins it to the paragraph before.
//! Why: the user makes and joins paragraphs all the time. The paragraphs must stay in their
//! order in the database, and a new paragraph must not write all the rows after it.
//! How: it cuts and joins paragraphs with the keys, and reads the page after each step. It
//! moves between the paragraphs with ↑ and ↓. Then it reads the database: the paragraphs, their
//! order, and the order key of a paragraph after the changes, which must not change.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, text_key, wait_until};

/// Presses `keys` and types `text`, then returns the text of each block on the page.
fn type_keys(
    keys: &[&str],
    text: &str,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        for key in keys {
            window.press(text_key(key), cx);
        }
        window.input(text, cx);
        window.render_frame(cx);
        (0u32..10)
            .map_while(|block| label(window, ("block", block)))
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn enter_splits_and_backspace_joins_paragraphs(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = vec!["First second".to_owned(), "Third".to_owned()];
    let id = block_on(service.add("Plan", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });
    click(("block", 0u32), window, cx);

    // Enter before "second" cuts the paragraph. The caret is at the start of the new one.
    let blocks = type_keys(&["alt-left", "enter"], "2nd ", window, cx);
    assert_eq!(blocks, ["First ", "2nd second", "Third"]);
    // Enter at the end makes an empty paragraph.
    let blocks = type_keys(&["cmd-right", "enter"], "new", window, cx);
    assert_eq!(blocks, ["First ", "2nd second", "new", "Third"]);
    // Backspace at the start joins the paragraph to the one before. The caret is at the join.
    let blocks = type_keys(&["cmd-left", "backspace"], "|", window, cx);
    assert_eq!(blocks, ["First ", "2nd second|new", "Third"]);
    // ↓ and ↑ move between the paragraphs.
    let blocks = type_keys(&["backspace", "down", "cmd-left"], "3: ", window, cx);
    assert_eq!(blocks, ["First ", "2nd secondnew", "3: Third"]);
    let blocks = type_keys(&["up", "up", "cmd-left"], "1: ", window, cx);
    assert_eq!(blocks, ["1: First ", "2nd secondnew", "3: Third"]);
    // Backspace at the start of the first paragraph does nothing.
    let blocks = type_keys(&["cmd-left", "backspace"], "", window, cx);
    assert_eq!(blocks, ["1: First ", "2nd secondnew", "3: Third"]);

    // The database has the paragraphs in their order. "Third" kept its row and its key: the
    // new paragraphs got keys between the keys around them.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let expected = ["1: First ", "2nd secondnew", "3: Third"];
    for _ in 0..100 {
        let (_, document) = block_on(service.open(id)).unwrap();
        let texts: Vec<_> = document.blocks().iter().map(|block| block.text()).collect();
        if texts == expected {
            let key: String = rusqlite::Connection::open(&paths.database)
                .unwrap()
                .query_row(
                    "SELECT order_key FROM block WHERE text = '3: Third'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(key, "00000002");
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the paragraphs in their order");
}
