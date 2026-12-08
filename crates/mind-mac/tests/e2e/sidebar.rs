//! What: the test of the list of notes in the sidebar.
//! Why: the sidebar must show each note in the database, with its title as the user wrote it.
//! How: it puts three notes in a temporary database, opens the app, and reads the rows.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Store, notes};

use crate::common::{TempFolder, open_app};

#[gpui_kit::test]
fn shows_one_row_for_each_note(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    // An empty title and an emoji are the titles most likely to draw wrong.
    let store = Store::open(&paths.database).unwrap();
    for title in ["Shopping", "", "Café 🎉"] {
        block_on(notes::add(&store, title, Vec::new())).unwrap();
    }
    drop(store);
    // The store answers from its own thread.
    cx.executor().allow_parking();

    let (window, _) = open_app(paths, cx);

    // The store answers on its own thread, in real time, thus the test waits in real time.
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
