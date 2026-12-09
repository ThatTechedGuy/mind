//! What: the test of typing in the text of a note, and of its save.
//! Why: the user writes in each note. Each change must show at once, and must be in the
//! database within 1 s, also when the window closes before that.
//! How: it clicks after the end of a paragraph, types, and presses Backspace, also on an emoji
//! that is two characters. It reads the page, then waits 1 s and reads the database. Then it
//! types again and closes the window at once, and reads the database.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PageId, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

/// The text of each block of the note `id` in the database.
fn saved(service: &PagesService, id: PageId) -> Vec<String> {
    let (_, document) = block_on(service.open(id)).unwrap();
    let blocks = document.blocks().iter();
    blocks.map(|block| block.text().to_owned()).collect()
}

#[gpui_kit::test]
fn typed_text_shows_and_is_saved_within_a_second(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = vec!["Milk".to_owned(), "Eggs".to_owned()];
    let id = block_on(service.add("Groceries", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // A click in the middle of the line, after the end of "Milk", puts the caret at its end.
    // An emoji with a skin tone is two characters, but Backspace removes it as one.
    cx.update_window(window, |_, window, cx| {
        window.click(("block", 0u32), cx);
        window.input(" and breax", cx);
        window.press("backspace", cx);
        window.input("d👍🏽", cx);
        window.press("backspace", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("block", 0u32)).as_deref() == Some("Milk and bread")
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("block", 1u32)).as_deref(), Some("Eggs"));
    })
    .unwrap();

    // The save starts 300 ms after the first change. The timers of the app use the clock of
    // the test, and the database uses real time.
    cx.executor().advance_clock(Duration::from_secs(1));
    wait_for_save(&service, id, "Milk and bread", cx);

    // A change that waits for its save is saved when the window closes.
    cx.update_window(window, |_, window, cx| {
        window.input("!", cx);
        window.remove_window();
    })
    .unwrap();
    wait_for_save(&service, id, "Milk and bread!", cx);
    assert_eq!(saved(&service, id), ["Milk and bread!", "Eggs"]);
}

/// Waits in real time, up to 1 s, until the database has `text` in the first block of `id`.
fn wait_for_save(service: &PagesService, id: PageId, text: &str, cx: &mut TestAppContext) {
    for _ in 0..100 {
        cx.run_until_parked();
        if saved(service, id)[0] == text {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have {text:?}");
}
