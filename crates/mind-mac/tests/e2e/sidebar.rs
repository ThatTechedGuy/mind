//! What: the tests of the sidebar: the list of notes, and the "Create page" row and the `+`
//! button, which each make a new note.
//! Why: the sidebar must show each note in the database, with its title as the user wrote it.
//! A new note must show in the list at once, and must still be there after the app closes.
//! How: each test puts notes in a temporary database and opens the app. The first reads the
//! rows. The second puts more notes in the database than the list can show, clicks each
//! button, and looks for the new row. Then it closes the app and reads the database.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, open_app};

#[gpui_kit::test]
fn shows_one_row_for_each_note(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    // An empty title and an emoji are the titles most likely to draw wrong.
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Shopping", "", "Café 🎉"] {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    drop(service);
    // The database answers from its own thread.
    cx.executor().allow_parking();

    let (window, _) = open_app(paths, cx);

    // The database answers on its own thread, in real time, thus the test waits in real time.
    let mut titles = Vec::new();
    for _ in 0..200 {
        cx.run_until_parked();
        titles = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                (0u32..4)
                    .map_while(|index| window.try_find(("page-row", index)))
                    .map(|row| row.label().unwrap_or_default().to_owned())
                    .collect::<Vec<_>>()
            })
            .unwrap();
        if !titles.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(titles, ["Shopping", "Untitled", "Café 🎉"]);
}

#[gpui_kit::test]
fn each_create_button_makes_an_untitled_note(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    // The 25 rows of the list do not fit in the window, thus the new row is below the bottom edge until the
    // list scrolls to it.
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for number in 1..=30 {
        block_on(service.add(&format!("Note {number}"), Vec::new())).unwrap();
    }
    // The database answers from its own thread.
    cx.executor().allow_parking();

    let (window, _) = open_app(paths, cx);
    // The list shows the 25 newest notes, thus each new note is in its last row.
    for button in ["create-page", "new-page"] {
        cx.update_window(window, |_, window, cx| window.click(button, cx))
            .unwrap();

        // The database answers on its own thread, in real time, thus the test waits in real
        // time. The list makes only the rows on the screen, thus the new row is found only
        // after the list scrolled to it.
        let mut new_row = None;
        for _ in 0..200 {
            cx.run_until_parked();
            new_row = cx
                .update_window(window, |_, window, cx| {
                    window.render_frame(cx);
                    window
                        .try_find(("page-row", 24u32))
                        .filter(|row| row.visible())
                        .map(|row| row.label().unwrap_or_default().to_owned())
                })
                .unwrap();
            if new_row.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            new_row.as_deref(),
            Some("Untitled"),
            "after a click on {button}"
        );
    }

    // The note is in the file, not only in the window.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(service.list()).unwrap();
    assert_eq!(pages.len(), 32);
    assert!(pages[30..].iter().all(|page| page.title().is_empty()));
}
