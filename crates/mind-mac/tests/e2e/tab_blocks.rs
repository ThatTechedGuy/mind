//! What: This file is responsible for testing tabs blocks. The test checks that only the blocks of
//! the active tab show, that `+` adds a tab, that a click picks a tab, that a double-click
//! renames a tab, that Delete removes a tab and ⌘Z gives it back, and that a restart keeps the
//! active tab.
//! Why: the active tab is in the kind of the block, and a tab is a block with its blocks as
//! children. Thus the list, undo, and the database must all obey them. A block of a tab that
//! is not active and that shows is a bug that the user sees at once.
//! How: it makes a tabs block with the slash menu, as the user does, and clicks the names, the
//! `+`, and the menu of a name. It reads the rows and the names from their labels. Then it
//! closes the window, reads the database, and opens the app again.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::BlockKind;

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The text of the rows of blocks 2 and 4: the first line of each tab, `None` for a block that
/// does not show.
fn lines(window: AnyWindowHandle, cx: &mut TestAppContext) -> [Option<String>; 2] {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        [2u32, 4].map(|block| label(window, ("block", block)))
    })
    .unwrap()
}

/// The names of the tabs, and the index of the active name.
fn names(window: AnyWindowHandle, cx: &mut TestAppContext) -> (Vec<String>, Option<usize>) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let names: Vec<_> = (0u32..4)
            .map_while(|tab| window.try_find(("tab-name", tab)))
            .map(|name| (name.label().map(str::to_owned), name.selected()))
            .collect();
        let active = names
            .iter()
            .position(|(_, selected)| *selected == Some(true));
        (
            names.into_iter().filter_map(|(name, _)| name).collect(),
            active,
        )
    })
    .unwrap()
}

/// `Some` text for each line in `texts`, and `None` for each `""`.
fn shown(texts: [&str; 2]) -> [Option<String>; 2] {
    texts.map(|text| (!text.is_empty()).then(|| text.to_owned()))
}

#[gpui_kit::test]
fn a_tabs_block_shows_only_its_active_tab_and_keeps_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Tabs", vec![String::new()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // The slash menu makes a tabs block with one tab, and the caret is in the tab.
    click(("block", 0u32), window, cx);
    keys(&["'/tabs", "enter", "'one"], window, cx);
    assert_eq!(lines(window, cx), shown(["one", ""]));
    assert_eq!(names(window, cx), (vec!["Tab 1".to_owned()], Some(0)));

    // `+` adds a tab and makes it active, thus "one" does not show.
    click("tab-add", window, cx);
    keys(&["'two"], window, cx);
    assert_eq!(lines(window, cx), shown(["", "two"]));
    let two_tabs = vec!["Tab 1".to_owned(), "Tab 2".to_owned()];
    assert_eq!(names(window, cx), (two_tabs, Some(1)));

    // A click on the first name shows "one" again.
    click(("tab-name", 0u32), window, cx);
    assert_eq!(lines(window, cx), shown(["one", ""]));

    // A double-click on the second name opens a field with the name selected. Enter keeps the
    // typed name.
    cx.update_window(window, |_, window, cx| {
        window.double_click(("tab-name", 1u32), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("Second", cx);
        window.press("enter", cx);
    })
    .unwrap();
    let renamed = vec!["Tab 1".to_owned(), "Second".to_owned()];
    assert_eq!(names(window, cx), (renamed.clone(), Some(1)));
    assert_eq!(lines(window, cx), shown(["", "two"]));

    // Delete in the menu of the active name removes the tab with "two". The active index is
    // now after the last tab, thus the last tab shows.
    cx.update_window(window, |_, window, cx| {
        window.right_click(("tab-name", 1u32), cx);
    })
    .unwrap();
    wait_until(window, cx, |window| window.try_find("popup-menu").is_some());
    cx.update_window(window, |_, window, cx| {
        window.within("popup-menu").click(0, cx);
    })
    .unwrap();
    assert_eq!(names(window, cx), (vec!["Tab 1".to_owned()], Some(0)));
    assert_eq!(lines(window, cx), shown(["one", ""]));

    // ⌘Z gives the tab back with "two", and it is active again.
    keys(&["cmd-z"], window, cx);
    assert_eq!(names(window, cx), (renamed, Some(1)));
    assert_eq!(lines(window, cx), shown(["", "two"]));

    // The database keeps the tabs, their blocks, and the active tab.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    let want = [
        ("", BlockKind::Tabs { active: 1 }, 0),
        ("Tab 1", BlockKind::Tab, 1),
        ("one", BlockKind::Paragraph, 2),
        ("Second", BlockKind::Tab, 1),
        ("two", BlockKind::Paragraph, 2),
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

    // After a restart, the second tab is still active.
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 4u32)).is_some()
    });
    assert_eq!(lines(window, cx), shown(["", "two"]));
    assert_eq!(names(window, cx).1, Some(1));
}
