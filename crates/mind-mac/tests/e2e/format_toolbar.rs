//! What: This file is responsible for testing the format toolbar. The test checks that it shows
//! over a selection, that its buttons have tooltips and give the text a style, and that it stays in
//! the window.
//! Why: the toolbar must not cover the selected text, must keep the keyboard focus in the text,
//! and must go when the selection goes.
//! How: it opens a long note as the user does, drags over a word, hovers each button and reads
//! its tooltip, and clicks Bold. Then it zooms to 150% in the smallest window, selects a line
//! at the top of the list, and selects all with ⌘A. It compares the bounds of the toolbar and of the rows, and reads the styles from
//! the accessibility data.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, ElementId, Keystroke, TestAppContext, component::kbd::Kbd, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_mac::theme::WINDOW_MIN_SIZE;

use crate::{
    styles::styles,
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

#[gpui_kit::test]
fn format_toolbar_shows_over_the_selection_and_styles_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let mut texts = vec!["one".to_owned()];
    texts.extend((1..30).map(|line| format!("Line {line}")));
    block_on(service.add("Toolbar", texts)).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // A drag over a word shows the toolbar above it.
    cx.update_window(window, |_, window, cx| {
        let row = window.find(("block", 0u32)).bounds();
        let start = point(row.left() + px(1.), row.center().y);
        window.drag(start, row.center(), cx);
        window.render_frame(cx);
        let toolbar = window.find("format-toolbar").bounds();
        assert!(
            toolbar.bottom() <= row.top(),
            "the toolbar is not above the word: {toolbar:?} {row:?}"
        );
    })
    .unwrap();

    // A hover on each button shows its tooltip: its name, and its shortcut when it has one.
    let tooltips = [
        (
            ElementId::from(("format-button", 0u32)),
            "Bold",
            Some("cmd-b"),
        ),
        (("format-button", 1u32).into(), "Italic", Some("cmd-i")),
        (("format-button", 2u32).into(), "Underline", Some("cmd-u")),
        (
            ("format-button", 3u32).into(),
            "Strikethrough",
            Some("cmd-shift-s"),
        ),
        (("format-button", 4u32).into(), "Code", Some("cmd-e")),
        ("format-link".into(), "Link", Some("cmd-k")),
        ("format-colours".into(), "Colour", None),
    ];
    for (button, name, shortcut) in tooltips {
        let expected = match shortcut {
            Some(keys) => format!("{name} {}", Kbd::format(&Keystroke::parse(keys).unwrap())),
            None => name.to_owned(),
        };
        cx.update_window(window, |_, window, cx| window.hover(button, cx))
            .unwrap();
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let tooltip = label(window, "format-tooltip");
            assert_eq!(tooltip.as_deref(), Some(expected.as_str()));
        })
        .unwrap();
    }

    // A click on Bold makes the word bold, the button shows as active, and the toolbar stays,
    // because the text keeps the focus.
    click(("format-button", 0u32), window, cx);
    assert_eq!(styles(0, window, cx).as_deref(), Some("one: bold"));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let bold = window.find(("format-button", 0u32));
        assert_eq!(bold.label(), Some("bold"));
        assert_eq!(bold.selected(), Some(true));
        assert_eq!(window.find(("format-button", 1u32)).selected(), Some(false));
    })
    .unwrap();

    // A click in the text hides it.
    click(("block", 1u32), window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("format-toolbar").is_none());
    })
    .unwrap();

    // At 150% in the smallest window, a selection in the top line of the list opens the
    // toolbar below it, and the toolbar stays in the window. ↑ from the end of the note
    // scrolls block 17 to the top.
    keys(&["cmd-="; 10], window, cx);
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);
    let mut moves = vec!["cmd-down"];
    moves.extend(["up"; 12]);
    moves.extend(["cmd-left", "shift-cmd-right"]);
    keys(&moves, window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find(("block", 17u32)).bounds();
        let content = window.find("page-content").bounds();
        assert!(
            row.top() - content.top() < px(60.),
            "block 17 is not at the top: {row:?} {content:?}"
        );
        let toolbar = window.find("format-toolbar").bounds();
        assert!(
            toolbar.top() >= row.bottom(),
            "the toolbar is not below the line: {toolbar:?} {row:?}"
        );
        let size = window.viewport_size();
        assert!(
            toolbar.left() >= px(0.)
                && toolbar.right() <= size.width
                && toolbar.bottom() <= size.height,
            "the toolbar is out of the window: {toolbar:?} {size:?}"
        );
    })
    .unwrap();

    // ⌘A selects from the first block, which is above the screen, to the last block. The
    // toolbar opens below the last line, in the window.
    keys(&["cmd-a"], window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find(("block", 29u32)).bounds();
        let toolbar = window.find("format-toolbar").bounds();
        let size = window.viewport_size();
        assert!(
            toolbar.top() >= row.bottom() && toolbar.bottom() <= size.height,
            "the toolbar is not below the last line: {toolbar:?} {row:?} {size:?}"
        );
    })
    .unwrap();
}
