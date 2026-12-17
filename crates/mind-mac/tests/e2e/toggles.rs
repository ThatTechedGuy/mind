//! What: This file is responsible for testing toggles. The test checks that a closed toggle hides
//! its child, that the caret goes past the hidden child, and that undo, Enter, and a restart
//! keep the open state.
//! Why: the open state is in the kind of the block, thus the list, the caret, undo, and the
//! database must all obey it. A child that shows while its toggle is closed, or a caret in a
//! hidden block, is a bug that the user sees at once.
//! How: it makes a toggle with the slash menu, as the user does, and types a line and a child.
//! It clicks the chevron, reads the rows and the expanded state of the chevron, and presses the
//! keys. Then it closes the window, reads the database, and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::BlockKind;

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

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

/// True when the chevron of toggle `block` shows that the toggle is open.
fn open(block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<bool> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(("block-marker", block))?.expanded()
    })
    .unwrap()
}

/// `Some` text for each block in `texts`, and `None` for each `""`.
fn shown(texts: [&str; 4]) -> Vec<Option<String>> {
    texts
        .map(|text| (!text.is_empty()).then(|| text.to_owned()))
        .to_vec()
}

#[gpui_kit::test]
fn a_toggle_hides_its_child_and_keeps_its_state(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Toggles", vec![String::new(), "After".into()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });

    // The slash menu makes an open toggle. Enter at the end of its line makes its first child.
    click(("block", 0u32), window, cx);
    keys(
        &["'/toggle", "enter", "'Line", "enter", "'Child"],
        window,
        cx,
    );
    assert_eq!(rows(window, cx), shown(["Line", "Child", "After", ""]));
    assert_eq!(open(0, window, cx), Some(true));

    // A click on the chevron hides the child. ⌘Z opens the toggle again, and ⇧⌘Z closes it.
    click(("block-marker", 0u32), window, cx);
    assert_eq!(rows(window, cx), shown(["Line", "", "After", ""]));
    assert_eq!(open(0, window, cx), Some(false));
    keys(&["cmd-z"], window, cx);
    assert_eq!(rows(window, cx), shown(["Line", "Child", "After", ""]));
    assert_eq!(open(0, window, cx), Some(true));
    keys(&["shift-cmd-z"], window, cx);
    assert_eq!(rows(window, cx), shown(["Line", "", "After", ""]));

    // ↓ from the toggle line goes past the hidden child, into the block after it.
    click(("block", 0u32), window, cx);
    keys(&["down", "cmd-left", "'X"], window, cx);
    assert_eq!(rows(window, cx), shown(["Line", "", "XAfter", ""]));

    // Enter in the closed toggle makes the next toggle after the hidden child, which stays in
    // the first toggle.
    click(("block", 0u32), window, cx);
    keys(&["cmd-right", "left", "left", "enter"], window, cx);
    assert_eq!(rows(window, cx), shown(["Li", "", "ne", "XAfter"]));
    assert_eq!(open(2, window, cx), Some(false));

    // The database keeps the closed toggles and the hidden child.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let want = [
        ("Li", BlockKind::Toggle { open: false }, 0),
        ("Child", BlockKind::Paragraph, 1),
        ("ne", BlockKind::Toggle { open: false }, 0),
        ("XAfter", BlockKind::Paragraph, 0),
    ]
    .map(|(text, kind, depth)| (text.to_owned(), kind, depth))
    .to_vec();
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
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, want);

    // After a restart, the first toggle is still closed.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 3u32)).is_some()
    });
    assert_eq!(rows(window, cx), shown(["Li", "", "ne", "XAfter"]));
    assert_eq!(open(0, window, cx), Some(false));
}
