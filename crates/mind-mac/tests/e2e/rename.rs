//! What: the test of a rename: from the big title on the page, from a double-click on the row
//! in the sidebar, and with ⌘⇧R.
//! Why: the new title must show in each place at once: the sidebar row, the tab, the bar, and
//! the title on the page. It must still be there after the app closes.
//! How: it opens a note, types at the end of the title on the page, then double-clicks the
//! row and types a new title. Then it presses ⌘⇧R and types again, ends
//! with Enter, and tries Esc, which puts back the earlier title. After each, it reads all four
//! places. Then it closes the app and reads the database. A last test makes the database
//! refuse the title, and checks that the user sees an alert and the saved title.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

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
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Plans", vec!["Text.".to_owned()])).unwrap();
    // The database answers from its own thread.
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

    // A double-click on the row puts an input in the row with all the title selected, thus
    // typing replaces it. It opens no menu.
    cx.update_window(window, |_, window, cx| {
        window.double_click(("page-row", 0u32), cx);
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_none());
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
    let pages = block_on(service.list()).unwrap();
    let titles: Vec<_> = pages.iter().map(|page| page.title()).collect();
    assert_eq!(titles, ["Trip to Kyoto"]);
}

#[gpui_kit::test]
fn a_title_that_is_not_saved_shows_an_alert_and_goes_back(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Plans", vec!["Text.".to_owned()])).unwrap();
    // The database refuses each new title, as it does when the disk is full.
    rusqlite::Connection::open(&paths.database)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_titles BEFORE UPDATE OF title ON page \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_for_title("Plans", window, cx);

    // Each key is one save that fails, but the user sees one alert.
    cx.update_window(window, |_, window, cx| {
        window.click("page-title", cx);
        window.input(" for May", cx);
    })
    .unwrap();
    for _ in 0..200 {
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Mind could not save the title");
    assert!(detail.contains("disk is full"), "the detail is: {detail}");
    cx.simulate_prompt_answer("OK");
    assert!(!cx.has_pending_prompt());

    // All the places show the title that the database has.
    wait_for_title("Plans", window, cx);
}
