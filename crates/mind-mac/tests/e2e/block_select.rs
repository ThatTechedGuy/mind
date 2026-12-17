//! What: This file is responsible for testing the selection of whole blocks and the actions on the
//! selected blocks.
//! Why: as in Notion, the user selects many blocks with Esc and ⇧↓, or with a drag in the page
//! margin, and then indents, changes, moves, and deletes all of them with one action, which one
//! ⌘Z takes back.
//! How: it opens an empty note as the user does, and types five paragraphs, A to E. It selects
//! B, C, and D with Esc and ⇧↓ two times, and reads the selected blocks from the accessibility
//! state of the rows. After each action, it reads the text, the marker, and the depth of each
//! block, presses ⌘Z, and selects the blocks again. ⌘Z keeps the blocks selected, and a key
//! in the title does not change them. The handle of a block is one indent, 24 px,
//! more to the right for each level, thus the test reads the depth from it. At the end, it
//! selects the blocks with a drag in the margin and moves them with a drag of a handle.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, InputEvent as _, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, Window, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The indent of one level at 100%.
const INDENT: Pixels = px(24.);

/// The place of "Turn into" in the menu of a block, and of "Numbered list" in its submenu.
const TURN_INTO: usize = 0;
const NUMBERED: usize = 6;

/// The text, the marker label, and the depth of each block on the page, from the top.
fn page(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(String, String, u8)> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|block| {
                let text = label(window, ("block", block))?;
                let marker = label(window, ("block-marker", block)).unwrap_or_default();
                let row = window.find(("block", block)).bounds().left();
                let handle = window.find(("block-handle", block)).bounds().right();
                Some((text, marker, ((handle - row) / INDENT).round() as u8))
            })
            .collect()
    })
    .unwrap()
}

/// The page that `page` returns, from string slices.
fn want(blocks: &[(&str, &str, u8)]) -> Vec<(String, String, u8)> {
    blocks
        .iter()
        .map(|(text, marker, depth)| (text.to_string(), marker.to_string(), *depth))
        .collect()
}

/// The texts of the selected blocks, from the top.
fn selected(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|block| window.try_find(("block", block)))
            .filter(|row| row.selected() == Some(true))
            .filter_map(|row| row.label().map(str::to_owned))
            .collect()
    })
    .unwrap()
}

/// The text of the title.
fn label_of_title(window: AnyWindowHandle, cx: &mut TestAppContext) -> String {
    cx.update_window(window, |_, window, _| label(window, "page-title"))
        .unwrap()
        .unwrap_or_default()
}

/// Sends a mouse down at `from`, moves in eight steps to `to`, and sends the mouse up.
fn mouse_drag(from: Point<Pixels>, to: Point<Pixels>, window: &mut Window, cx: &mut gpui_kit::App) {
    let modifiers = Modifiers::default();
    let mut send = |event, window: &mut Window| {
        window.dispatch_event(event, cx);
        window.render_frame(cx);
    };
    let down = MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers,
        click_count: 1,
        first_mouse: false,
    };
    send(down.to_platform_input(), window);
    for step in 1..=8 {
        let fraction = step as f32 / 8.;
        let moved = MouseMoveEvent {
            position: point(
                from.x + (to.x - from.x) * fraction,
                from.y + (to.y - from.y) * fraction,
            ),
            pressed_button: Some(MouseButton::Left),
            modifiers,
        };
        send(moved.to_platform_input(), window);
    }
    let up = MouseUpEvent {
        button: MouseButton::Left,
        position: to,
        modifiers,
        click_count: 1,
    };
    send(up.to_platform_input(), window);
}

