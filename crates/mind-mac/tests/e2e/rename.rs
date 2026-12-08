//! What: the test of a rename: from the big title on the page, from "Rename" in the menu of
//! the row in the sidebar, and with ⌘⇧R.
//! Why: the new title must show in each place at once: the sidebar row, the tab, the bar, and
//! the title on the page. It must still be there after the app closes.
//! How: it opens a note, types at the end of the title on the page, then double-clicks the
//! row, clicks "Rename", and types a new title. Then it presses ⌘⇧R and types again, ends
//! with Enter, and tries Esc, which puts back the earlier title. After each, it reads all four
//! places. Then it closes the app and reads the database.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Store, notes};

use crate::common::{TempFolder, click, label, open_app, wait_until};

/// Waits until the sidebar row, the tab, the bar, and the page all show `title`.
fn wait_for_title(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        [
            label(window, ("page-row", 0u32)),
            label(window, ("tab", 0u32)),
            label(window, "header-title"),
            label(window, "page-title"),
        ]
        .iter()
        .all(|shown| shown.as_deref() == Some(title))
    });
}

#[gpui_kit::test]
fn a_new_title_shows_everywhere_and_stays(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let store = Store::open(&paths.database).unwrap();
    block_on(notes::add(&store, "Plans", vec!["Text.".to_owned()])).unwrap();
    // The store answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_for_title("Plans", window, cx);

    // A click on the big title, to the right of the text, puts the caret at its end.
    cx.update_window(window, |_, window, cx| {
        window.click("page-title", cx);
        window.input(" for May", cx);
    })
    .unwrap();
    wait_for_title("Plans for May", window, cx);

    // A double-click on the row opens its menu. "Rename" puts an input in the row with all
    // the title selected, thus typing replaces it.
    cx.update_window(window, |_, window, cx| {
        window.double_click(("page-row", 0u32), cx)
    })
    .unwrap();
    // The menu takes the focus after the frame that opens it, as on the Mac.
    wait_until(window, cx, |window| window.try_find("popup-menu").is_some());
    cx.update_window(window, |_, window, cx| {
        // Item 3 is "Rename": items 0 to 2 are "Add to favourites", a line, and "Duplicate".
        window.within("popup-menu").click(3usize, cx);
        window.render_frame(cx);
        window.input("Trip", cx);
    })
    .unwrap();
    wait_for_title("Trip", window, cx);

    // An empty title shows "Untitled" in the sidebar, the tab, and the bar.
    cx.update_window(window, |_, window, cx| {
        for _ in 0.."Trip".len() {
            window.press("backspace", cx);
        }
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("page-row", 0u32)).as_deref() == Some("Untitled")
            && label(window, ("tab", 0u32)).as_deref() == Some("Untitled")
            && label(window, "header-title").as_deref() == Some("Untitled")
            // The page shows "Untitled" as a pale placeholder. Its label is the title itself.
            && label(window, "page-title").as_deref() == Some("")
    });
    cx.update_window(window, |_, window, cx| window.input("Trip", cx))
        .unwrap();
    wait_for_title("Trip", window, cx);

    // A click on the page closes the input in the row. Then ⌘⇧R opens it again, with all the
    // title selected.
    cx.update_window(window, |_, window, cx| {
        window.click("page-title", cx);
        window.press("cmd-shift-r", cx);
        window.input("Trip to Kyoto", cx);
    })
    .unwrap();
    wait_for_title("Trip to Kyoto", window, cx);

    // Enter ends the rename: more keys do not go to the title.
    cx.update_window(window, |_, window, cx| {
        window.press("enter", cx);
        window.input(" more", cx);
    })
    .unwrap();
    cx.run_until_parked();
    wait_for_title("Trip to Kyoto", window, cx);

    // Esc ends the rename and puts back the title from before it, in each place.
    cx.update_window(window, |_, window, cx| {
        window.press("cmd-shift-r", cx);
        window.input("Oops", cx);
    })
    .unwrap();
    wait_for_title("Oops", window, cx);
    cx.update_window(window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    wait_for_title("Trip to Kyoto", window, cx);

    // The title is in the file, thus it is there after a restart.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(notes::list(&store)).unwrap();
    let titles: Vec<_> = pages.iter().map(|page| page.title()).collect();
    assert_eq!(titles, ["Trip to Kyoto"]);
}
