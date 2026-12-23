//! What: This file is responsible for testing the back and forward arrows of the page bar. The test
//! checks the history of each tab, quick clicks, text that is not saved yet, a note that two tabs
//! show, a tab that opens again, and pages that go to the Trash.
//! Why: an arrow that goes to the wrong page, or to a page in the Trash, loses the place of the user.
//! A step also closes the page that shows, thus its text must not be lost.
//! How: it opens pages from the sidebar, from the path, and from the Library, as the user does. After
//! each step, it reads the title in the bar, and whether each arrow is enabled. Then it opens the app
//! again on the same files.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::{
    page_tree::{click_in_row, wait_for_rows},
    row_menu::{MOVE_TO_TRASH, OPEN_IN_NEW_TAB, menu_item},
    support::{TempFolder, click, keys, label, open_app, text_key, wait_for_saved, wait_until},
};

const BACK: &str = "go-back";
const FORWARD: &str = "go-forward";

/// Waits until the active tab shows `title`, and the back and the forward arrow are enabled as
/// `back` and `forward` tell. An empty tab has no title. A page must also show its text.
fn wait_for(
    title: &str,
    [back, forward]: [bool; 2],
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    wait_until(window, cx, |window| {
        let enabled = |arrow| window.find(arrow).disabled() != Some(true);
        let page = match title {
            "" | "Library" => None,
            title => Some(title),
        };
        label(window, "header-title").as_deref().unwrap_or_default() == title
            && label(window, "page-title").as_deref() == page
            && [enabled(BACK), enabled(FORWARD)] == [back, forward]
    });
}

/// The titles of the tabs.
fn tabs(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|index| label(window, ("tab", index)))
            .collect()
    })
    .unwrap()
}

