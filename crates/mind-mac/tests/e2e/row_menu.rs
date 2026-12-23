//! What: This file is responsible for testing the menu of a note in the sidebar. The test checks
//! the time of the last change and the length of the text at its bottom, "Duplicate", "Open in new
//! tab", "Move to trash", and "Open in new window".
//! Why: a note that goes to the Trash must close its tabs in each window. A note in a second
//! window must show a rename from the first window at once. A copy must have all the text of
//! the note, and must still be there after the app closes.
//! How: it puts notes in a temporary database, opens the menu from the `…` button of a row as
//! the user does, and clicks each item. Then it reads the tabs, the rows, and the pages of the
//! windows, and the database.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

/// The items of the menu, by their place in it. Places 1, 6, and 10 are the lines between the
/// groups.
pub const ADD_INSIDE: usize = 2;
pub const DUPLICATE: usize = 3;
pub const RENAME: usize = 4;
pub const MOVE_TO_TRASH: usize = 5;
pub const OPEN_IN_NEW_TAB: usize = 7;
pub const OPEN_IN_NEW_WINDOW: usize = 8;
pub const OPEN_IN_SIDE_PEEK: usize = 9;
pub const PAGE_HISTORY: usize = 11;

/// Opens the menu of row `row` with its `…` button, and clicks the item at `item`.
pub fn menu_item(row: u32, item: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.click(("row-menu", row), cx);
        window.render_frame(cx);
        window.within("popup-menu").click(item, cx);
    })
    .unwrap();
}

/// Returns the labels of the tabs of `window`.
fn tabs(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..4)
            .map_while(|index| label(window, ("tab", index)))
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_row_menu_opens_and_trashes_notes(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    // Two paragraphs: the counts add the words and the characters of each.
    let text = vec!["Hello world".to_owned(), "Ça va 👋🏽".to_owned()];
    block_on(service.add("Alpha", text)).unwrap();
    block_on(service.add("Beta", Vec::new())).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });

    // The bottom of the menu shows when the note was changed, and the length of its text.
    // "👋🏽" is one emoji of two characters: a hand and a skin tone.
    click(("row-menu", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "menu-length").as_deref() == Some("5 words, 19 characters")
    });
    cx.update_window(window, |_, window, _| {
        let edited = label(window, "menu-edited").unwrap_or_default();
        assert!(edited.ends_with('M'), "the time of the change: {edited:?}");
    })
    .unwrap();
    // A second click on the `…` button closes the menu.
    click(("row-menu", 0u32), window, cx);
    wait_until(window, cx, |window| window.try_find("popup-menu").is_none());

    // "Open in new tab" adds a tab for the note, and keeps the tab of the other note.
    menu_item(1, OPEN_IN_NEW_TAB, window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Beta")
    });
    assert_eq!(tabs(window, cx), ["Alpha", "Beta"]);

    // "Move to trash" removes the row and closes the tab of the note.
    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 0u32)).as_deref() == Some("Beta")
            && window.try_find(("page-row", 1u32)).is_none()
    });
    assert_eq!(tabs(window, cx), ["Beta"]);

    // "Open in new window" opens a second window that shows the note.
    menu_item(0, OPEN_IN_NEW_WINDOW, window, cx);
    cx.run_until_parked();
    let second = cx
        .windows()
        .into_iter()
        .find(|other| *other != window)
        .expect("a second window");
    wait_until(second, cx, |window| {
        label(window, "page-title").as_deref() == Some("Beta")
    });

    // A rename in the first window shows in the second window at once.
    cx.update_window(window, |_, window, cx| {
        window.click("page-title", cx);
        window.input(" two", cx);
    })
    .unwrap();
    wait_until(second, cx, |window| {
        label(window, ("page-row", 0u32)).as_deref() == Some("Beta two")
            && label(window, ("tab", 0u32)).as_deref() == Some("Beta two")
            && label(window, "header-title").as_deref() == Some("Beta two")
            && label(window, "page-title").as_deref() == Some("Beta two")
    });

    // "Move to trash" in the second window closes the tab of the note in both windows.
    menu_item(0, MOVE_TO_TRASH, second, cx);
    for each in [window, second] {
        wait_until(each, cx, |window| {
            label(window, ("tab", 0u32)).as_deref() == Some("New tab")
                && window.try_find(("page-row", 0u32)).is_none()
        });
    }
}

#[gpui_kit::test]
fn duplicate_copies_a_note_next_to_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let paragraphs = ["First line.", "Second line."].map(str::to_owned).to_vec();
    let original = block_on(service.add("Plans", paragraphs)).unwrap();
    block_on(service.add("Other", Vec::new())).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Plans")
    });

    // The row of the copy comes after the row of the note, and before "Other". It does not open.
    menu_item(0, DUPLICATE, window, cx);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 1u32)).as_deref() == Some("Plans (1)")
            && label(window, ("page-row", 2u32)).as_deref() == Some("Other")
    });
    assert_eq!(tabs(window, cx), ["Plans"]);

    // The copy has the text of the note, in the same order.
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Plans (1)")
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(
            label(window, ("block", 0u32)).as_deref(),
            Some("First line.")
        );
        assert_eq!(
            label(window, ("block", 1u32)).as_deref(),
            Some("Second line.")
        );
        assert!(window.try_find(("block", 2u32)).is_none());
    })
    .unwrap();

    // The copy is in the file. Its blocks have new ids, thus a change to one note does not
    // change the other.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(service.list()).unwrap();
    let titles: Vec<_> = pages.iter().map(|page| page.title()).collect();
    assert_eq!(titles, ["Plans", "Other", "Plans (1)"]);
    let (_, source) = block_on(service.open(original)).unwrap();
    let (_, copy) = block_on(service.open(pages[2].id())).unwrap();
    let texts: Vec<_> = copy.blocks().iter().map(|block| block.text()).collect();
    assert_eq!(texts, ["First line.", "Second line."]);
    for (old, new) in source.blocks().iter().zip(copy.blocks()) {
        assert_ne!(old.id(), new.id());
    }
}
