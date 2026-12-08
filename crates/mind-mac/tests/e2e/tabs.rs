//! What: the tests of the tabs, of the bar above a note, and of "Move to trash".
//! Why: the user opens notes in tabs, goes between them, closes them, and moves a note to the
//! Trash from the `…` menu. A note in the Trash must not come back after a restart.
//! How: it puts two notes in a temporary database, then clicks the rows, the tabs, the `+`
//! and × buttons, and the menu, as the user does, and reads the tabs, the bar, and the page.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Store, notes};

use crate::common::{TempFolder, click, label, open_app, wait_until};

#[gpui_kit::test]
fn opens_notes_in_tabs_and_closes_them(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let store = Store::open(&paths.database).unwrap();
    for title in ["Alpha", "Beta"] {
        block_on(notes::add(&store, title, vec![format!("Text of {title}.")])).unwrap();
    }
    drop(store);
    // The store answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });

    // The app opens with one empty tab.
    let tabs = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (0u32..4)
                .map_while(|index| label(window, ("tab", index)))
                .collect::<Vec<_>>()
        })
        .unwrap()
    };
    assert_eq!(tabs(cx), ["New tab"]);

    // A click on a note shows it in the active tab, and the bar shows its title, "Private",
    // and when it was made.
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });
    assert_eq!(tabs(cx), ["Alpha"]);
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, "header-title").as_deref(), Some("Alpha"));
        assert_eq!(
            label(window, "page-created").as_deref(),
            Some("Created just now")
        );
    })
    .unwrap();

    // `+` adds an empty tab and opens the search window. Esc closes the window and keeps the
    // empty tab. Then a click on a note shows it in that tab.
    click("new-tab", window, cx);
    cx.update_window(window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    assert_eq!(tabs(cx), ["Alpha", "New tab"]);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("page-title").is_none());
        assert!(window.try_find("header-title").is_none());
    })
    .unwrap();
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Beta")
    });
    assert_eq!(tabs(cx), ["Alpha", "Beta"]);

    // A click on a tab shows its note again.
    click(("tab", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });

    // A click on a note that a tab already shows goes to that tab, and adds no tab.
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Beta")
    });
    assert_eq!(tabs(cx), ["Alpha", "Beta"]);

    // The × of the active tab closes it, and the tab on its left shows.
    click(("close-tab", 1u32), window, cx);
    assert_eq!(tabs(cx), ["Alpha"]);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });

    // When the last tab closes, an empty tab takes its place.
    click(("close-tab", 0u32), window, cx);
    assert_eq!(tabs(cx), ["New tab"]);
}

#[gpui_kit::test]
fn move_to_trash_removes_the_note(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let store = Store::open(&paths.database).unwrap();
    for title in ["Keep", "Throw away"] {
        block_on(notes::add(&store, title, Vec::new())).unwrap();
    }
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Throw away")
    });

    // The `…` button opens the menu. Its first item is "Move to trash".
    click("page-menu", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(0usize, cx);
    })
    .unwrap();

    // The tab closes, and the row goes out of the sidebar.
    wait_until(window, cx, |window| {
        label(window, ("tab", 0u32)).as_deref() == Some("New tab")
            && window.try_find(("page-row", 1u32)).is_none()
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("page-row", 0u32)).as_deref(), Some("Keep"));
    })
    .unwrap();

    // The note is in the Trash in the file, thus it does not come back after a restart.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(notes::list(&store)).unwrap();
    let titles: Vec<_> = pages.iter().map(|page| page.title()).collect();
    assert_eq!(titles, ["Keep"]);
}
