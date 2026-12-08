//! What: the tests of the search window that `+` opens for a new tab, and that "Search" in the
//! sidebar opens for the current tab.
//! Why: the user opens a page in a new tab from this window: from the recent pages, by a fuzzy
//! search of the titles, or by a word in the text of a page. ↑, ↓, Enter, and Esc work in it, and
//! "New page" makes a page in the tab.
//! How: it puts notes in a temporary database, clicks `+`, types in the field, presses the keys,
//! and reads the rows, the tabs, and the open page, as the user does.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Store, notes};

use crate::common::{TempFolder, click, label, open_app, wait_until};

/// Returns the labels of the rows of the search window, from the top: "New page" and the pages.
fn rows(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..40)
            .filter_map(|index| label(window, ("search-item", index)))
            .collect()
    })
    .unwrap()
}

/// Sends `key`, such as "down" or "enter", to the focused element.
fn press(key: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.press(key, cx))
        .unwrap();
}

/// Types `text` in the focused field.
fn type_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.input(text, cx))
        .unwrap();
}

#[gpui_kit::test]
fn finds_and_opens_a_page_in_the_new_tab(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let store = Store::open(&paths.database).unwrap();
    block_on(notes::add(
        &store,
        "Meeting notes",
        vec!["Agenda for Monday".into()],
    ))
    .unwrap();
    block_on(notes::add(
        &store,
        "Groceries",
        vec!["Milk and quarterly eggs".into()],
    ))
    .unwrap();
    block_on(notes::add(
        &store,
        "Travel plans",
        vec!["Tokyo in spring".into()],
    ))
    .unwrap();
    drop(store);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 2u32)).is_some()
    });

    // `+` opens the window. "New page" is first, then the pages, the newest first, under the
    // name of their day.
    click("new-tab", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("search-item", 2u32)).is_some()
    });
    let shown = rows(window, cx);
    assert_eq!(
        shown,
        ["New page", "Travel plans", "Groceries", "Meeting notes"]
    );

    // A fuzzy search of the titles: "mtg" finds "Meeting notes".
    type_text("mtg", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("search-item", 1u32)).as_deref() == Some("Meeting notes")
            && label(window, ("search-item", 2u32)).is_none()
    });

    // A word in the text of a page, also only its start: "quart" finds "Groceries".
    for _ in 0..3 {
        press("backspace", window, cx);
    }
    type_text("quart", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("search-item", 1u32)).as_deref() == Some("Groceries")
            && label(window, ("search-item", 2u32)).is_none()
    });

    // No match shows only "New page".
    type_text("zzz", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("search-item", 1u32)).is_none()
    });

    // With the field empty again, ↓ moves the selection, and the preview shows that page.
    // Enter opens it in the new tab and closes the window.
    for _ in 0.."quartzzz".len() {
        press("backspace", window, cx);
    }
    wait_until(window, cx, |window| {
        label(window, ("search-item", 3u32)).is_some()
    });
    // The first page is selected; ↓ selects the second, "Groceries".
    press("down", window, cx);
    wait_until(window, cx, |window| {
        label(window, "search-preview").as_deref() == Some("Groceries")
    });
    press("enter", window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Groceries")
            && window.try_find("search-window").is_none()
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("tab", 1u32)).as_deref(), Some("Groceries"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn new_page_makes_a_page_in_the_new_tab(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);

    // Esc closes the window and keeps the empty tab.
    click("new-tab", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("search-item", 0u32)).is_some()
    });
    press("escape", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("search-window").is_none());
        assert_eq!(label(window, ("tab", 1u32)).as_deref(), Some("New tab"));
    })
    .unwrap();

    // A click on "New page" makes a note, shows it in the tab, and adds its row.
    click("new-tab", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("search-item", 0u32)).is_some()
    });
    click(("search-item", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find("page-title").is_some() && window.try_find(("page-row", 0u32)).is_some()
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("tab", 2u32)).as_deref(), Some("Untitled"));
    })
    .unwrap();

    // The note is in the file, and the store counts it as opened.
    let store = Store::open(&paths.database).unwrap();
    assert_eq!(block_on(notes::list(&store)).unwrap().len(), 1);
}

#[gpui_kit::test]
fn the_sidebar_search_opens_a_page_in_the_current_tab(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let store = Store::open(&paths.database).unwrap();
    for title in ["Alpha", "Beta"] {
        block_on(notes::add(&store, title, Vec::new())).unwrap();
    }
    drop(store);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });

    // "Search" opens the same window and adds no tab. The page goes into the current tab.
    click("search", window, cx);
    // Item 1 is the name of the group "Today", and item 2 is the first page.
    wait_until(window, cx, |window| {
        window.try_find(("search-item", 2u32)).is_some()
    });
    type_text("bet", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("search-item", 1u32)).as_deref() == Some("Beta")
            && label(window, ("search-item", 2u32)).is_none()
    });
    press("enter", window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Beta")
            && window.try_find("search-window").is_none()
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("tab", 0u32)).as_deref(), Some("Beta"));
        assert!(window.try_find(("tab", 1u32)).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn sorts_the_pages_by_title(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let store = Store::open(&paths.database).unwrap();
    // Made in this order, thus the newest first is not the order of the titles.
    for title in ["beta", "Note 10", "", "Alpha", "Note 2", "Gamma"] {
        block_on(notes::add(&store, title, Vec::new())).unwrap();
    }
    drop(store);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    click("new-tab", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("search-item", 6u32)).is_some()
    });

    // Sort → "Title: A to Z", the second item of the menu. Capital and small letters sort
    // together, numbers sort as numbers, a page with no title comes last, and the day groups
    // go away.
    click("filter-sort", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(1usize, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("search-item", 1u32)).as_deref() == Some("Alpha")
    });
    assert_eq!(
        rows(window, cx),
        [
            "New page", "Alpha", "beta", "Gamma", "Note 2", "Note 10", "Untitled"
        ]
    );

    // "Title: Z to A" is the third item.
    click("filter-sort", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(2usize, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("search-item", 1u32)).as_deref() == Some("Note 10")
    });
    assert_eq!(
        rows(window, cx),
        [
            "New page", "Note 10", "Note 2", "Gamma", "beta", "Alpha", "Untitled"
        ]
    );
}
