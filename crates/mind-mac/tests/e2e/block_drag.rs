//! What: This file is responsible for testing the drag of a block by its drag handle.
//! Why: as in Notion, the user moves a block with its children with the mouse. Up and down
//! choose the place, and left and right choose the depth, within the rules of the depth.
//! How: it opens a note with bullets, a paragraph, and a to-do with a child, and drags the
//! handles with the mouse, step by step. The handle of a block is one indent, 24 px, more to
//! the right for each level, thus the test reads the depth of each block from it. It reads the
//! drop line while the button is down, and the page after each drop, ⌘Z, and ⇧⌘Z. At the end,
//! it opens the database again and reads the blocks and their order keys.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, InputEvent as _, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_editor::{BlockKind, Document};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The page at the start: the text, the kind, and the depth of each block.
const BLOCKS: [(&str, BlockKind, u8); 6] = [
    ("A", BlockKind::BulletItem, 0),
    ("B", BlockKind::BulletItem, 1),
    ("C", BlockKind::BulletItem, 0),
    ("P", BlockKind::Paragraph, 0),
    ("T", BlockKind::Todo { checked: false }, 1),
    ("U", BlockKind::BulletItem, 2),
];

/// The indent of one level at 100%.
const INDENT: Pixels = px(24.);

/// The text and the depth of each block on the page, from the top.
fn page(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(String, u8)> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|block| {
                let text = label(window, ("block", block))?;
                // The handle ends at the start of the indent of its block.
                let row = window.find(("block", block)).bounds().left();
                let handle = window.find(("block-handle", block)).bounds().right();
                Some((text, ((handle - row) / INDENT).round() as u8))
            })
            .collect()
    })
    .unwrap()
}

/// The page that `page` returns, from string slices.
fn want(blocks: &[(&str, u8)]) -> Vec<(String, u8)> {
    blocks
        .iter()
        .map(|(text, depth)| (text.to_string(), *depth))
        .collect()
}

/// Drags the handle of block `block` to just below the top of block `to`, and `levels`
/// indents to the right, or to the left for a negative number. Returns the label of the drop
/// line just before the mouse up: the depth of the drop.
fn drag(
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
            window.find(("block", to)).bounds().top() + px(2.),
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

#[gpui_kit::test]
fn a_drag_moves_a_block_with_its_children_to_a_place_and_a_depth(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let texts = BLOCKS.map(|(text, _, _)| text.to_owned()).to_vec();
    let id = block_on(service.add("Drag", texts)).unwrap();
    let (_, document) = block_on(service.open(id)).unwrap();
    let blocks: Vec<_> = document
        .blocks()
        .iter()
        .zip(BLOCKS)
        .map(|(block, (_, kind, depth))| block.clone().with_kind(kind, depth))
        .collect();
    let ids = blocks.iter().map(|block| block.id()).collect();
    block_on(service.save_changes(id, &Document::new(blocks), ids)).unwrap();
    let keys_of = || -> Vec<(String, String)> {
        rusqlite::Connection::open(&paths.database)
            .unwrap()
            .prepare("SELECT text, order_key FROM block ORDER BY text")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let first_keys = keys_of();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 5u32)).is_some()
    });
    click(("block", 2u32), window, cx);
    let start = want(&[("A", 0), ("B", 1), ("C", 0), ("P", 0), ("T", 1), ("U", 2)]);
    assert_eq!(page(window, cx), start);

    // A drag down moves A with its child B below C. ⌘Z gives the page before it.
    assert_eq!(drag(0, 3, 0., window, cx).as_deref(), Some("0"));
    let down = want(&[("C", 0), ("A", 0), ("B", 1), ("P", 0), ("T", 1), ("U", 2)]);
    assert_eq!(page(window, cx), down);
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), start);
    keys(&["shift-cmd-z"], window, cx);
    assert_eq!(page(window, cx), down);

    // A drag of the paragraph P three levels to the right, at its place, makes it a child of
    // the item B, and its children T and U go with it. The drop line stops at the deepest
    // legal depth: one level below B.
    assert_eq!(drag(3, 3, 3., window, cx).as_deref(), Some("2"));
    let right = want(&[("C", 0), ("A", 0), ("B", 1), ("P", 2), ("T", 3), ("U", 4)]);
    assert_eq!(page(window, cx), right);
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), down);
    keys(&["shift-cmd-z"], window, cx);

    // A drag of the to-do T one level to the left moves it back, and its child U stays one
    // level below it.
    assert_eq!(drag(4, 4, -1., window, cx).as_deref(), Some("2"));
    let left = want(&[("C", 0), ("A", 0), ("B", 1), ("P", 2), ("T", 2), ("U", 3)]);
    assert_eq!(page(window, cx), left);
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), right);
    keys(&["shift-cmd-z"], window, cx);

    // A drag up moves T with its child U between C and A. Below C, T is at most one level
    // deeper than C, thus the drop line stops there.
    assert_eq!(drag(4, 1, 0., window, cx).as_deref(), Some("1"));
    let up = want(&[("C", 0), ("T", 1), ("U", 2), ("A", 0), ("B", 1), ("P", 2)]);
    assert_eq!(page(window, cx), up);
    keys(&["cmd-z"], window, cx);
    assert_eq!(page(window, cx), left);
    keys(&["shift-cmd-z"], window, cx);
    assert_eq!(page(window, cx), up);

    // After 1 s, the database has the order and the depths, also when the app opens it
    // again. The blocks that did not move, C and P, kept their order keys.
    cx.executor().advance_clock(Duration::from_secs(1));
    let saved = || {
        let service = PagesService::new(&Database::open(&paths.database).unwrap());
        let (_, document) = block_on(service.open(id)).unwrap();
        document
            .blocks()
            .iter()
            .map(|block| (block.text().to_owned(), block.depth()))
            .collect::<Vec<_>>()
    };
    for _ in 0..100 {
        cx.run_until_parked();
        if saved() == up {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved(), up);
    let (_, document) = block_on(service.open(id)).unwrap();
    assert_eq!(
        document.blocks()[1].kind(),
        BlockKind::Todo { checked: false }
    );
    let kept = |keys: Vec<(String, String)>| -> Vec<(String, String)> {
        keys.into_iter()
            .filter(|(text, _)| text == "C" || text == "P")
            .collect()
    };
    assert_eq!(kept(keys_of()), kept(first_keys.clone()));
    assert_ne!(keys_of(), first_keys);
}
