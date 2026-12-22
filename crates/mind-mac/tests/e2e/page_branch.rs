//! What: This file is responsible for testing a page together with the pages inside it. The test
//! checks "Move to trash" and Undo of the whole branch, a selection in the Library that has a page
//! and a page inside it, and "Duplicate" of a page with pages inside.
//! Why: the user moves one page to the Trash, and all the pages inside it go. Undo must bring back
//! each of them at its exact place, with the text that was not saved yet. A page that was in the
//! Trash before must stay there.
//! How: it shows pages of one branch in a tab, a hidden tab, the side peek, and a second window. It
//! types in one of them, and moves the top page to the Trash before the text is saved. It compares
//! the rows of the database before the step and after Undo, and opens the app again at the end.

use std::path::Path;

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::{
    page_tree::{click_in_row, wait_for_rows},
    row_menu::{
        DUPLICATE, MOVE_TO_TRASH, OPEN_IN_NEW_TAB, OPEN_IN_NEW_WINDOW, OPEN_IN_SIDE_PEEK, menu_item,
    },
    support::{TempFolder, click, label, open_app, type_keys, wait_for_saved, wait_until},
};

/// The title of a page, the title of its parent, its order key, its order key in the favourites,
/// and whether it is in the Trash.
type Row = (String, Option<String>, String, Option<String>, bool);

/// The rows of all the pages in the database, also of the pages in the Trash.
fn rows(database: &Path) -> Vec<Row> {
    rusqlite::Connection::open(database)
        .unwrap()
        .prepare(
            "SELECT title, (SELECT title FROM page AS parent WHERE parent.id = page.parent_id), \
             tree_key, favourite_key, trashed_at IS NOT NULL FROM page ORDER BY id",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Waits until the tabs of `window` are exactly `titles`.
fn wait_for_tabs(titles: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        let tabs: Vec<_> = (0u32..)
            .map_while(|index| label(window, ("tab", index)))
            .collect();
        tabs == titles
    });
}

/// Waits until the Undo bar of `window` shows `message`.
fn wait_for_toast(message: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, "undo-toast").as_deref() == Some(message)
    });
}

#[gpui_kit::test]
fn a_branch_goes_to_the_trash_and_comes_back_whole(
    cx: &mut TestAppContext,
    restart: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let make = |title: &str, parent| {
        let id = block_on(service.create(parent)).unwrap().id();
        block_on(service.rename(id, title)).unwrap();
        id
    };
    let home = make("Home", None);
    let garden = make("Garden", Some(home));
    let seeds = make("Seeds", Some(garden));
    make("Shelf", Some(seeds));
    // Old went to the Trash in an earlier step, from its place between Garden and Tools.
    let old = make("Old", Some(home));
    make("Tools", Some(home));
    make("Work", None);
    block_on(service.set_favourites(vec![seeds], true)).unwrap();
    block_on(service.trash(vec![old])).unwrap();
    let first = rows(&paths.database);

    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    wait_for_rows(&[("Home", 0), ("Work", 0)], window, cx);
    for row in 0..3 {
        click_in_row("page-row-chevron", row, window, cx);
    }
    let all = [
        ("Home", 0),
        ("Garden", 1),
        ("Seeds", 2),
        ("Shelf", 3),
        ("Tools", 1),
        ("Work", 0),
    ];
    wait_for_rows(&all, window, cx);

    // Shelf shows in a second window, Work and Tools in tabs, Garden in the side peek, and Seeds in
    // the active tab.
    menu_item(3, OPEN_IN_NEW_WINDOW, window, cx);
    cx.run_until_parked();
    let second = cx.windows().into_iter().find(|other| *other != window);
    let second = second.expect("a second window");
    wait_for_tabs(&["Shelf"], second, cx);
    click(("page-row", 5u32), window, cx);
    menu_item(4, OPEN_IN_NEW_TAB, window, cx);
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    menu_item(2, OPEN_IN_NEW_TAB, window, cx);
    wait_for_tabs(&["Work", "Tools", "Seeds"], window, cx);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_some()
            && window.try_find("page-content").is_some()
            && window
                .within("page-content")
                .try_find(("block", 0u32))
                .is_some()
    });

    // The clock of the test stands still, thus the text is not saved when the page goes.
    cx.update_window(window, |_, window, cx| {
        window.within("page-content").click(("block", 0u32), cx);
    })
    .unwrap();
    type_keys(&[], "Not saved yet", window, cx);
    let (_, saved) = block_on(service.open(seeds)).unwrap();
    assert_eq!(saved.blocks()[0].text(), "");

    // Home goes with the four pages inside it. Each view of one of them closes.
    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("Work", 0)], window, cx);
    wait_for_toast("Moved 5 pages to the Trash", window, cx);
    wait_for_tabs(&["Work"], window, cx);
    wait_for_tabs(&["New tab"], second, cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("side-peek").is_none());
        assert!(window.try_find(("favourite-row", 0u32)).is_none());
    })
    .unwrap();

    // Undo brings back the five pages at their places, and Old stays in the Trash.
    click("undo", window, cx);
    wait_for_rows(&all, window, cx);
    wait_until(window, cx, |window| {
        label(window, ("favourite-row", 0u32)).as_deref() == Some("Seeds")
    });
    assert_eq!(rows(&paths.database), first);
    wait_for_saved(&service, seeds, &["Not saved yet"]);
    click(("page-row", 2u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, ("block", 0u32)).as_deref() == Some("Not saved yet")
    });

    // The selection has Garden and Seeds, which is inside it. Shelf goes with them.
    click("open-library", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("library-row", 5u32)).is_some()
    });
    for title in ["Seeds", "Garden"] {
        cx.update_window(window, |_, window, cx| {
            let row = (0u32..6)
                .find(|&row| label(window, ("library-row", row)).as_deref() == Some(title))
                .expect("the row of the page");
            window.hover(("library-row", row), cx);
            window.render_frame(cx);
            window.click(("library-row-check", row as u64), cx);
        })
        .unwrap();
    }
    click("library-trash", window, cx);
    wait_for_rows(&[("Home", 0), ("Tools", 1), ("Work", 0)], window, cx);
    wait_for_toast("Moved 3 pages to the Trash", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("library-row", 2u32)).is_some()
            && window.try_find(("library-row", 3u32)).is_none()
    });
    click("undo", window, cx);
    wait_for_rows(&all, window, cx);
    assert_eq!(rows(&paths.database), first);

    // A copy goes next to its page, inside the same parent, and has no pages inside. It has the
    // same maker as the page.
    menu_item(1, DUPLICATE, window, cx);
    let copied = [
        ("Home", 0),
        ("Garden", 1),
        ("Seeds", 2),
        ("Shelf", 3),
        ("Garden (1)", 1),
        ("Tools", 1),
        ("Work", 0),
    ];
    wait_for_rows(&copied, window, cx);
    let makers: i64 = rusqlite::Connection::open(&paths.database)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM page WHERE created_by = (SELECT id FROM person WHERE me = 1)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(makers, 8);

    // The tree is the same after a restart.
    for window in [window, second] {
        cx.update_window(window, |_, window, _| window.remove_window())
            .unwrap();
    }
    cx.run_until_parked();
    restart.executor().allow_parking();
    let (window, _) = open_app(paths, restart);
    wait_for_rows(&copied, window, restart);
}
