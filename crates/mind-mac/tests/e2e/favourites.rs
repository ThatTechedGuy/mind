//! What: This file is responsible for testing the favourites. One test checks "Add to favourites"
//! and "Remove from favourites" in the menu of a note, and the "Favourites" section of the sidebar.
//! The other test opens a favourite and drags the favourites to a new order.
//! Why: a favourite must show in its own section, in the order that the user gave it, and must stay
//! after the app closes. A page can have two rows, and what the user does to one row must not
//! change the other one.
//! How: the first test puts two notes in a temporary database, opens the menu from the `…` button of
//! a row as the user does, and clicks the first item. It reads the rows of the section after each
//! change. Then it closes the app and reads the database. The second test makes favourites with
//! pages inside them. It uses the chevron, the `+` button, and the mouse as the user does, and reads
//! the rows of the two sections. Then it opens the app again on the same files.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, TestAppContext, Window, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    page_drag::{Part, Shown, drag_row, line},
    page_tree::{hover_and_click, wait_for_rows, wait_for_section},
    support::{TempFolder, click, label, open_app, wait_for_pages, wait_until},
};

/// Opens the menu with the `…` button `button`, and clicks its first item: "Add to favourites"
/// or "Remove from favourites".
fn toggle_favourite(
    button: impl Into<ElementId>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| {
        window.click(button, cx);
        window.render_frame(cx);
        window.within("popup-menu").click(0usize, cx);
    })
    .unwrap();
}

/// True when the "Favourites" section shows exactly the rows `titles`, in this order.
fn favourites_are(window: &Window, titles: &[&str]) -> bool {
    let shown: Vec<_> = (0u32..=titles.len() as u32)
        .map_while(|index| label(window, ("favourite-row", index)))
        .collect();
    window.try_find("favourites").is_some() == !titles.is_empty() && shown == titles
}

#[gpui_kit::test]
fn favourites_show_in_their_section_and_stay(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Alpha", "Beta"] {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    // With no favourites, the section does not show.
    wait_until(window, cx, |window| favourites_are(window, &[]));

    // "Add to favourites" adds a row to the section. The note stays in the private list.
    toggle_favourite(("row-menu", 1u32), window, cx);
    wait_until(window, cx, |window| {
        favourites_are(window, &["Beta"])
            && label(window, ("page-row", 1u32)).as_deref() == Some("Beta")
    });
    // The favourites are in the order that the user added them.
    toggle_favourite(("row-menu", 0u32), window, cx);
    wait_until(window, cx, |window| {
        favourites_are(window, &["Beta", "Alpha"])
    });

    // A click on a favourite opens the note.
    click(("favourite-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Alpha")
    });

    // "Remove from favourites" in the menu of a favourite removes its row. When the last
    // favourite goes, the section goes.
    toggle_favourite(("favourite-row-menu", 0u32), window, cx);
    wait_until(window, cx, |window| favourites_are(window, &["Alpha"]));
    toggle_favourite(("favourite-row-menu", 0u32), window, cx);
    wait_until(window, cx, |window| {
        favourites_are(window, &[]) && label(window, ("page-row", 0u32)).as_deref() == Some("Alpha")
    });

    // A favourite is in the file, thus it is there after a restart.
    toggle_favourite(("row-menu", 1u32), window, cx);
    wait_until(window, cx, |window| favourites_are(window, &["Beta"]));
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_pages(&service, |pages| {
        let favourites = pages
            .iter()
            .map(|page| (page.title(), page.favourite().is_some()));
        favourites.eq([("Alpha", false), ("Beta", true)])
    });
}

/// Waits until the "Favourites" section shows exactly `rows`: the title of each row and its depth.
fn wait_for_favourites(rows: &[(&str, usize)], window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_for_section("favourite-row", "favourite-row-icon", rows, window, cx);
}

