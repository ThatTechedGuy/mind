//! What: the tests of the sidebar: the list of notes, the "Create page" row and the `+`
//! button, which each make a new note, and the button and the edge that hide and resize it.
//! Why: the sidebar must show each note in the database, with its title as the user wrote it.
//! A new note must show in the list at once, and must still be there after the app closes. The
//! user must be able to hide the sidebar, and to make it wider, and the tabs must move with it.
//! How: each test puts notes in a temporary database and opens the app. The first reads the
//! rows. The second puts more notes in the database than the list can show, clicks each
//! button, and looks for the new row. Then it closes the app and reads the database. The third
//! drags the edge of the sidebar and clicks the sidebar button, and measures the sidebar and the
//! first tab.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, Pixels, TestAppContext, Window, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, open_app};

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
    // The list shows the 25 newest notes, thus each new note is in its last row, and the
    // note before it moves up one row. The test waits until each click has its own row,
    // because after the second click, the last row already shows the first new note.
    for (clicks, button) in ["create-page", "new-page"].into_iter().enumerate() {
        cx.update_window(window, |_, window, cx| window.click(button, cx))
            .unwrap();

        // The database answers on its own thread, in real time, thus the test waits in real
        // time. The list makes only the rows on the screen, thus the new row is found only
        // after the list scrolled to it.
        let new_rows = 24 - clicks as u32..25;
        let mut shown = false;
        for _ in 0..200 {
            cx.run_until_parked();
            shown = cx
                .update_window(window, |_, window, cx| {
                    window.render_frame(cx);
                    new_rows.clone().all(|row| {
                        window
                            .try_find(("page-row", row))
                            .is_some_and(|row| row.visible() && row.label() == Some("Untitled"))
                    })
                })
                .unwrap();
            if shown {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(shown, "after a click on {button}");
    }

    // The note is in the file, not only in the window.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(service.list()).unwrap();
    assert_eq!(pages.len(), 32);
    assert!(pages[30..].iter().all(|page| page.title().is_empty()));
}

#[gpui_kit::test]
fn the_sidebar_hides_and_its_edge_changes_its_width(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    // The width of the sidebar, or `None` when it is hidden, and the left edge of the first tab.
    let layout = |window: &mut Window| {
        let sidebar = window
            .try_find("sidebar")
            .map(|sidebar| sidebar.bounds().size.width);
        (sidebar, window.find(("tab", 0u32)).bounds().left())
    };
    // Drags the edge of the sidebar from its middle to `x`, and returns the layout after it.
    let drag_edge = |x: Pixels, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let edge = window.find("sidebar-edge").bounds().center();
            window.drag(edge, point(x, edge.y), cx);
            window.render_frame(cx);
            layout(window)
        })
        .unwrap()
    };

    // The sidebar opens 240 px wide, and the tabs start at its edge. The edge stays under the
    // pointer, between 240 px and 480 px.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(layout(window), (Some(px(240.)), px(240.)));
    })
    .unwrap();
    assert_eq!(drag_edge(px(321.), cx), (Some(px(321.)), px(321.)));
    assert_eq!(drag_edge(px(900.), cx), (Some(px(480.)), px(480.)));
    assert_eq!(drag_edge(px(100.), cx), (Some(px(240.)), px(240.)));
    assert_eq!(drag_edge(px(400.), cx), (Some(px(400.)), px(400.)));

    // The button hides the sidebar. The tabs then start after the window buttons and the
    // sidebar button, and do not go under them.
    click("toggle-sidebar", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(layout(window), (None, px(108.)));
        assert!(window.try_find("sidebar-edge").is_none());
    })
    .unwrap();

    // The button shows the sidebar again, with the width from before.
    click("toggle-sidebar", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(layout(window), (Some(px(400.)), px(400.)));
    })
    .unwrap();
}
