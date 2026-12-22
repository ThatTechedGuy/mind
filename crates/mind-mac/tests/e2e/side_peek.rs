//! What: This file is responsible for testing the side peek. The test checks "Open in side peek" in
//! the menu of a note, a rename in the side peek, the button that opens its note in a new tab, the
//! close button, Esc, a note that goes to the Trash, and a drag of its edge.
//! Why: the side peek shows a second note next to the open note. A change of its note must
//! show in the rest of the window, and a note in the Trash must not stay on the screen. The
//! user sets its width, but the note next to it must stay readable.
//! How: it puts two notes in a temporary database, and clicks the rows, the menu, and the
//! buttons of the side peek, as the user does. The tab and the side peek both have a title
//! with the id "page-title", thus the test reads each title inside its own part.

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, ElementId, TestAppContext, Window, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    row_menu::{MOVE_TO_TRASH, OPEN_IN_SIDE_PEEK, menu_item},
    support::{TempFolder, click, label, open_app, wait_until},
};

/// Returns the label of the element `id` inside the part `part` of the tabs area, or `None`
/// when the part or the element is not on the screen.
fn label_in(window: &mut Window, part: &'static str, id: impl Into<ElementId>) -> Option<String> {
    window.try_find(part)?;
    let element = window.within(part).try_find(id)?;
    element.label().map(str::to_owned)
}

#[gpui_kit::test]
fn the_side_peek_shows_a_second_note(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Alpha", "Beta"] {
        block_on(service.add(title, vec![format!("Text of {title}.")])).unwrap();
    }
    drop(service);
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

    // "Open in side peek" shows the note next to the open note, and the tab stays as it is.
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| {
        label_in(window, "side-peek", "page-title").as_deref() == Some("Beta")
            && label_in(window, "side-peek", ("block", 0u64)).as_deref() == Some("Text of Beta.")
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("tab", 0u32)).as_deref(), Some("Alpha"));
        assert_eq!(
            label_in(window, "page-header", "header-title").as_deref(),
            Some("Alpha")
        );
        assert_eq!(
            label_in(window, "page-content", "page-title").as_deref(),
            Some("Alpha")
        );
    })
    .unwrap();

    // A title edit in the side peek renames the note in the sidebar.
    cx.update_window(window, |_, window, cx| {
        window.within("side-peek").click("page-title", cx);
        window.input(" two", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        label(window, ("page-row", 1u32)).as_deref() == Some("Beta two")
            && label_in(window, "side-peek", "page-title").as_deref() == Some("Beta two")
    });

    // The full-page button shows the note in a new tab, closes the side peek, and keeps the
    // note of the first tab.
    click("open-side-peek-full", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_none()
            && label(window, ("tab", 0u32)).as_deref() == Some("Alpha")
            && label(window, ("tab", 1u32)).as_deref() == Some("Beta two")
            && label(window, "page-title").as_deref() == Some("Beta two")
    });

    // The close button closes the side peek.
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| {
        label_in(window, "side-peek", "page-title").as_deref() == Some("Beta two")
    });
    click("close-side-peek", window, cx);
    wait_until(window, cx, |window| window.try_find("side-peek").is_none());

    // Esc also closes the side peek.
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| {
        label_in(window, "side-peek", "page-title").as_deref() == Some("Beta two")
    });
    cx.update_window(window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    wait_until(window, cx, |window| window.try_find("side-peek").is_none());

    // The side peek stays open while the tab shows another note. When its note goes to the
    // Trash, it closes.
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        label_in(window, "page-content", "page-title").as_deref() == Some("Alpha")
            && label_in(window, "side-peek", "page-title").as_deref() == Some("Beta two")
    });
    menu_item(1, MOVE_TO_TRASH, window, cx);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_none() && window.try_find(("page-row", 1u32)).is_none()
    });
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("tab", 0u32)).as_deref(), Some("Alpha"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_drag_of_the_edge_changes_the_width_of_the_side_peek(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for title in ["Alpha", "Beta"] {
        block_on(service.add(title, Vec::new())).unwrap();
    }
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 1u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| {
        label_in(window, "side-peek", "page-title").as_deref() == Some("Beta")
    });
    let bounds = |id: &'static str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find(id).bounds()
        })
        .unwrap()
    };
    // Drags the edge by `dx`, and returns the widths of the side peek and the note next to it.
    let drag = |dx: f32, cx: &mut TestAppContext| {
        let from = bounds("side-peek-edge", cx).center();
        cx.update_window(window, |_, window, cx| {
            window.drag(from, point(from.x + px(dx), from.y), cx);
        })
        .unwrap();
        (
            bounds("side-peek", cx).size.width,
            bounds("page-content", cx).size.width,
        )
    };

    // At first, the side peek takes half of the area under the tabs.
    let peek = bounds("side-peek", cx).size.width;
    let page = bounds("page-content", cx).size.width;
    assert!((peek - page).abs() <= px(1.), "{peek:?} and {page:?}");

    // A drag to the left makes the side peek wider by the length of the drag. The pointer can
    // grab the edge up to 5 px from its line.
    let (wider, _) = drag(-100., cx);
    let grown = wider - peek;
    assert!(
        grown >= px(95.) && grown <= px(105.),
        "the side peek grew by {grown:?}"
    );

    // The side peek and the note do not get narrower than 400 px.
    let (_, page) = drag(-2000., cx);
    assert_eq!(page, px(400.));
    let (peek, _) = drag(2000., cx);
    assert_eq!(peek, px(400.));

    // The next side peek opens with the same width.
    click("close-side-peek", window, cx);
    menu_item(1, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| window.try_find("side-peek").is_some());
    assert_eq!(bounds("side-peek", cx).size.width, px(400.));
}
