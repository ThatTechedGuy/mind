//! What: This file is responsible for testing the caret moves: a click, the arrows, and ⌥ and ⌘
//! with the arrows.
//! Why: the user moves the caret with these keys before each edit. A wrong move puts the text
//! in the wrong place, or in the middle of an emoji.
//! How: it clicks in a note, then presses each key. After each key, it types a mark, reads
//! where the mark is on the page, and removes it again.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, text_key, wait_until};

/// Presses `keys`, types a mark, and returns the text of the two blocks with the mark in
/// it. Then it removes the mark.
fn mark_after(keys: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) -> [String; 2] {
    cx.update_window(window, |_, window, cx| {
        for key in keys {
            window.press(text_key(key), cx);
        }
        window.input("|", cx);
        let texts = [0u32, 1].map(|block| label(window, ("block", block)).unwrap_or_default());
        window.press("backspace", cx);
        texts
    })
    .unwrap()
}

#[gpui_kit::test]
fn clicks_and_arrow_keys_move_the_caret(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    // The third paragraph is long, thus it wraps to many lines on the screen.
    let long = vec!["word"; 80].join(" ");
    let paragraphs = vec![
        "Café 👍🏽 ok".to_owned(),
        "Second line".to_owned(),
        long.clone(),
    ];
    block_on(service.add("Moves", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });

    // A click on the left edge of the text puts the caret at the start.
    cx.update_window(window, |_, window, cx| {
        window.click_at(("block", 1u32), point(px(1.), px(1.)), cx);
    })
    .unwrap();
    let cases: &[(&[&str], [&str; 2])] = &[
        (&[], ["Café 👍🏽 ok", "|Second line"]),
        (&["cmd-right"], ["Café 👍🏽 ok", "Second line|"]),
        (&["left", "left"], ["Café 👍🏽 ok", "Second li|ne"]),
        (&["alt-left"], ["Café 👍🏽 ok", "Second |line"]),
        (&["alt-left"], ["Café 👍🏽 ok", "|Second line"]),
        (&["alt-right"], ["Café 👍🏽 ok", "Second| line"]),
        (&["cmd-left"], ["Café 👍🏽 ok", "|Second line"]),
        // Up from the start of a line goes to the start of the line above.
        (&["up"], ["|Café 👍🏽 ok", "Second line"]),
        (
            &["alt-right", "right", "right"],
            ["Café 👍🏽| ok", "Second line"],
        ),
        (&["left"], ["Café |👍🏽 ok", "Second line"]),
        (
            &["right", "right", "right", "right"],
            ["Café 👍🏽 ok|", "Second line"],
        ),
        // Right at the end of a block goes to the start of the next block.
        (&["right"], ["Café 👍🏽 ok", "|Second line"]),
        (&["left"], ["Café 👍🏽 ok|", "Second line"]),
        (&["cmd-up"], ["|Café 👍🏽 ok", "Second line"]),
    ];
    for (keys, expected) in cases {
        assert_eq!(mark_after(keys, window, cx), *expected, "after {keys:?}");
    }

    // Down from the start keeps the x of the caret: the start of the next line.
    let moved = mark_after(&["cmd-up", "down"], window, cx);
    assert_eq!(moved, ["Café 👍🏽 ok", "|Second line"]);

    // In the long paragraph, ↓ goes to the start of its second line on the screen, after the
    // space where it wraps. ⌘→ goes to the end of that line, which is the same offset as the
    // start of the next line. Thus ⌘← then goes to the start of the second line, not of the
    // third. ↑ goes to the line above.
    cx.update_window(window, |_, window, cx| {
        window.click_at(("block", 2u32), point(px(1.), px(1.)), cx);
    })
    .unwrap();
    let mark = |keys: &[&str], cx: &mut TestAppContext| {
        mark_after(keys, window, cx);
        let text = cx
            .update_window(window, |_, window, cx| {
                window.input("|", cx);
                let text = label(window, ("block", 2u32)).unwrap_or_default();
                window.press("backspace", cx);
                text
            })
            .unwrap();
        text.find('|').expect("the mark is in the long paragraph")
    };
    let second_line = mark(&["down"], cx);
    assert!(second_line > 0 && long[..second_line].ends_with(' '));
    assert_eq!(mark(&["cmd-right", "cmd-left"], cx), second_line);
    let line_end = mark(&["cmd-right"], cx);
    assert!(line_end > second_line && long[..line_end].ends_with(' '));
    // After the mark, the caret is at the start of the third line.
    assert!(mark(&["up", "up"], cx) < second_line);
    // ⌘↓ goes to the end of the document, and ↓ on its last line also.
    assert_eq!(mark(&["cmd-down"], cx), long.len());
    assert_eq!(mark(&["cmd-left", "down"], cx), long.len());
}
