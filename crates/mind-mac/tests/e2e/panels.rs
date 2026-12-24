//! What: This file is responsible for testing File → New Window, Help → Keyboard Shortcuts, and the panels
//! in the smallest window.
//! Why: the commands of the menu bar have no shortcut, thus no other test sends them. A panel at 150% in
//! the smallest window has the least room, and its buttons must stay on it.
//! How: the tests send the commands of the menu items, and read the windows and the panels.

use futures_executor::block_on;
use gpui_kit::{Action, AppContext as _, ElementId, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_mac::{
    app::commands::{
        NewWindow, OpenPageHistory, OpenSettings, OpenTrash, ShowShortcuts, shortcuts,
    },
    theme::WINDOW_MIN_SIZE,
};

use crate::{
    page_tree::{name, wait_for_rows},
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

#[gpui_kit::test]
fn a_new_window_has_an_empty_tab_and_shows_each_change(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(folder.paths().database).unwrap());
    block_on(service.add("Plan", Vec::new())).unwrap();
    cx.executor().allow_parking();
    let (first, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0)], first, cx);
    cx.update_window(first, |_, window, cx| {
        window.dispatch_action(Box::new(NewWindow), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 2);
    let second = *cx.windows().iter().find(|other| **other != first).unwrap();
    wait_for_rows(&[("Plan", 0)], second, cx);
    cx.update_window(second, |_, window, _| {
        assert_eq!(label(window, ("tab", 0u32)).as_deref(), Some("New tab"));
    })
    .unwrap();
    name(0, "Goals", first, cx);
    click("create-page", second, cx);
    for window in [first, second] {
        wait_for_rows(&[("Goals", 0), ("Untitled", 0)], window, cx);
    }
}

#[gpui_kit::test]
fn the_list_of_the_shortcuts_has_all_of_them(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(folder.paths().database).unwrap());
    block_on(service.add("Plan", vec!["one".into()])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0)], window, cx);
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["cmd-right"], window, cx);
    cx.update_window(window, |_, window, cx| {
        window.dispatch_action(Box::new(ShowShortcuts), cx);
    })
    .unwrap();
    wait_until(window, cx, |window| window.try_find("shortcuts").is_some());
    cx.update_window(window, |_, window, _| {
        for (index, shortcut) in shortcuts().iter().enumerate() {
            let label = label(window, ("shortcut", index as u64)).unwrap();
            let (name, keys) = label.rsplit_once(", ").unwrap();
            assert_eq!(name, shortcut.label);
            assert!(!keys.is_empty(), "{name} has no keys");
        }
        // The keys show as macOS writes them.
        if cfg!(target_os = "macos") {
            let new_tab = shortcuts().iter().position(|s| s.label == "New tab");
            let label = label(window, ("shortcut", new_tab.unwrap() as u64));
            assert_eq!(label.as_deref(), Some("New tab, ⌘T"));
        }
    })
    .unwrap();

    // The keys do not go to the page under the panel. Esc closes it, and the user types on.
    keys(&["'x", "escape", "' two"], window, cx);
    wait_until(window, cx, |window| {
        window.try_find("shortcuts").is_none()
            && label(window, ("block", 0u32)).as_deref() == Some("one two")
    });
}

#[gpui_kit::test]
fn the_panels_fit_in_the_smallest_window_at_150_percent(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(folder.paths().database).unwrap());
    let plan = block_on(service.add("Plan", vec!["one".into()])).unwrap();
    let old = block_on(service.add("A page with a long title in the Trash", Vec::new())).unwrap();
    block_on(service.trash(vec![old])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0)], window, cx);
    keys(&["cmd-="; 10], window, cx);
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);

    let panels: [(Box<dyn Action>, &str, Vec<ElementId>); 4] = [
        (
            Box::new(OpenPageHistory(plan, None)),
            "page-history",
            vec![
                "page-history-close".into(),
                ("version", 0u32).into(),
                "version-restore".into(),
            ],
        ),
        (
            Box::new(OpenTrash),
            "trash",
            vec![
                "trash-close".into(),
                "search-field".into(),
                ("trash-restore", 0u64).into(),
                ("trash-delete", 0u64).into(),
            ],
        ),
        (
            Box::new(ShowShortcuts),
            "shortcuts",
            vec!["shortcuts-close".into(), ("shortcut", 0u32).into()],
        ),
        (
            Box::new(OpenSettings),
            "settings",
            vec!["settings-close".into()],
        ),
    ];
    for (action, panel, parts) in panels {
        cx.update_window(window, |_, window, cx| window.dispatch_action(action, cx))
            .unwrap();
        wait_until(window, cx, |window| {
            parts.iter().all(|id| window.try_find(id.clone()).is_some())
        });
        cx.update_window(window, |_, window, _| {
            let size = window.viewport_size();
            let frame = window.find(panel.to_owned()).bounds();
            assert!(frame.right() <= size.width && frame.bottom() <= size.height);
            for id in &parts {
                let part = window.find(id.clone()).bounds();
                assert!(
                    part.is_contained_within(&frame),
                    "{id:?} is out of the {panel}: {part:?} {frame:?}"
                );
            }
        })
        .unwrap();
    }
    // The panels take the place of each other, thus one Esc closes the last one.
    keys(&["escape"], window, cx);
    wait_until(window, cx, |window| window.try_find("settings").is_none());
}

/// Tab and ⇧Tab go around in each panel. They never give the keys to the page under it.
#[gpui_kit::test]
fn tab_stays_in_the_open_panel(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(folder.paths().database).unwrap());
    let plan = block_on(service.add("Plan", vec!["one".into()])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0)], window, cx);
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["cmd-right"], window, cx);
    // A window that is not in front gets no focus events.
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();

    let panels: [(Box<dyn Action>, &str); 4] = [
        (Box::new(OpenPageHistory(plan, None)), "page-history"),
        (Box::new(OpenTrash), "trash"),
        (Box::new(ShowShortcuts), "shortcuts"),
        (Box::new(OpenSettings), "settings"),
    ];
    for (action, panel) in panels {
        cx.update_window(window, |_, window, cx| window.dispatch_action(action, cx))
            .unwrap();
        wait_until(window, cx, |window| window.try_find(panel).is_some());
        for _ in 0..30 {
            keys(&["tab", "'x"], window, cx);
        }
        for _ in 0..30 {
            keys(&["shift-tab", "'x"], window, cx);
        }
        keys(&["escape"], window, cx);
        wait_until(window, cx, |window| window.try_find(panel).is_none());
    }
    // The user types on where the caret was.
    keys(&["' two"], window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Plan")
            && label(window, ("block", 0u32)).as_deref() == Some("one two")
    });
}
