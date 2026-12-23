//! What: This file is responsible for testing the tabs, the menu of a tab, the bar above a note,
//! and "Move to trash".
//! Why: the user opens notes in tabs, goes between them, closes them, and moves a note to the
//! Trash from the `…` menu. A note in the Trash must not come back after a restart. The menu of
//! a tab opens under the tab, and closes groups of tabs, or moves the note of a tab to the side
//! peek.
//! How: it puts two notes in a temporary database, then clicks the rows, the tabs, the `+`
//! and × buttons, and the menus, as the user does, and reads the tabs, the bar, and the page.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, px, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

#[gpui_kit::test]
fn opens_notes_in_tabs_and_closes_them(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Alpha", "Beta"] {
        block_on(service.add(title, vec![format!("Text of {title}.")])).unwrap();
    }
    drop(service);
    // The database answers from its own thread.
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
    // and when it was last edited.
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });
    assert_eq!(tabs(cx), ["Alpha"]);
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, "header-title").as_deref(), Some("Alpha"));
        assert_eq!(
            label(window, "page-edited").as_deref(),
            Some("Last edited just now")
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
fn new_tabs_open_on_the_right_and_narrow_tabs_have_no_close_button(cx: &mut TestAppContext) {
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
    let new_tab = |cx: &mut TestAppContext| {
        click("new-tab", window, cx);
        cx.update_window(window, |_, window, cx| window.press("escape", cx))
            .unwrap();
    };
    let tabs = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (0u32..)
                .map_while(|index| label(window, ("tab", index)))
                .collect::<Vec<_>>()
        })
        .unwrap()
    };
    click(("page-row", 0u32), window, cx);
    new_tab(cx);
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, ("tab", 1u32)).as_deref() == Some("Beta")
    });

    // As in Notion, `+` adds the tab on the right of the active tab, not at the end.
    click(("tab", 0u32), window, cx);
    new_tab(cx);
    assert_eq!(tabs(cx), ["Alpha", "New tab", "Beta"]);

    // A wide inactive tab has a × button.
    let has_close = |index: u32, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(("close-tab", index)).is_some()
        })
        .unwrap()
    };
    assert!(has_close(0, cx));

    // When many tabs make the tabs narrow, only the active tab has a × button, thus a click on
    // a small tab does not close it by accident.
    for _ in 0..20 {
        new_tab(cx);
    }
    assert_eq!(tabs(cx).len(), 23);
    assert!(has_close(21, cx));
    assert!(!has_close(0, cx));
    assert!(!has_close(22, cx));
}

#[gpui_kit::test]
fn move_to_trash_removes_the_note(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Keep", "Throw away"] {
        block_on(service.add(title, Vec::new())).unwrap();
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

    // The `…` button opens the menu. Its items are "Page history" and "Move to trash".
    click("page-menu", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(1usize, cx);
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
    let titles = || -> Vec<String> {
        block_on(service.list())
            .unwrap()
            .iter()
            .map(|page| page.title().to_owned())
            .collect()
    };
    assert_eq!(titles(), ["Keep"]);

    // Undo in the bar at the bottom brings the note back, in the sidebar and in the file.
    click("undo", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 1u32)).as_deref() == Some("Throw away")
            && window.try_find("undo-toast").is_none()
    });
    assert_eq!(titles(), ["Keep", "Throw away"]);
}

#[gpui_kit::test]
fn the_tab_menu_closes_tabs_and_moves_a_note_to_the_side_peek(cx: &mut TestAppContext) {
    // The items of the menu of a tab, by their place in it. Places 1 and 5 are the lines between
    // the groups.
    const MOVE_TO_SIDE_PEEK: usize = 0;
    const CLOSE_OTHERS: usize = 2;
    const CLOSE_LEFT: usize = 3;
    const CLOSE_RIGHT: usize = 4;
    const CLOSE_ALL: usize = 6;

    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let titles = ["A", "B", "C", "D", "E"];
    for title in titles {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 4u32)).is_some()
    });
    let tabs = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (0u32..)
                .map_while(|index| label(window, ("tab", index)))
                .collect::<Vec<_>>()
        })
        .unwrap()
    };
    let open_in_new_tab = |row: u32, cx: &mut TestAppContext| {
        click("new-tab", window, cx);
        cx.update_window(window, |_, window, cx| window.press("escape", cx))
            .unwrap();
        click(("page-row", row), window, cx);
    };
    let tab_menu = |tab: u32, item: usize, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.right_click(("tab", tab), cx);
            window.render_frame(cx);
            window.within("popup-menu").click(item, cx);
        })
        .unwrap();
    };
    let shows = |title: &'static str, cx: &mut TestAppContext| {
        wait_until(window, cx, |window| {
            label(window, "page-title").as_deref() == Some(title)
        });
    };
    let row = |title: &str| titles.iter().position(|t| *t == title).unwrap() as u32;
    click(("page-row", row("A")), window, cx);
    for title in &titles[1..] {
        open_in_new_tab(row(title), cx);
    }
    shows("E", cx);
    assert_eq!(tabs(cx), titles);

    // The menu opens under the tab, thus it does not hide the tab.
    cx.update_window(window, |_, window, cx| {
        window.right_click(("tab", 1u32), cx);
        window.render_frame(cx);
        let tab = window.find(("tab", 1u32)).bounds();
        let menu = window.find("popup-menu").bounds();
        assert!(menu.top() >= tab.bottom(), "{menu:?} covers {tab:?}");
        assert!(
            (menu.left() - tab.left()).abs() <= px(8.),
            "{menu:?} {tab:?}"
        );
        window.press("escape", cx);
    })
    .unwrap();

    // "Close tabs to the left" keeps the active tab.
    tab_menu(1, CLOSE_LEFT, cx);
    assert_eq!(tabs(cx), ["B", "C", "D", "E"]);
    shows("E", cx);

    // When the active tab closes, the tab of the menu becomes active.
    tab_menu(2, CLOSE_RIGHT, cx);
    assert_eq!(tabs(cx), ["B", "C", "D"]);
    shows("D", cx);

    tab_menu(0, CLOSE_OTHERS, cx);
    assert_eq!(tabs(cx), ["B"]);
    shows("B", cx);

    // "Move to side peek" closes the tab, and shows its note in the side peek.
    open_in_new_tab(row("C"), cx);
    shows("C", cx);
    tab_menu(0, MOVE_TO_SIDE_PEEK, cx);
    assert_eq!(tabs(cx), ["C"]);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_some()
            && window
                .within("side-peek")
                .try_find("page-title")
                .is_some_and(|title| title.label() == Some("B"))
    });

    // "Close all tabs" leaves one empty tab, and the side peek stays.
    tab_menu(0, CLOSE_ALL, cx);
    assert_eq!(tabs(cx), ["New tab"]);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("side-peek").is_some());
    })
    .unwrap();
}
