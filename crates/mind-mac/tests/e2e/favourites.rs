//! What: This file is responsible for testing the favourites. The test checks "Add to favourites"
//! and "Remove from favourites" in the menu of a note, and the "Favourites" section of the sidebar.
//! Why: a favourite must show in its own section, in the order that the user added it, and
//! must still be a favourite after the app closes.
//! How: it puts two notes in a temporary database, opens the menu from the `…` button of a row
//! as the user does, and clicks the first item. It reads the rows of the section after each
//! change. Then it closes the app and reads the database.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, TestAppContext, Window, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_for_pages, wait_until};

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
