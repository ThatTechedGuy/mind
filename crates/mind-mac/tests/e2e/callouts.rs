//! What: This file is responsible for testing callouts. The test checks the gray fill and the icon
//! of a new callout, a new fill from the menu of the block handle, the dark value of the fill,
//! undo, the box in the smallest window at 150% zoom, and the colour in the database.
//! Why: the colour of a callout is in its kind. A pick must be one undo step, and the database
//! must keep it. The box must not go out of the text column.
//! How: it makes a callout with the slash menu, as the user does, and clicks Colour in the menu
//! of the handle and a fill in the colour menu. It reads the fill from the accessibility value of
//! the box: the name of the colour and the hex of the fill. The hex values are written here
//! again, not read from the app, thus a wrong value in the app fails the test.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, WindowAppearance, test::TestWindowExt as _,
};
use mind_core::{Database, PageId, PagesService};
use mind_editor::{BlockKind, Colour};
use mind_mac::theme::{Theme, ThemeMode, ThemeSettings, WINDOW_MIN_SIZE};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The place of Colour in the menu of the block handle of a callout: after Turn into.
const COLOUR: usize = 1;

/// The index of blue in `Colour::ALL`.
const BLUE: u32 = 6;

/// The value of the box of callout 0: the name of its colour and the hex of its fill.
fn fill(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        Some(window.try_find(("callout", 0u32))?.value()?.to_owned())
    })
    .unwrap()
}

/// Waits until the database has `want`, the kind of block 0 of note `id`, after the save delay.
fn wait_for_kind(service: &PagesService, id: PageId, want: BlockKind, cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(1));
    let mut saved = None;
    for _ in 0..1000 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        saved = document.blocks().first().map(|block| block.kind());
        if saved == Some(want) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, Some(want));
}

#[gpui_kit::test]
fn a_callout_gets_a_fill_from_the_handle_menu_and_keeps_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Callouts", vec![String::new()])).unwrap();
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

    // The slash menu makes a callout. It has the gray fill and the 💡.
    click(("block", 0u32), window, cx);
    keys(&["'/callout", "enter", "'Remember the milk"], window, cx);
    assert_eq!(fill(window, cx).as_deref(), Some("gray 2a1c00"));
    let icon = cx
        .update_window(window, |_, window, _| label(window, ("block-marker", 0u32)))
        .unwrap();
    assert_eq!(icon.as_deref(), Some("💡"));
    let gray = BlockKind::Callout {
        colour: Colour::Gray,
    };
    wait_for_kind(&service, id, gray, cx);

    // Colour in the menu of the handle shows only the fills. Blue gives the box the blue fill,
    // and the database keeps it.
    cx.update_window(window, |_, window, cx| {
        window.click(("block-handle", 0u32), cx);
        window.render_frame(cx);
        window.within("popup-menu").click(COLOUR, cx);
        window.render_frame(cx);
        assert!(window.try_find(("colour-text", 0u32)).is_none());
        assert!(window.try_find(("colour-highlight", 0u32)).is_none());
        window.click(("colour-highlight", BLUE), cx);
        window.render_frame(cx);
        assert!(window.try_find("colour-menu").is_none());
    })
    .unwrap();
    assert_eq!(fill(window, cx).as_deref(), Some("blue 007cd7"));
    let blue = BlockKind::Callout {
        colour: Colour::Blue,
    };
    wait_for_kind(&service, id, blue, cx);

    // The dark theme shows the dark value of the fill.
    cx.update(|cx| {
        let settings = ThemeSettings {
            mode: ThemeMode::Dark,
            ..Theme::global(cx).settings()
        };
        Theme::apply(settings, WindowAppearance::Light, cx);
    });
    assert_eq!(fill(window, cx).as_deref(), Some("blue 439bff"));

    // ⌘Z gives the gray fill back, in its dark value, and the database keeps it.
    keys(&["cmd-z"], window, cx);
    assert_eq!(fill(window, cx).as_deref(), Some("gray ffffeb"));
    wait_for_kind(&service, id, gray, cx);

    // In the smallest window at 150% zoom, the box stays in the row of its block, in the
    // window.
    keys(&["cmd-="; 10], window, cx);
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find(("block", 0u32)).bounds();
        let callout = window.find(("callout", 0u32)).bounds();
        let right = window.viewport_size().width;
        assert!(
            callout.left() >= row.left() && callout.right() <= row.right(),
            "the box is out of its row: {callout:?} {row:?}"
        );
        assert!(callout.right() <= right, "the box is out of the window");
    })
    .unwrap();
}
