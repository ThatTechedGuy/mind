//! What: This file is responsible for testing the rows of the Library. The test checks the menu of
//! a note from a right-click and from the `…` button, the Last visited time column, the selection
//! of rows with their checkboxes, the commands of the selection bar, and the rows at the bottom of
//! a scrolled table.
//! Why: a row of the Library must have the same menu as the sidebar. The bulk commands must
//! change each selected note, and "Open in tabs" must open only the notes that no tab shows.
//! The rows must fill the table to its bottom edge at each scroll position, or rows there
//! flash while the user scrolls.
//! How: it puts 30 notes in a temporary database, opens the Library, and clicks, right-clicks,
//! and scrolls as the user does. Then it reads the rows, the tabs, and the sidebar.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ScrollDelta, TestAppContext, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    row_menu::{MOVE_TO_TRASH, OPEN_IN_NEW_TAB},
    support::{TempFolder, click, label, open_app, wait_until},
};

/// The place of "Add to favourites" in the menu of a note.
const ADD_TO_FAVOURITES: usize = 0;
/// The place of 🚀 in the icon picker.
const ROCKET: u32 = 67;

/// Returns the labels of the tabs of `window`.
fn tabs(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..8)
            .map_while(|index| label(window, ("tab", index)))
            .collect()
    })
    .unwrap()
}

/// Right-clicks row `row`, waits for the menu of its note, and clicks the item at `item`.
fn context_menu_item(row: u32, item: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.right_click(("library-row", row), cx);
    })
    .unwrap();
    // The menu opens after the click, in the next frame.
    wait_until(window, cx, |window| window.try_find("popup-menu").is_some());
    cx.update_window(window, |_, window, cx| {
        // The menu opens at the pointer, beside it, and never over it.
        let pointer = window.find(("library-row", row)).bounds().center();
        let menu = window.find("popup-menu").bounds();
        assert!(
            menu.top() >= pointer.y || menu.bottom() <= pointer.y,
            "the menu {menu:?} covers the pointer {pointer:?}"
        );
        window.within("popup-menu").click(item, cx);
    })
    .unwrap();
}

/// Returns whether the checkbox of row `row` is checked.
fn checked(window: AnyWindowHandle, row: u32, cx: &mut TestAppContext) -> Option<bool> {
    cx.update_window(window, |_, window, _| {
        window.find(("library-row-check", row as u64)).checked()
    })
    .unwrap()
}

#[gpui_kit::test]
fn library_rows_have_the_note_menu_and_bulk_commands(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for number in 1..=30 {
        block_on(service.add(&format!("Note {number}"), Vec::new())).unwrap();
    }
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click("open-library", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Note 30")
    });
    // No tab has shown a note yet.
    cx.update_window(window, |_, window, _| {
        assert_eq!(
            label(window, ("library-row-visited", 0u32)).as_deref(),
            Some("")
        );
    })
    .unwrap();

    // A right-click on a row opens the menu of the note, as in the sidebar.
    context_menu_item(0, OPEN_IN_NEW_TAB, window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Note 30")
    });
    assert_eq!(tabs(window, cx), ["Library", "Note 30"]);

    // Back in the Library, the note has a time of the last visit.
    click(("tab", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row-visited", 0u32)).as_deref() == Some("just now")
    });

    context_menu_item(1, ADD_TO_FAVOURITES, window, cx);
    wait_until(window, cx, |window| {
        label(window, ("favourite-row", 0u32)).as_deref() == Some("Note 29")
    });

    // The `…` button of a row opens the same menu.
    cx.update_window(window, |_, window, cx| {
        window.click(("library-row-menu", 2u64), cx);
        window.render_frame(cx);
        window.within("popup-menu").click(MOVE_TO_TRASH, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("library-row", 2u32)).as_deref() == Some("Note 27")
    });

    // A click on a checkbox selects its row and does not open the note. The bar of the
    // selection takes the place of the tabs.
    // The checkbox shows when the pointer is on its row. After the first one, all show.
    cx.update_window(window, |_, window, cx| {
        window.hover(("library-row", 0u32), cx);
        window.render_frame(cx);
        window.click(("library-row-check", 0u64), cx);
    })
    .unwrap();
    click(("library-row-check", 1u64), window, cx);
    click(("library-row-check", 2u64), window, cx);
    wait_until(window, cx, |window| {
        label(window, "library-selection-count").as_deref() == Some("3 selected")
            && window.try_find("library-tab-private").is_none()
    });
    assert_eq!(checked(window, 0, cx), Some(true));
    assert_eq!(checked(window, 3, cx), Some(false));
    assert_eq!(tabs(window, cx)[0], "Library");

    // "Open in tabs" opens only the notes that no tab shows, and the Library stays.
    click("library-open-in-tabs", window, cx);
    assert_eq!(
        tabs(window, cx),
        ["Library", "Note 29", "Note 27", "Note 30"]
    );
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("library-selection").is_some());
    })
    .unwrap();

    // One of the three is a favourite, thus the bar adds all of them.
    click("library-favourite", window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("favourite-row", 2u32)).is_some()
    });

    // "Edit icon" gives each selected note the icon from the picker.
    click("library-edit-icon", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .within("icon-picker")
            .click(("icon-choice", ROCKET as u64), cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        (0u32..3).all(|row| label(window, ("library-row-icon", row)).as_deref() == Some("🚀"))
            && label(window, ("library-row-icon", 3u32)).as_deref() == Some("")
            && window.try_find("icon-picker").is_none()
    });

    // "Move to trash" removes the rows, closes their tabs, and ends the selection.
    click("library-trash", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Note 26")
            && window.try_find("library-tab-private").is_some()
    });
    assert_eq!(tabs(window, cx), ["Library"]);

    // Undo brings the three back in one step, with their favourite and icon. Note 28 went to
    // the Trash in an earlier step, thus it stays there.
    click("undo", window, cx);
    wait_until(window, cx, |window| {
        let mut top: Vec<_> = (0u32..3)
            .filter_map(|row| label(window, ("library-row", row)))
            .collect();
        top.sort();
        top == ["Note 27", "Note 29", "Note 30"]
            && (0u32..3)
                .all(|row| label(window, ("library-row-icon", row)).as_deref() == Some("🚀"))
            && window.try_find(("favourite-row", 2u32)).is_some()
    });

    // The checkbox of the header selects all the rows, and a second click none.
    cx.update_window(window, |_, window, cx| {
        window.hover("library-header-title", cx);
        window.render_frame(cx);
        window.click("library-select-all", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, "library-selection-count").as_deref() == Some("29 selected")
    });
    click("library-select-all", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("library-selection").is_none()
    });

    // At each scroll position, the rows fill the table to its bottom edge.
    for _ in 0..6 {
        cx.update_window(window, |_, window, cx| {
            window.scroll(
                "library-body",
                ScrollDelta::Pixels(point(px(0.), px(-37.))),
                cx,
            );
            window.render_frame(cx);
            let bottom = window.find("library-body").bounds().bottom();
            let last = (0u32..29)
                .filter_map(|row| window.try_find(("library-row", row)))
                .map(|row| row.bounds().bottom())
                .chain(
                    window
                        .try_find("library-rows-end")
                        .map(|end| end.bounds().bottom()),
                )
                .fold(px(0.), |a, b| a.max(b));
            assert!(
                last >= bottom,
                "the last row ends at {last:?}, the table at {bottom:?}"
            );
        })
        .unwrap();
    }
}
