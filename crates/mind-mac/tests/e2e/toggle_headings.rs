//! What: This file is responsible for testing toggle headings and the commands on whole blocks
//! with hidden blocks. The test checks that a drag moves a closed toggle heading with its hidden
//! children, and that a drop below it lands after them. It also checks that Delete removes them
//! all, and that undo gives them back.
//! Why: a closed toggle hides its children, but they stay in the page. A command that leaves
//! them behind, or a drop that puts a block among them, loses text that the user cannot see.
//! How: it makes a toggle heading 2 with the slash menu, as the user does, types two children,
//! and closes it. It drags the handles with the mouse, and reads the rows, the drop line, and
//! the chevron. Then it selects the heading, presses Backspace and ⌘Z, and reads the database
//! after each.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, InputEvent as _, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PageId, PagesService};
use mind_editor::BlockKind;

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The indent of one level at 100%.
const INDENT: Pixels = px(24.);

/// The text of the rows of blocks 0 to 3, `None` for a block that does not show.
fn rows(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Option<String>> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..4)
            .map(|block| label(window, ("block", block)))
            .collect()
    })
    .unwrap()
}

/// `Some` text for each block in `texts`, and `None` for each `""`.
fn shown(texts: [&str; 4]) -> Vec<Option<String>> {
    texts
        .map(|text| (!text.is_empty()).then(|| text.to_owned()))
        .to_vec()
}

/// True when the chevron of block `block` shows that it is open.
fn open(block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<bool> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(("block-marker", block))?.expanded()
    })
    .unwrap()
}

/// Drags the handle of block `block` to just above the bottom of block `to`, which is the gap
/// after its row, and `levels` indents to the right. Returns the label of the drop line just
/// before the mouse up: the depth of the drop.
fn drag_below(
    block: u32,
    to: u32,
    levels: f32,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find(("block-handle", block)).bounds().center();
        let target = point(
            from.x + INDENT * levels,
            window.find(("block", to)).bounds().bottom() - px(2.),
        );
        let modifiers = Modifiers::default();
        let send = |event, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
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
        send(down.to_platform_input(), window, cx);
        for step in 1..=8 {
            let fraction = step as f32 / 8.;
            let moved = MouseMoveEvent {
                position: point(
                    from.x + (target.x - from.x) * fraction,
                    from.y + (target.y - from.y) * fraction,
                ),
                pressed_button: Some(MouseButton::Left),
                modifiers,
            };
            send(moved.to_platform_input(), window, cx);
        }
        let line = label(window, "drop-line");
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position: target,
            modifiers,
            click_count: 1,
        };
        send(up.to_platform_input(), window, cx);
        line
    })
    .unwrap()
}

/// Waits until the database has `want`, the text, the kind, and the depth of each block of
/// note `id`, after the save delay.
fn wait_for_blocks(
    service: &PagesService,
    id: PageId,
    want: &[(&str, BlockKind, u8)],
    cx: &mut TestAppContext,
) {
    cx.executor().advance_clock(Duration::from_secs(1));
    let want: Vec<_> = want
        .iter()
        .map(|(text, kind, depth)| ((*text).to_owned(), *kind, *depth))
        .collect();
    let mut saved = Vec::new();
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        saved = document
            .blocks()
            .iter()
            .map(|block| (block.text().to_owned(), block.kind(), block.depth()))
            .collect();
        if saved == want {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, want);
}

#[gpui_kit::test]
fn a_closed_toggle_heading_moves_and_goes_with_its_hidden_children(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Headings", vec![String::new(), "After".into()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });

    // The slash menu makes an open toggle heading 2. Enter at the end of its line makes its
    // first child, and the second child follows it. A click on the chevron hides them.
    click(("block", 0u32), window, cx);
    keys(
        &[
            "'/toggle heading 2",
            "enter",
            "'Head",
            "enter",
            "'One",
            "enter",
            "'Two",
        ],
        window,
        cx,
    );
    assert_eq!(rows(window, cx), shown(["Head", "One", "Two", "After"]));
    click(("block-marker", 0u32), window, cx);
    assert_eq!(rows(window, cx), shown(["Head", "", "", "After"]));
    assert_eq!(open(0, window, cx), Some(false));
    let heading = BlockKind::ToggleHeading2 { open: false };
    let text = BlockKind::Paragraph;

    // A drag of the handle of the heading to below "After" moves the three blocks.
    assert_eq!(drag_below(0, 3, 0., window, cx).as_deref(), Some("0"));
    assert_eq!(rows(window, cx), shown(["After", "Head", "", ""]));
    assert_eq!(open(1, window, cx), Some(false));
    let moved = [
        ("After", text, 0),
        ("Head", heading, 0),
        ("One", text, 1),
        ("Two", text, 1),
    ];
    wait_for_blocks(&service, id, &moved, cx);

    // "After" drops below the closed heading, one indent to the right. It lands after the
    // hidden children, at the depth of the heading, and not in the heading.
    assert_eq!(drag_below(0, 1, 1., window, cx).as_deref(), Some("0"));
    assert_eq!(rows(window, cx), shown(["Head", "", "", "After"]));
    let back = [
        ("Head", heading, 0),
        ("One", text, 1),
        ("Two", text, 1),
        ("After", text, 0),
    ];
    wait_for_blocks(&service, id, &back, cx);

    // Backspace on the selected heading removes it with its hidden children, and the caret
    // goes into "After". ⌘Z gives the three blocks back, closed.
    click(("block", 0u32), window, cx);
    keys(&["escape", "backspace"], window, cx);
    assert_eq!(rows(window, cx), shown(["After", "", "", ""]));
    wait_for_blocks(&service, id, &[("After", text, 0)], cx);
    keys(&["cmd-z"], window, cx);
    assert_eq!(rows(window, cx), shown(["Head", "", "", "After"]));
    assert_eq!(open(0, window, cx), Some(false));
    wait_for_blocks(&service, id, &back, cx);
}
