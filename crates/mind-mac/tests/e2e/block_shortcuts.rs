//! What: the test of the typed shortcuts at the start of a block, of Enter and Backspace in a
//! list, and of a click on the checkbox of a to-do.
//! Why: as in Notion, the user makes each kind of block with the keyboard only. ⌘Z must give
//! the typed prefix back, and the database must keep the kinds.
//! How: it opens an empty note as the user does, and types each prefix and a space, one key at
//! a time. It reads the text and the markers of the blocks after each step, undoes and redoes
//! two shortcuts, and clicks a checkbox. After 1 s, it reads the kinds from the database.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::BlockKind;

use crate::support::{TempFolder, click, label, open_app, text_key, wait_until};

/// The text and the kind of each block at the end of the test.
const SAVED: [(&str, BlockKind); 11] = [
    ("One", BlockKind::Heading1),
    ("Two", BlockKind::Heading2),
    ("Three", BlockKind::Heading3),
    ("Four", BlockKind::Heading4),
    ("Bullet", BlockKind::BulletItem),
    ("Step", BlockKind::NumberedItem),
    ("Task", BlockKind::Todo { checked: true }),
    ("Quote", BlockKind::Quote),
    ("", BlockKind::Divider),
    ("", BlockKind::Divider),
    ("End", BlockKind::Paragraph),
];

/// Presses each key of `keys`, a list of key names, such as "enter", or of text that is typed
/// one character at a time. Text starts with a quote mark: `'# One`. Each key is its own
/// event, as on a real keyboard, thus each one is its own user action.
fn keys(keys: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    for key in keys {
        let presses: Vec<_> = match key.strip_prefix('\'') {
            Some(text) => text
                .chars()
                .map(|letter| (letter.to_string(), true))
                .collect(),
            None => vec![(text_key(key).to_owned(), false)],
        };
        for (press, typed) in presses {
            cx.update_window(window, |_, window, cx| match typed {
                true => window.input(&press, cx),
                false => window.press(&press, cx),
            })
            .unwrap();
        }
    }
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

/// The text of block `block`, and the label of its marker: the bullet, the number,
/// "checked" or "unchecked" for a to-do, "quote", or `None` for no marker. `None` for both
/// when the page has no block `block`.
fn block(
    block: u32,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> (Option<String>, Option<String>) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let marker = window.try_find(("block-marker", block)).and_then(|marker| {
            Some(match marker.checked() {
                Some(true) => "checked".to_owned(),
                Some(false) => "unchecked".to_owned(),
                None => marker.label()?.to_owned(),
            })
        });
        (label(window, ("block", block)), marker)
    })
    .unwrap()
}

/// The text and the marker of `block` as `block` returns them, from string slices.
fn want(text: &str, marker: Option<&str>) -> (Option<String>, Option<String>) {
    (Some(text.to_owned()), marker.map(str::to_owned))
}

#[gpui_kit::test]
fn typed_shortcuts_give_each_kind_and_undo_gives_the_prefix_back(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Shortcuts", vec![String::new()])).unwrap();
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

    // "# " makes a heading and the prefix goes. ⌘Z gives the typed prefix back, and ⇧⌘Z does
    // the shortcut again.
    keys(&["'# "], window, cx);
    assert_eq!(block(0, window, cx), want("", None));
    keys(&["cmd-z"], window, cx);
    assert_eq!(block(0, window, cx), want("# ", None));
    keys(&["shift-cmd-z"], window, cx);
    assert_eq!(block(0, window, cx), want("", None));

    // A heading of each size. Enter after a heading makes a paragraph.
    keys(
        &["'One", "enter", "'## Two", "enter", "'### Three", "enter"],
        window,
        cx,
    );
    keys(&["'#### Four", "enter"], window, cx);
    assert_eq!(block(4, window, cx), want("", None));

    // Enter in a list item makes the next item, and a shortcut also changes an item.
    keys(&["'- Bullet", "enter"], window, cx);
    assert_eq!(block(5, window, cx), want("", Some("•")));
    keys(&["'1. Step", "enter"], window, cx);
    assert_eq!(block(5, window, cx), want("Step", Some("1.")));
    assert_eq!(block(6, window, cx), want("", Some("2.")));
    // Enter in an empty item makes it a paragraph.
    keys(&["enter"], window, cx);
    assert_eq!(block(6, window, cx), want("", None));
    assert_eq!(block(7, window, cx), (None, None));

    // Backspace at the start of an item makes it a paragraph.
    keys(&["'[] Task", "enter"], window, cx);
    assert_eq!(block(6, window, cx), want("Task", Some("unchecked")));
    assert_eq!(block(7, window, cx), want("", Some("unchecked")));
    keys(&["backspace"], window, cx);
    assert_eq!(block(7, window, cx), want("", None));
    keys(&["'> Quote", "enter"], window, cx);
    assert_eq!(block(7, window, cx), want("Quote", Some("quote")));
    assert_eq!(block(8, window, cx), want("", None));

    // "-- " and "__ " make a divider, and the caret goes to a new paragraph below it.
    keys(&["'-- ", "'__ ", "'End"], window, cx);
    assert_eq!(block(9, window, cx), want("", None));
    assert_eq!(block(10, window, cx), want("End", None));
    // The first ⌘Z takes back the typing, and the second one the divider.
    keys(&["cmd-z", "cmd-z"], window, cx);
    assert_eq!(block(9, window, cx), want("__ ", None));
    assert_eq!(block(10, window, cx), (None, None));
    keys(&["shift-cmd-z", "shift-cmd-z"], window, cx);
    assert_eq!(block(10, window, cx), want("End", None));

    // A click on the checkbox checks the to-do.
    click(("block-marker", 6u32), window, cx);
    assert_eq!(block(6, window, cx), want("Task", Some("checked")));

    // After 1 s, the database has the kinds.
    cx.executor().advance_clock(Duration::from_secs(1));
    let want: Vec<_> = SAVED.map(|(text, kind)| (text.to_owned(), kind)).to_vec();
    for _ in 0..100 {
        cx.run_until_parked();
        let (_, document) = block_on(service.open(id)).unwrap();
        let saved: Vec<_> = document
            .blocks()
            .iter()
            .map(|block| (block.text().to_owned(), block.kind()))
            .collect();
        if saved == want {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the kinds {want:?}");
}
