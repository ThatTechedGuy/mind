//! What: This file is responsible for testing the clipboard: ⌘C, ⌘X, and ⌘V.
//! Why: the user moves text between notes and other apps as plain text. Each line of pasted
//! text must become one paragraph, also in the database.
//! How: it copies and cuts selections and reads the test clipboard, then puts text with three
//! lines on the clipboard, pastes it, and reads the page and the database.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, ClipboardItem, TestAppContext,
    test::{ClickOptions, TestWindowExt as _},
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, open_app, type_keys, wait_for_saved, wait_until};

#[gpui_kit::test]
fn copy_cut_and_paste_move_text_through_the_clipboard(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = vec!["Alpha".to_owned(), "Beta".to_owned()];
    let id = block_on(service.add("Plan", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });
    let clipboard = |cx: &mut TestAppContext| cx.read_from_clipboard().and_then(|item| item.text());

    // ⌘C copies all the text, with a line break between the paragraphs, and changes nothing.
    click(("block", 0u32), window, cx);
    let blocks = type_keys(&["cmd-a", "cmd-c"], "", window, cx);
    assert_eq!(blocks, ["Alpha", "Beta"]);
    assert_eq!(clipboard(cx).as_deref(), Some("Alpha\nBeta"));
    // ⌘X copies a paragraph and removes its text.
    cx.update_window(window, |_, window, cx| {
        let options = ClickOptions::new().with_count(3);
        window.click_with_options(("block", 1u32), options, cx);
    })
    .unwrap();
    let blocks = type_keys(&["cmd-x"], "", window, cx);
    assert_eq!(blocks, ["Alpha", ""]);
    assert_eq!(clipboard(cx).as_deref(), Some("Beta"));
    // ⌘V puts each line into its own paragraph, also a line from Windows, and the caret goes
    // after the pasted text.
    cx.write_to_clipboard(ClipboardItem::new_string("One\nTwo\r\nThree".to_owned()));
    let blocks = type_keys(&["cmd-v"], "!", window, cx);
    assert_eq!(blocks, ["Alpha", "One", "Two", "Three!"]);

    // The database has the pasted paragraphs.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_saved(&service, id, &["Alpha", "One", "Two", "Three!"]);
}
