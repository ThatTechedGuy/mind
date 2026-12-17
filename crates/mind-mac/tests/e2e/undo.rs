//! What: This file is responsible for testing undo: ⌘Z and ⇧⌘Z.
//! Why: fast typing must go back as one group, as in TextEdit, and a pause must start a new
//! group. An undo of Enter must join the paragraphs again, also in the database.
//! How: it types one key at a time with the test clock, undoes and redoes, and reads the page
//! after each step. At the end, it reads the database.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, open_app, type_keys, wait_for_saved, wait_until};

#[gpui_kit::test]
fn undo_removes_fast_typing_as_one_group_and_redo_puts_it_back(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Plan", vec!["Start".to_owned()])).unwrap();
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
    type_keys(&["cmd-right"], "", window, cx);
    // Types one key each 100 ms, as a fast typist does.
    let type_fast = |text: &str, cx: &mut TestAppContext| {
        for key in text.chars() {
            type_keys(&[], &key.to_string(), window, cx);
            cx.executor().advance_clock(Duration::from_millis(100));
        }
    };

    // A pause of 2 s makes two groups.
    type_fast(" one", cx);
    cx.executor().advance_clock(Duration::from_secs(2));
    type_fast(" two", cx);
    assert_eq!(type_keys(&["cmd-z"], "", window, cx), ["Start one"]);
    assert_eq!(type_keys(&["cmd-z"], "", window, cx), ["Start"]);
    assert_eq!(type_keys(&["shift-cmd-z"], "", window, cx), ["Start one"]);
    assert_eq!(
        type_keys(&["shift-cmd-z"], "", window, cx),
        ["Start one two"]
    );
    // Enter and the typing after it are two groups. The undo of Enter joins the paragraphs,
    // and the caret goes to the join.
    type_keys(&["enter"], "", window, cx);
    let blocks = type_keys(&[], "x", window, cx);
    assert_eq!(blocks, ["Start one two", "x"]);
    assert_eq!(type_keys(&["cmd-z"], "", window, cx), ["Start one two", ""]);
    let blocks = type_keys(&["cmd-z"], "!", window, cx);
    assert_eq!(blocks, ["Start one two!"]);

    // The database has the text after the undo.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_saved(&service, id, &["Start one two!"]);
}