#[gpui_kit::test]
fn selected_blocks_indent_change_move_and_delete_together(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Select", vec![String::new()])).unwrap();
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
    keys(
        &[
            "'A", "enter", "'B", "enter", "'C", "enter", "'D", "enter", "'E",
        ],
        window,
        cx,
    );
    let start = want(&[
        ("A", "", 0),
        ("B", "", 0),
        ("C", "", 0),
        ("D", "", 0),
        ("E", "", 0),
    ]);
    assert_eq!(page(window, cx), start);

    // Esc selects the block of the caret, and ⇧↓ two times selects two more blocks.
    let select = |window, cx: &mut TestAppContext| {
        click(("block", 1u32), window, cx);
        keys(&["escape", "shift-down", "shift-down"], window, cx);
        assert_eq!(selected(window, cx), ["B", "C", "D"]);
    };
    select(window, cx);

    // Tab indents the three blocks under A.
    keys(&["tab"], window, cx);
    assert_eq!(
        page(window, cx),
        want(&[
            ("A", "", 0),
            ("B", "", 1),
            ("C", "", 1),
            ("D", "", 1),
            ("E", "", 0),
        ])
    );
    assert_eq!(selected(window, cx), ["B", "C", "D"]);
    // ⌘Z keeps the blocks selected, as in Notion.
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), start);
    assert_eq!(selected(window, cx), ["B", "C", "D"]);

    // Backspace in the title changes the title, not the selected blocks.
    click("page-title", window, cx);
    keys(&["backspace"], window, cx);
    assert_eq!(page(window, cx), start);
    assert_eq!(label_of_title(window, cx), "Selec");
    // Enter in the title does not replace the selected text.
    click(("block", 1u32), window, cx);
    keys(&["home", "shift-end"], window, cx);
    click("page-title", window, cx);
    keys(&["enter"], window, cx);
    assert_eq!(page(window, cx), start);

    // Turn into, then Numbered list, on a selected block changes the three blocks.
    select(window, cx);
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
        want(&[
            ("A", "", 0),
            ("B", "1.", 0),
            ("C", "2.", 0),
            ("D", "3.", 0),
            ("E", "", 0),
        ])
    );
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), start);

    // ⇧⌘↓ moves the three blocks below E, and they stay selected. At the end of the page, it
    // does nothing.
    select(window, cx);
    keys(&["cmd-shift-down"], window, cx);
    let moved = want(&[
        ("A", "", 0),
        ("E", "", 0),
        ("B", "", 0),
        ("C", "", 0),
        ("D", "", 0),
    ]);
    assert_eq!(page(window, cx), moved);
    assert_eq!(selected(window, cx), ["B", "C", "D"]);
    keys(&["cmd-shift-down"], window, cx);
    assert_eq!(page(window, cx), moved);
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), start);
    assert_eq!(selected(window, cx), ["B", "C", "D"]);

    // Backspace deletes the three blocks, and ⌘Z brings them back.
    select(window, cx);
    keys(&["backspace"], window, cx);
    assert_eq!(page(window, cx), want(&[("A", "", 0), ("E", "", 0)]));
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), start);

    // A drag in the margin from B to D selects the three blocks. A drag of the handle of C to
    // the top of the page moves all of them.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let margin = window.find(("page-item", 2u64)).bounds().left() + px(2.);
        let y = |block: u32| window.find(("block", block)).bounds().center().y;
        mouse_drag(point(margin, y(1)), point(margin, y(3)), window, cx);
    })
    .unwrap();
    assert_eq!(selected(window, cx), ["B", "C", "D"]);
    cx.update_window(window, |_, window, cx| {
        let from = window.find(("block-handle", 2u32)).bounds().center();
        let top = window.find(("block", 0u32)).bounds().top() + px(2.);
        mouse_drag(from, point(from.x, top), window, cx);
    })
    .unwrap();
    assert_eq!(
        page(window, cx),
        want(&[
            ("B", "", 0),
            ("C", "", 0),
            ("D", "", 0),
            ("A", "", 0),
            ("E", "", 0),
        ])
    );
    assert_eq!(selected(window, cx), ["B", "C", "D"]);
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), start);
}

#[gpui_kit::test]
fn a_margin_drag_scrolls_the_page_at_its_edge(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let lines = (1..=60).map(|line| format!("Line {line}")).collect();
    block_on(service.add("Long", lines)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // The pointer goes down in the margin of the first block, then stays at the bottom edge
    // of the page while frames go by. The page scrolls, and the selection grows past the
    // blocks of the first screen.
    let shown = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (0u32..)
                .take_while(|block| window.try_find(("block", *block)).is_some())
                .count()
        })
        .unwrap();
    cx.update_window(window, |_, window, cx| {
        let margin = window.find(("page-item", 1u64)).bounds().left() + px(2.);
        let top = window.find(("block", 0u32)).bounds().center().y;
        let bottom = window.find("editor").bounds().bottom() - px(4.);
        let modifiers = Modifiers::default();
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position: point(margin, top),
            modifiers,
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(down.to_platform_input(), cx);
        window.render_frame(cx);
        let moved = MouseMoveEvent {
            position: point(margin, bottom),
            pressed_button: Some(MouseButton::Left),
            modifiers,
        };
        window.dispatch_event(moved.to_platform_input(), cx);
        window.render_frame(cx);
        for _ in 0..60 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    // The list draws only the blocks on the screen, thus the test reads the last selected
    // row that it draws.
    let last = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (0u32..60)
                .filter(|block| {
                    window
                        .try_find(("block", *block))
                        .is_some_and(|row| row.selected() == Some(true))
                })
                .last()
        })
        .unwrap();
    assert!(
        last.is_some_and(|last| last as usize >= shown),
        "the selection ends at block {last:?}, and {shown} blocks were on the screen"
    );
}
