//! What: This file is responsible for testing the path of a page in the page bar and in the side
//! peek. The test checks the clicks on its parts, the `…` menu, the changes of the path, and its
//! place in the smallest window.
//! Why: the path tells the user where the page is. A wrong path, or a page of the path that the user
//! cannot reach, would send the user to the wrong place.
//! How: it opens the deepest of five pages in a tab, in the side peek, and in a second window. It
//! renames a page above it, moves it, and takes that back.
//! After each step, it reads all the paths. Then it gives two pages a long title, and compares the
//! bounds of the parts in the smallest window at 80%, 100%, and 150% zoom.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Pixels, TestAppContext, Window, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_mac::theme::{WINDOW_MIN_SIZE, WINDOW_SIZE};

use crate::{
    page_drag::{Part, Shown, drag},
    page_tree::{click_in_row, name, wait_for_rows},
    row_menu::{OPEN_IN_NEW_TAB, OPEN_IN_NEW_WINDOW, OPEN_IN_SIDE_PEEK, menu_item},
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// The bar of the open page, and the side peek.
const PAGE: &str = "page-header";
const PEEK: &str = "side-peek";

/// The parts of the path in `bar`, from left to right, with the left and the right edge of each.
fn parts(window: &mut Window, bar: &'static str) -> Vec<(String, Pixels, Pixels)> {
    if window.try_find(bar).is_none() {
        return Vec::new();
    }
    let bar = window.within(bar);
    let crumbs = (0usize..8).filter_map(|index| bar.try_find(("crumb", index)));
    let more = bar
        .try_find("crumb-more")
        .map(|more| ("…".to_owned(), more));
    let mut parts: Vec<_> = crumbs
        .chain(bar.try_find("header-title"))
        .map(|part| (part.label().unwrap_or_default().to_owned(), part))
        .chain(more)
        .map(|(title, part)| (title, part.bounds().left(), part.bounds().right()))
        .collect();
    parts.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    parts
}

/// Waits until the path in `bar` shows exactly `path`, such as "Home / … / Shelf".
fn wait_for_path(path: &str, bar: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        let titles: Vec<_> = parts(window, bar).into_iter().map(|part| part.0).collect();
        titles.join(" / ") == path
    });
}

/// Clicks the tab with the title `title`. A tab before it can close, thus its index can change.
fn click_tab(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        let index =
            (0u32..3).find(|&index| label(window, ("tab", index)).as_deref() == Some(title));
        window.click(("tab", index.expect("the tab")), cx);
    })
    .unwrap();
}

