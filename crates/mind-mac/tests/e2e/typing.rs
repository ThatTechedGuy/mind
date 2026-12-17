//! What: This file is responsible for testing typing in the text of a note, and its save.
//! Why: the user writes in each note. Each change must show at once, and must be in the
//! database within 1 s, also when the window closes before that.
//! How: it clicks after the end of a paragraph, types, and presses Backspace, also on an emoji
//! that is two characters. It reads the page, then waits 1 s and reads the database. Then it
//! types again and closes the window at once, and reads the database. A note that was edited 2
//! hours ago shows that in the bar, and shows "just now" after the first key. In a long note,
//! the frame after a key draws the other blocks on the screen from the last frame.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, Keystroke, TestAppContext, point, px,
    test::{ClickOptions, TestWindowExt as _},
};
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

#[gpui_kit::test]
fn a_failed_save_keeps_the_text_for_the_next_save(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = vec!["Milk".to_owned(), "Eggs".to_owned()];
    let id = block_on(service.add("Groceries", paragraphs)).unwrap();
    // The database refuses each change of text, as it does when the disk is full.
    let db = rusqlite::Connection::open(&paths.database).unwrap();
    db.execute_batch(
        "CREATE TRIGGER no_text BEFORE UPDATE OF text ON block \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // The save of the first paragraph fails, and an alert tells the user.
    cx.update_window(window, |_, window, cx| {
        window.click(("block", 0u32), cx);
        window.input(" and bread", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_secs(1));
    for _ in 0..200 {
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        cx.pending_prompt().unwrap().0,
        "Mind could not save the note"
    );
    cx.simulate_prompt_answer("OK");

    // The disk has space again. A change in the other paragraph saves both.
    db.execute_batch("DROP TRIGGER no_text;").unwrap();
    cx.update_window(window, |_, window, cx| {
        window.click(("block", 1u32), cx);
        window.input(" and ham", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_secs(1));
    for _ in 0..100 {
        cx.run_until_parked();
        if saved(&service, id)[1] == "Eggs and ham" {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved(&service, id), ["Milk and bread", "Eggs and ham"]);
}

#[gpui_kit::test]
fn a_click_below_the_text_puts_the_caret_at_the_end(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = vec!["Milk".to_owned(), "Eggs".to_owned()];
    block_on(service.add("Groceries", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });

    // The click is 8 px above the bottom of the space after the last paragraph, not on it.
    cx.update_window(window, |_, window, cx| {
        let space = window.find(("page-item", 2u64)).bounds().size;
        let below = point(space.width / 2., space.height - px(8.));
        window.click_with_options(
            ("page-item", 2u64),
            ClickOptions::new().with_offset(below),
            cx,
        );
        window.input("!", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("block", 1u32)).as_deref() == Some("Eggs!")
    });
}

#[gpui_kit::test]
fn the_bar_shows_when_the_note_was_last_edited_and_follows_typing(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Groceries", vec!["Milk".to_owned()])).unwrap();
    // The note was edited 2 hours ago.
    rusqlite::Connection::open(&paths.database)
        .unwrap()
        .execute(
            "UPDATE page SET edited_at = edited_at - 2 * 3600 * 1000",
            [],
        )
        .unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-edited").as_deref() == Some("Last edited 2h ago")
    });

    cx.update_window(window, |_, window, cx| {
        window.click(("block", 0u32), cx);
        window.input("!", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, "page-edited").as_deref() == Some("Last edited just now")
    });
}

/// One key in a long note draws again only the block that it changed. The other blocks on the
/// screen are drawn from the last frame, thus a key stays fast in a long note.
#[gpui_kit::test]
fn a_key_draws_again_only_its_block(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = (0..40).map(|line| format!("Line {line}")).collect();
    block_on(service.add("Long", paragraphs)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 3u32)).is_some()
    });
    let shown = cx
        .update_window(window, |_, window, cx| {
            window.click(("block", 3u32), cx);
            window.input("a", cx);
            (0u32..40)
                .filter(|block| window.try_find(("block", *block)).is_some())
                .count()
        })
        .unwrap();

    // The key goes in as on a real keyboard, and the frame that shows it is the next frame.
    cx.update_window(window, |_, window, cx| {
        window.reset_layout_stats();
        let mut key = Keystroke::parse("b").unwrap();
        key.key_char = Some("b".to_owned());
        window.dispatch_keystroke(key, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, _| {
        let stats = window.layout_stats();
        assert!(shown > 10, "only {shown} blocks are on the screen");
        assert!(
            stats.views_reused as usize >= shown - 1,
            "{} views drawn from the last frame, for {shown} blocks",
            stats.views_reused
        );
        assert!(label(window, ("block", 3u32)).is_some_and(|text| text.ends_with("ab")));
    })
    .unwrap();
}
