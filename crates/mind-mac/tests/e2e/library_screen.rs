//! What: This file is responsible for testing the sidebar limit, "View all", and the Library
//! screen.
//! Why: with many notes, the sidebar shows only the 25 newest. "View all" must open the Library
//! in the tab with all the notes. A row and the "Create page" button must open a note.
//! How: it puts 30 notes in a temporary database, reads the rows, scrolls to "View all" and
//! clicks it, and later the "Library" row. In the Library, it clicks the tabs and a row,
//! searches, sorts with the Title header, and clicks "Create page", as the user does.
//! Then it reads the tab, the page, and the database.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, ScrollDelta, TestAppContext, point, px, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

#[gpui_kit::test]
fn view_all_opens_the_library_and_it_creates_a_page(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for number in 1..=30 {
        block_on(service.add(&format!("Note {number}"), Vec::new())).unwrap();
    }
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);

    // The list starts at the 25th newest note, "Note 6".
    wait_until(window, cx, |window| {
        label(window, ("page-row", 0u32)).as_deref() == Some("Note 6")
    });

    // At the end of the list, the newest note, then "View all", and no more rows.
    cx.update_window(window, |_, window, cx| {
        window.scroll(
            ("page-row", 0u32),
            ScrollDelta::Pixels(point(px(0.), px(-5000.))),
            cx,
        );
    })
    .unwrap();
    wait_until(window, cx, |window| window.try_find("view-all").is_some());
    cx.update_window(window, |_, window, _| {
        assert_eq!(
            label(window, ("page-row", 24u32)).as_deref(),
            Some("Note 30")
        );
        assert!(window.try_find(("page-row", 25u32)).is_none());
    })
    .unwrap();

    // "View all" shows the Library in the active tab, with all the notes, the last edited
    // first.
    click("view-all", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("tab", 0u32)).as_deref() == Some("Library")
            && label(window, ("library-row", 0u32)).as_deref() == Some("Note 30")
            && label(window, ("library-row", 1u32)).as_deref() == Some("Note 29")
    });
    // The Library tab shows the Library icon. A note tab shows no icon.
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find(("tab-icon", 0u32)).is_some());
    })
    .unwrap();

    // No note is a favourite, thus the Favorites tab has no rows.
    click("library-tab-favorites", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("library-row", 0u32)).is_none()
            && window.try_find("library-empty").is_some()
    });

    // A click on a row of Private opens its note in place of the Library.
    click("library-tab-private", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 1u32)).as_deref() == Some("Note 29")
    });
    click(("library-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, ("tab", 0u32)).as_deref() == Some("Note 29")
            && label(window, "page-title").as_deref() == Some("Note 29")
    });
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find(("tab-icon", 0u32)).is_none());
    })
    .unwrap();

    // The "Library" row under "Create page" also shows the Library in the same tab. Recents
    // has the note that opened.
    click("open-library", window, cx);
    click("library-tab-recents", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("tab", 0u32)).as_deref() == Some("Library")
            && label(window, ("library-row", 0u32)).as_deref() == Some("Note 29")
            && window.try_find(("library-row", 1u32)).is_none()
    });

    // In Private, the search puts the best match first: "Note 7", not "Note 27".
    click("library-tab-private", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.click("library-search", cx);
        window.input("Note 7", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Note 7")
    });

    // A click on the Title header sorts the matches A to Z, and a second click Z to A.
    // The numbers in a title compare as numbers: "Note 7" comes before "Note 17".
    click("library-header-title", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Note 7")
            && label(window, ("library-row", 1u32)).as_deref() == Some("Note 17")
            && label(window, ("library-row", 2u32)).as_deref() == Some("Note 27")
    });
    click("library-header-title", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Note 27")
            && label(window, ("library-row", 1u32)).as_deref() == Some("Note 17")
            && label(window, ("library-row", 2u32)).as_deref() == Some("Note 7")
    });

    // "Create page" makes a note and opens it in the same tab.
    click("library-create-page", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("tab", 0u32)).as_deref() == Some("Untitled")
            && label(window, "page-title").as_deref() == Some("")
    });
    assert!(
        cx.update_window(window, |_, window, _| window.try_find(("tab", 1u32)))
            .unwrap()
            .is_none()
    );

    // The note is in the file.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(service.list()).unwrap();
    assert_eq!(pages.len(), 31);
    assert_eq!(pages[30].title(), "");
}
