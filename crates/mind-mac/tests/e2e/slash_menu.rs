//! What: This file is responsible for testing the slash menu.
//! Why: as in Notion, "/" must show the kinds of block, the typed text must make the list
//! shorter, the keys must pick a kind, and Esc must close the menu and keep the text.
//! How: it opens an empty note as the user does, and types "/" and the text after it, one key
//! at a time. It reads the items of the menu and the text of the blocks after each step. After
//! 1 s, it reads the kinds from the database.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::BlockKind;

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The names of the items of the slash menu on the screen. Empty when the menu is closed.
fn items(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|item| label(window, ("slash-item", item)))
            .collect()
    })
    .unwrap()
}

/// The text of block `block`, or `None` when the page has no block `block`.
fn text(block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, ("block", block))
    })
    .unwrap()
}

#[gpui_kit::test]
fn slash_menu_filters_picks_with_the_keys_and_closes_with_escape(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Slash", vec![String::new()])).unwrap();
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

    // "/" shows all the kinds, in the order of the menus, and then the database.
    keys(&["'/"], window, cx);
    let mut all: Vec<_> = BlockKind::ALL.map(|kind| kind.name().to_owned()).to_vec();
    all.push("Database".to_owned());
    assert_eq!(items(window, cx), all);

    // "/hea" shows only the four headings and the four toggle headings.
    keys(&["'hea"], window, cx);
    assert_eq!(
        items(window, cx),
        [
            "Heading 1",
            "Heading 2",
            "Heading 3",
            "Heading 4",
            "Toggle heading 1",
            "Toggle heading 2",
            "Toggle heading 3",
            "Toggle heading 4"
        ]
    );

    // The short name of a heading also finds it, as in Notion.
    keys(&["backspace", "backspace", "backspace", "'h1"], window, cx);
    assert_eq!(items(window, cx), ["Heading 1"]);
    keys(&["backspace", "backspace", "'hea"], window, cx);

    // ↓ and Enter pick Heading 2, remove "/hea", and close the menu.
    keys(&["down", "enter"], window, cx);
    assert_eq!(items(window, cx), Vec::<String>::new());
    assert_eq!(text(0, window, cx).as_deref(), Some(""));
    assert_eq!(text(1, window, cx), None);
    keys(&["'Title", "enter"], window, cx);

    // Esc closes the menu, and the typed text stays.
    keys(&["'/qu"], window, cx);
    assert_eq!(items(window, cx), ["Quote"]);
    keys(&["escape"], window, cx);
    assert_eq!(items(window, cx), Vec::<String>::new());
    assert_eq!(text(1, window, cx).as_deref(), Some("/qu"));

    // After 1 s, the database has the heading and the text after Esc.
    cx.executor().advance_clock(Duration::from_secs(1));
    let want = [
        ("Title".to_owned(), BlockKind::Heading2),
        ("/qu".to_owned(), BlockKind::Paragraph),
    ];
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
    panic!("the database does not have the blocks {want:?}");
}