/// Types `text` at the end of the first block of the page.
fn type_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.click(("block", 0u32), cx);
        window.press(text_key("cmd-right"), cx);
        window.input(text, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrows_go_back_and_forward_in_each_tab(
    cx: &mut TestAppContext,
    restart: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(&folder.paths().database).unwrap());
    let make = |title: &str, parent| {
        let id = block_on(service.create(parent)).unwrap().id();
        block_on(service.rename(id, title)).unwrap();
        id
    };
    let home = make("Home", None);
    let garden = make("Garden", Some(home));
    make("Seeds", Some(garden));
    make("Work", None);
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Home", 0), ("Work", 0)], window, cx);
    for row in 0..2 {
        click_in_row("page-row-chevron", row, window, cx);
    }
    let all = [("Home", 0), ("Garden", 1), ("Seeds", 2), ("Work", 0)];
    wait_for_rows(&all, window, cx);
    let [row_home, row_garden, row_seeds, row_work] = [0u32, 1, 2, 3].map(|row| ("page-row", row));
    let step = |arrow: &'static str, cx: &mut TestAppContext| click(arrow, window, cx);

    // A new tab has no place to go to. The clicks in the sidebar and in the path go in one history.
    wait_for("", [false, false], window, cx);
    click(row_home, window, cx);
    wait_for("Home", [false, false], window, cx);
    // The clock of the test stands still, thus only a page that closes saves its text.
    type_text("Not saved yet", window, cx);
    click(row_work, window, cx);
    wait_for("Work", [true, false], window, cx);
    click(row_garden, window, cx);
    wait_for("Garden", [true, false], window, cx);
    click(("crumb", 0usize), window, cx);
    wait_for("Home", [true, false], window, cx);

    // Quick clicks do not wait for the pages between. A click with no place to go to does nothing.
    let quick = |arrow: &'static str, clicks: usize, cx: &mut TestAppContext| {
        for _ in 0..clicks {
            cx.update_window(window, |_, window, cx| {
                window.click(arrow, cx);
                window.render_frame(cx);
            })
            .unwrap();
        }
    };
    quick(BACK, 5, cx);
    wait_for("Home", [false, true], window, cx);
    wait_until(window, cx, |window| {
        label(window, ("block", 0u32)).as_deref() == Some("Not saved yet")
    });
    quick(FORWARD, 2, cx);
    wait_for("Garden", [true, true], window, cx);
    step(BACK, cx);
    wait_for("Work", [true, true], window, cx);

    // A new place after a step back removes the places after it. The Library is a place also.
    click("open-library", window, cx);
    wait_for("Library", [true, false], window, cx);
    click(row_garden, window, cx);
    wait_for("Garden", [true, false], window, cx);
    step(BACK, cx);
    wait_for("Library", [true, true], window, cx);

    // A second tab has its own history. Back in the first tab stays there, also when the second tab
    // shows the page. The two tabs then edit one text.
    menu_item(0, OPEN_IN_NEW_TAB, window, cx);
    wait_for("Home", [false, false], window, cx);
    click(row_work, window, cx);
    wait_for("Work", [true, false], window, cx);
    click(("tab", 0u32), window, cx);
    wait_for("Library", [true, true], window, cx);
    step(BACK, cx);
    wait_for("Work", [true, true], window, cx);
    assert_eq!(tabs(window, cx), ["Work", "Work"]);
    type_text("One text", window, cx);
    // A click on the page that shows goes to no other tab, and is not a new place.
    click(("tab", 1u32), window, cx);
    click(row_work, window, cx);
    wait_for("Work", [true, false], window, cx);
    wait_until(window, cx, |window| {
        label(window, ("block", 0u32)).as_deref() == Some("One text")
    });

    // The page also loads in the second tab, while the first tab shows it.
    step(BACK, cx);
    wait_for("Home", [false, true], window, cx);
    step(FORWARD, cx);
    wait_for("Work", [true, false], window, cx);

    // The first tab goes back to Home, and the second tab closes before the database answers. The
    // text that the second tab did not save yet stays.
    step(BACK, cx);
    wait_for("Home", [false, true], window, cx);
    type_text(", more", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.click(("tab", 0u32), cx);
        window.render_frame(cx);
        window.click(BACK, cx);
        window.render_frame(cx);
        window.click(("close-tab", 1u32), cx);
    })
    .unwrap();
    wait_for("Home", [false, true], window, cx);
    assert_eq!(tabs(window, cx), ["Home"]);
    cx.update_window(window, |_, window, _| {
        let text = label(window, ("block", 0u32));
        assert_eq!(text.as_deref(), Some("Not saved yet, more"));
    })
    .unwrap();

    // A tab that opens again has its history. Another tab must not show its page.
    step(FORWARD, cx);
    wait_for("Work", [true, true], window, cx);
    keys(&["shift-cmd-t"], window, cx);
    wait_for("Home", [false, true], window, cx);
    assert_eq!(tabs(window, cx), ["Work", "Home"]);
    click(("close-tab", 1u32), window, cx);
    wait_for("Work", [true, true], window, cx);

    // The history is now Home, Work, Library, Garden, Seeds, Library. Garden goes to the Trash with
    // Seeds, thus the Library is there one time only.
    quick(FORWARD, 2, cx);
    wait_for("Garden", [true, false], window, cx);
    click(row_seeds, window, cx);
    wait_for("Seeds", [true, false], window, cx);
    click("open-library", window, cx);
    wait_for("Library", [true, false], window, cx);
    menu_item(1, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("Home", 0), ("Work", 0)], window, cx);
    step(BACK, cx);
    wait_for("Work", [true, true], window, cx);

    // Undo brings the pages back, but not in the history.
    click("undo", window, cx);
    wait_for_rows(&all, window, cx);
    step(FORWARD, cx);
    wait_for("Library", [true, false], window, cx);

    // An arrow with only pages of the Trash left is disabled.
    click(row_garden, window, cx);
    wait_for("Garden", [true, false], window, cx);
    click(row_work, window, cx);
    wait_for("Work", [true, false], window, cx);
    menu_item(2, OPEN_IN_NEW_TAB, window, cx);
    wait_for("Seeds", [false, false], window, cx);
    click(("tab", 0u32), window, cx);
    quick(BACK, 3, cx);
    wait_for("Work", [true, true], window, cx);
    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("Work", 0)], window, cx);
    wait_for("Work", [false, true], window, cx);
    assert_eq!(tabs(window, cx), ["Work"]);
    quick(FORWARD, 2, cx);
    wait_for("Work", [true, false], window, cx);
    step(BACK, cx);
    wait_for("Library", [true, true], window, cx);

    // After a restart, the app opens with one empty tab and no history, and the text is there.
    click("undo", window, cx);
    wait_for_rows(&all, window, cx);
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_saved(&service, home, &["Not saved yet, more"]);
    restart.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), restart);
    wait_for_rows(&all, window, restart);
    wait_for("", [false, false], window, restart);
    click(row_work, window, restart);
    wait_for("Work", [false, false], window, restart);
    wait_until(window, restart, |window| {
        label(window, ("block", 0u32)).as_deref() == Some("One text")
    });
}
