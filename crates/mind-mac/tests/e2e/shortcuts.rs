//! What: This file is responsible for testing the keyboard shortcuts ⌘T, ⌘⇧T, ⌘+, and ⌘−.
//! Why: the owner approved only these shortcuts. Each must do what the user expects: ⌘T as the
//! `+` of the tab bar, ⌘⇧T opens the tab that closed last or does nothing, and the zoom makes
//! all of the app bigger or smaller and stays after a restart.
//! How: it presses the keys as the user does, and reads the tabs, the search window, the width
//! of the sidebar, and the preferences file.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, px, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_mac::theme::WINDOW_MIN_SIZE;

use crate::support::{TempFolder, click, label, open_app, wait_until};

/// Presses `key` in `window`, and draws the next frame.
fn press(key: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The titles of the tabs, from left to right.
fn tabs(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..8)
            .map_while(|index| label(window, ("tab", index)))
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn command_t_adds_a_tab_and_command_shift_t_opens_the_closed_tab_again(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Alpha", Vec::new())).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });

    // With no closed tab, ⌘⇧T does nothing.
    press("cmd-shift-t", window, cx);
    assert_eq!(tabs(window, cx), ["Alpha"]);

    // ⌘T does what `+` does: an empty tab on the right, and the search window.
    press("cmd-t", window, cx);
    assert_eq!(tabs(window, cx), ["Alpha", "New tab"]);
    cx.update_window(window, |_, window, cx| {
        assert!(window.try_find("search-window").is_some());
        window.press("escape", cx);
    })
    .unwrap();

    // ⌘⇧T opens the note of a closed tab again, on the right of the active tab, one time.
    click(("close-tab", 0u32), window, cx);
    assert_eq!(tabs(window, cx), ["New tab"]);
    press("cmd-shift-t", window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });
    assert_eq!(tabs(window, cx), ["New tab", "Alpha"]);
    press("cmd-shift-t", window, cx);
    assert_eq!(tabs(window, cx), ["New tab", "Alpha"]);
}

#[gpui_kit::test]
fn command_plus_and_minus_zoom_all_of_the_app(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    let sidebar = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find("sidebar").bounds().size.width
        })
        .unwrap()
    };
    assert_eq!(sidebar(cx), px(240.));

    // ⌘+ is ⌘= on the keyboard. 110% makes the 240 px sidebar 264 px.
    press("cmd-=", window, cx);
    assert_eq!(sidebar(cx), px(264.));
    let saved = std::fs::read_to_string(folder.paths().preferences).unwrap();
    assert!(saved.contains("zoom = 1.1"), "{saved}");

    // ⌘− goes down one level at a time, and stops at 80%.
    for _ in 0..10 {
        press("cmd--", window, cx);
    }
    assert_eq!(sidebar(cx), px(192.));

    // At the largest zoom, 150%, in the smallest window, the sidebar and the page still fit
    // side by side, and the `+` of the tab bar stays in the window.
    for _ in 0..10 {
        press("cmd-=", window, cx);
    }
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);
    assert_eq!(sidebar(cx), px(360.));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let page = window.find("page").bounds();
        let new_tab = window.find("new-tab").bounds();
        assert_eq!(page.right(), WINDOW_MIN_SIZE.width);
        assert!(page.size.width >= px(360.), "{page:?}");
        assert!(new_tab.right() <= WINDOW_MIN_SIZE.width, "{new_tab:?}");
    })
    .unwrap();
}