/// Opens the `…` menu of the path in `bar`, and clicks its item at `item`.
fn click_hidden(item: usize, bar: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.within(bar).click("crumb-more", cx);
        window.render_frame(cx);
        window.within("popup-menu").click(item, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_path_follows_the_tree_and_opens_each_page_of_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(&folder.paths().database).unwrap());
    let mut parent = None;
    for title in ["Home", "Garden", "Seeds", "Tools", "Shelf"] {
        let page = block_on(service.create(parent)).unwrap();
        block_on(service.rename(page.id(), title)).unwrap();
        parent = Some(page.id());
    }
    block_on(service.add("Work", Vec::new())).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Home", 0), ("Work", 0)], window, cx);
    for row in 0..4 {
        click_in_row("page-row-chevron", row, window, cx);
    }
    let all = [
        ("Home", 0),
        ("Garden", 1),
        ("Seeds", 2),
        ("Tools", 3),
        ("Shelf", 4),
        ("Work", 0),
    ];
    wait_for_rows(&all, window, cx);

    // Each page of the path opens with a click: the shown ones, and the hidden ones in the menu.
    click(("page-row", 4u32), window, cx);
    wait_for_path("Home / … / Tools / Shelf", PAGE, window, cx);
    click_hidden(1, PAGE, window, cx);
    wait_for_path("Home / Garden / Seeds", PAGE, window, cx);
    click(("crumb", 0usize), window, cx);
    wait_for_path("Home", PAGE, window, cx);

    // The side peek has its own path, and a click in it keeps the page of the tab.
    menu_item(4, OPEN_IN_SIDE_PEEK, window, cx);
    wait_for_path("Home / … / Tools / Shelf", PEEK, window, cx);
    click_hidden(0, PEEK, window, cx);
    wait_for_path("Home / Garden", PEEK, window, cx);
    wait_for_path("Home", PAGE, window, cx);

    // Shelf is in a hidden tab, and in a second window. Seeds is in the side peek.
    menu_item(4, OPEN_IN_NEW_TAB, window, cx);
    menu_item(5, OPEN_IN_NEW_TAB, window, cx);
    menu_item(2, OPEN_IN_SIDE_PEEK, window, cx);
    menu_item(4, OPEN_IN_NEW_WINDOW, window, cx);
    cx.run_until_parked();
    let second = cx.windows().into_iter().find(|other| *other != window);
    let second = second.expect("a second window");
    wait_for_path("Work", PAGE, window, cx);
    let check = |shelf: &str, seeds: &str, cx: &mut TestAppContext| {
        wait_for_path(seeds, PEEK, window, cx);
        wait_for_path(shelf, PAGE, second, cx);
        // The hidden tab shows, and then Work shows again. The side peek makes this bar narrow, thus
        // the time of the last change goes away, and the path keeps its room.
        click_tab("Shelf", window, cx);
        wait_for_path(shelf, PAGE, window, cx);
        cx.update_window(window, |_, window, _| {
            assert!(window.try_find("page-edited").is_none());
        })
        .unwrap();
        click_tab("Work", window, cx);
    };
    check("Home / … / Tools / Shelf", "Home / Garden / Seeds", cx);

    // A rename, a move, and its Undo.
    name(0, "House", window, cx);
    check("House / … / Tools / Shelf", "House / Garden / Seeds", cx);
    assert_eq!(drag(2, 5, Part::Middle, window, cx), Shown::Fill);
    check("Work / Seeds / Tools / Shelf", "Work / Seeds", cx);
    click("undo", window, cx);
    check("House / … / Tools / Shelf", "House / Garden / Seeds", cx);

    // With long titles in the smallest window, no part goes out of its bar or over another part, the
    // open page keeps some width, and the menu still has the hidden pages.
    let long = "A long title that no small window can show in full, with many more words";
    name(0, long, second, cx);
    name(4, long, second, cx);
    cx.simulate_window_resize(second, WINDOW_MIN_SIZE);
    // 80%, then two levels up to 100%, then 150%.
    for (zoom, presses) in [("cmd--", 10), ("cmd-=", 2), ("cmd-=", 10)] {
        keys(&vec![zoom; presses], second, cx);
        cx.update_window(second, |_, window, cx| {
            window.render_frame(cx);
            let parts = parts(window, PAGE);
            assert!(parts.iter().any(|part| part.0 == "…"), "{zoom}: {parts:?}");
            // The arrows are at the left of the path, in the bar.
            let bar = window.find(PAGE).bounds();
            let [back, forward] = ["go-back", "go-forward"].map(|id| window.find(id).bounds());
            assert!(bar.left() <= back.left(), "{zoom}: {back:?} {bar:?}");
            assert!(back.right() <= forward.left(), "{zoom}: {forward:?}");
            assert!(forward.right() <= parts[0].1, "{zoom}: {parts:?}");
            assert!(
                parts.windows(2).all(|two| two[0].2 <= two[1].1),
                "{parts:?}"
            );
            let (_, left, right) = parts.last().unwrap();
            assert!(*right - *left >= px(40.), "{zoom}: {parts:?}");
            let menu = window.find("page-menu").bounds();
            assert!(*right <= menu.left(), "{zoom}: {parts:?} {menu:?}");
            assert!(menu.right() <= window.viewport_size().width, "{menu:?}");
        })
        .unwrap();
    }
    // At 150%, the bar has no room for the first page, thus it is the first one of the menu.
    click_hidden(1, PAGE, second, cx);
    wait_until(second, cx, |window| {
        label(window, "page-title").as_deref() == Some("Garden")
    });

    // The side peek is wider than its place here, and its path stays in the window.
    // The menu of the row needs the larger window.
    cx.simulate_window_resize(second, WINDOW_SIZE);
    menu_item(1, OPEN_IN_SIDE_PEEK, second, cx);
    cx.simulate_window_resize(second, WINDOW_MIN_SIZE);
    wait_until(second, cx, |window| {
        let right = window.viewport_size().width;
        let parts = parts(window, PEEK);
        !parts.is_empty() && parts.iter().all(|part| part.2 <= right)
    });

    // At 100%, the side peek leaves 80 px for the bar of the page. The two `…` buttons are not cut.
    keys(&["cmd--"; 10], second, cx);
    keys(&["cmd-="; 2], second, cx);
    cx.update_window(second, |_, window, cx| {
        window.render_frame(cx);
        let [menu, peek] = ["page-menu", PEEK].map(|id| window.find(id).bounds());
        assert!(menu.right() <= peek.left(), "{menu:?} {peek:?}");
        let bar = window.within(PAGE);
        let [path, more] = ["breadcrumb", "crumb-more"].map(|id| bar.find(id).bounds());
        assert!(more.right() <= path.right(), "{more:?} {path:?}");
        assert!(more.right() <= menu.left(), "{more:?} {menu:?}");
    })
    .unwrap();
}
