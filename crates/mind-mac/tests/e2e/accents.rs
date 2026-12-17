//! What: This file is responsible for testing text from the input method of macOS. The test checks
//! an accent that the method composes, and an emoji.
//! Why: macOS composes "é" from ⌥E and E. First it sends "´" as marked text, then "é" in its
//! place. The ranges are in UTF-16, and an emoji is two UTF-16 units, thus a wrong conversion
//! puts text in the wrong place or splits a character.
//! How: it sends the same calls as macOS through the input handler of the editor, and reads
//! the page and the marked and the selected ranges after each step.

use gpui_kit::{
    AppContext as _, ElementInputHandler, TestAppContext,
    test::{TestInput, TestWindowExt as _},
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, text_key, wait_until};

#[gpui_kit::test]
fn marked_text_and_emoji_go_into_the_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    futures_executor::block_on(service.add("Menu", vec!["Caf".to_owned()])).unwrap();
    cx.executor().allow_parking();
    let (window, main) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);

    cx.update_window(window, |_, window, cx| {
        window.press(text_key("cmd-right"), cx);
        let tabs = main.read(cx).tabs().read(cx);
        let editor = tabs.active_editor().expect("the note is open").clone();
        let bounds = window.find("editor").bounds();
        let mut input = TestInput::new(ElementInputHandler::new(bounds, editor), window);
        // ⌥E: macOS shows "´" as marked text, with the caret after it.
        input.compose_text(None, "´", Some(1..1), cx);
        assert_eq!(input.marked_text_range(cx), Some(3..4));
        assert_eq!(input.selected_text_range(cx).unwrap().range, 4..4);
        // E: "é" replaces the marked text, and the text has no mark.
        input.commit_text("é", cx);
        assert_eq!(input.marked_text_range(cx), None);
        // An emoji is two UTF-16 units. The text after it goes after it.
        input.commit_text("👍", cx);
        assert_eq!(input.selected_text_range(cx).unwrap().range, 6..6);
        input.commit_text("!", cx);
        drop(input);
        assert_eq!(label(window, ("block", 0u32)).as_deref(), Some("Café👍!"));
    })
    .unwrap();
}
