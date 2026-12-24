//! What: This file is responsible for testing the Library screen, the slash menu, the find bar, and the
//! settings at 150% zoom in the smallest window.
//! Why: at this size, the Library column went over the sidebar, its right end went out of the
//! window, the slash menu went over the tab bar, and the find bar went over the sidebar.
//! How: it zooms to 150% and makes the window 720 × 480, as the user can. Then it opens the
//! Library, and later types "/" at the end of a long note, where the menu opens above the
//! "/". Last, it opens the find bar and the settings. It compares the bounds of the parts on the screen.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, ElementId, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_mac::theme::WINDOW_MIN_SIZE;

use crate::support::{TempFolder, click, keys, open_app, wait_until};

#[gpui_kit::test]
fn the_parts_of_the_window_stay_in_their_place_at_150_percent(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let lines = (1..=30).map(|line| format!("Line {line}")).collect();
    block_on(service.add("Long", lines)).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    keys(&["cmd-="; 10], window, cx);
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);

    // The Library starts to the right of the sidebar.
    click("open-library", window, cx);
    // The table measures its column in a frame, and then folds its time columns.
    wait_until(window, cx, |window| {
        window.try_find(("library-row", 0u32)).is_some()
            && window.try_find("library-header-last-edited-time").is_none()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let sidebar = window.find("sidebar").bounds();
        let search = window.find("library-search").bounds();
        assert!(
            search.left() >= sidebar.right(),
            "the Library is over the sidebar: {search:?} {sidebar:?}"
        );
        // The right end of the column stays in the window: the button, the toolbar, and the
        // table, which folds its time columns.
        let right = window.viewport_size().width;
        let ids: [ElementId; 4] = [
            "library-create-page".into(),
            "library-filter".into(),
            "library-header-title".into(),
            ("library-row-menu", 0u64).into(),
        ];
        for id in ids {
            let bounds = window.find(id.clone()).bounds();
            assert!(
                bounds.right() <= right,
                "{id:?} is out of the window: {bounds:?}, window right {right:?}"
            );
        }
    })
    .unwrap();

    // At the end of the note, the menu opens above the "/" and stays below the tab bar.
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["cmd-down", "'/"], window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The content of the page starts below the tab bar and the page bar.
        let content = window.find("page-content").bounds();
        let menu = window.find("slash-menu").bounds();
        assert!(
            menu.top() >= content.top(),
            "the slash menu is over the tab bar: {menu:?} {content:?}"
        );
    })
    .unwrap();

    // The find bar gets as narrow as the page.
    keys(&["escape", "cmd-f"], window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let sidebar = window.find("sidebar").bounds();
        let bar = window.find("find-bar").bounds();
        let close = window.find("find-close").bounds();
        assert!(
            bar.left() >= sidebar.right() && close.right() <= window.viewport_size().width,
            "the find bar is not in the page: {bar:?} {close:?} {sidebar:?}"
        );
    })
    .unwrap();

    // A long hint wraps, thus the check mark and the switch at its right stay in the panel.
    keys(&["escape"], window, cx);
    click("open-settings", window, cx);
    click("tab-assistants", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("assistants-ask").is_some()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let panel = window.find("settings").bounds();
        for id in ["assistants-ask", "assistants-limited"] {
            let bounds = window.find(id).bounds();
            assert!(
                bounds.right() <= panel.right(),
                "{id}: {bounds:?} {panel:?}"
            );
        }
        // The hint of this mode is below its label.
        let line = window.find("tab-assistants").bounds().size.height;
        assert!(window.find("assistants-ask").bounds().size.height > line);
    })
    .unwrap();
}