#[gpui_kit::test]
fn a_favourite_opens_and_a_drag_changes_the_order(
    cx: &mut TestAppContext,
    restart: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    let service = PagesService::new(&Database::open(&folder.paths().database).unwrap());
    let [a, b, c] = ["A", "B", "C"].map(|title| {
        let page = block_on(service.add(title, Vec::new())).unwrap();
        for number in ["1", "2"] {
            let inside = block_on(service.create(Some(page))).unwrap().id();
            block_on(service.rename(inside, &format!("{title}{number}"))).unwrap();
        }
        page
    });
    let a1 = block_on(service.tree()).unwrap().children(Some(a))[0];
    // A1 is a favourite and is also inside a favourite, thus it can have two rows in the section.
    block_on(service.set_favourites(vec![a, b, c, a1], true)).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_favourites(&[("A", 0), ("B", 0), ("C", 0), ("A1", 0)], window, cx);

    // The chevron opens A in this section only.
    let closed = [("A", 0), ("B", 0), ("C", 0)];
    let favourite = |row: u32| ("favourite-row", row);
    hover_and_click(favourite(0), ("favourite-row-chevron", 0), window, cx);
    let open = [
        ("A", 0),
        ("A1", 1),
        ("A2", 1),
        ("B", 0),
        ("C", 0),
        ("A1", 0),
    ];
    wait_for_favourites(&open, window, cx);
    wait_for_rows(&closed, window, cx);

    // The bottom half of the branch of A is the place after A and the pages inside it, and the top
    // half is the place before A. Undo puts C back.
    let shown = drag_row(favourite(4), favourite(2), Part::Middle, window, cx);
    assert_eq!(shown, line(0));
    let after_a = [
        ("A", 0),
        ("A1", 1),
        ("A2", 1),
        ("C", 0),
        ("B", 0),
        ("A1", 0),
    ];
    wait_for_favourites(&after_a, window, cx);
    click("undo", window, cx);
    wait_for_favourites(&open, window, cx);
    let shown = drag_row(favourite(4), favourite(1), Part::Top, window, cx);
    assert_eq!(shown, line(0));
    let first = [
        ("C", 0),
        ("A", 0),
        ("A1", 1),
        ("A2", 1),
        ("B", 0),
        ("A1", 0),
    ];
    wait_for_favourites(&first, window, cx);

    // A drop at the place of the favourite, in the other section, or of a page inside a favourite
    // shows nothing and moves nothing.
    let private = |row: u32| ("page-row", row);
    for (from, to) in [
        (favourite(1), favourite(3)),
        (favourite(0), private(1)),
        (private(0), favourite(4)),
        (favourite(2), favourite(0)),
    ] {
        let shown = drag_row(from, to, Part::Middle, window, cx);
        assert_eq!(shown, Shown::Nothing, "{from:?} to {to:?}");
    }
    wait_for_favourites(&first, window, cx);
    wait_for_rows(&closed, window, cx);
    // The tree under "Private" still moves below the favourites. The favourites keep their order.
    let shown = drag_row(private(2), private(0), Part::Top, window, cx);
    assert_eq!(shown, line(0));
    let moved = [("C", 0), ("A", 0), ("B", 0)];
    wait_for_rows(&moved, window, cx);
    wait_for_favourites(&first, window, cx);

    // "Remove from favourites" on the row inside A removes the other row of A1. The `+` button makes
    // a page that shows in this section only.
    toggle_favourite(("favourite-row-menu", 2u32), window, cx);
    wait_for_favourites(&first[..5], window, cx);
    hover_and_click(favourite(4), ("favourite-row-add", 4), window, cx);
    let last = [
        ("C", 0),
        ("A", 0),
        ("A1", 1),
        ("A2", 1),
        ("B", 0),
        ("B1", 1),
        ("B2", 1),
        ("Untitled", 1),
    ];
    wait_for_favourites(&last, window, cx);
    wait_for_rows(&moved, window, cx);

    // The order and the open pages of each section stay after a restart.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    restart.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), restart);
    wait_for_favourites(&last, window, restart);
    wait_for_rows(&moved, window, restart);
}
