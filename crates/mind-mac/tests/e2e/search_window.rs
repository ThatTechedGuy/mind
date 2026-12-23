//! What: This file is responsible for testing the search window. The `+` button opens it for a new
//! tab. "Search" in the sidebar opens it for the current tab.
//! Why: the user opens a page in a new tab from this window: from the recent pages, by a fuzzy
//! search of the titles, or by a word in the text of a page. ↑, ↓, Enter, and Esc work in it, and
//! "New page" makes a page in the tab.
//! How: it puts notes in a temporary database, clicks `+`, types in the field, presses the keys,
//! and reads the rows, the tabs, and the open page, as the user does.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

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
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Meeting notes", vec!["Agenda for Monday".into()])).unwrap();
    block_on(service.add("Groceries", vec!["Milk and quarterly eggs".into()])).unwrap();
    block_on(service.add("Travel plans", vec!["Tokyo in spring".into()])).unwrap();
    drop(service);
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

    // The note is in the file, and the database counts it as opened.
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    assert_eq!(block_on(service.list()).unwrap().len(), 1);
}

#[gpui_kit::test]
fn the_sidebar_search_opens_a_page_in_the_current_tab(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Alpha", "Beta"] {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    drop(service);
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
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    // Made in this order, thus the newest first is not the order of the titles.
    for title in ["beta", "Note 10", "", "Alpha", "Note 2", "Gamma"] {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    drop(service);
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

#[gpui_kit::test]
fn command_p_finds_titles_and_text_with_a_typing_error(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Meeting notes", vec!["Agenda for Monday".into()])).unwrap();
    block_on(service.add("Groceries", vec!["Milk and quarterly eggs".into()])).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // ⌘P works from the text of a page. A second ⌘P keeps the typed text.
    click(("block", 0u32), window, cx);
    press("cmd-p", window, cx);
    type_text("quartrely", window, cx);
    press("cmd-p", window, cx);
    wait_until(window, cx, |window| {
        let row = window.try_find(("search-item", 1u32));
        // The row shows the line that matches.
        row.is_some_and(|row| {
            row.label() == Some("Groceries") && row.description() == Some("Milk and quarterly eggs")
        }) && label(window, ("search-item", 2u32)).is_none()
    });

    // A text that no page has. Three letters are too few for a near match.
    press("cmd-a", window, cx);
    type_text("zzz", window, cx);
    wait_until(window, cx, |window| {
        label(window, "search-message").as_deref() == Some("No results")
            && label(window, ("search-item", 1u32)).is_none()
    });

    // A near title has no line. Enter opens it in the tab that is active.
    // After Esc, the text has the focus again.
    press("escape", window, cx);
    type_text("New ", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("block", 0u32)).is_some_and(|text| text.contains("New "))
    });
    press("cmd-p", window, cx);
    type_text("groecries", window, cx);
    wait_until(window, cx, |window| {
        let row = window.try_find(("search-item", 1u32));
        row.is_some_and(|row| row.label() == Some("Groceries") && row.description().is_none())
    });
    press("enter", window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Groceries")
            && window.try_find("search-window").is_none()
            && window.try_find(("tab", 1u32)).is_none()
    });
}
