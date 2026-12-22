//! What: This file is responsible for testing the fades at the edges of the areas that scroll.
//! Why: content that goes under an edge must fade out. At the start and at the end of the
//! content, no fade may cover the first or the last item.
//! How: it puts 60 notes in a temporary database, thus the sidebar and the Library do not fit
//! in the window. It scrolls each one a little and then to the end, and reads which fades
//! show and where the last item is.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, ScrollDelta, TestAppContext, Window, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::support::{TempFolder, click, label, open_app, wait_until};

#[gpui_kit::test]
fn fades_show_only_at_edges_with_more_content(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    for number in 1..=60 {
        block_on(service.add(&format!("Note {number}"), Vec::new())).unwrap();
    }
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);

    // The sidebar: at the top, only the bottom fade.
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    assert_eq!(fades(window, "sidebar", cx), (false, true));
    // A little down: both fades.
    scroll(window, ("page-row", 0u32), -40., cx);
    assert_eq!(fades(window, "sidebar", cx), (true, true));
    // At the end: only the top fade, and the last note is fully in the list.
    scroll(window, ("page-row", 5u32), -5000., cx);
    assert_eq!(fades(window, "sidebar", cx), (true, false));
    cx.update_window(window, |_, window, _| {
        assert!(window.find(("page-row", 59u32)).visible());
    })
    .unwrap();

    // The Library: the same. It loads more rows when the user gets near the end, thus the
    // test scrolls until the last note shows.
    click("open-library", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("library-row", 0u32)).as_deref() == Some("Note 60")
    });
    assert_eq!(fades(window, "library-screen", cx), (false, true));
    for _ in 0..10 {
        // The list makes only the rows on the screen. The last of them can go past the bottom
        // edge, thus the test scrolls on the last row that is fully in the list.
        let (last, inside) = cx
            .update_window(window, |_, window, _| {
                let bottom = window.find("library-body").bounds().bottom();
                let shown =
                    (0u32..60).filter(|&index| window.try_find(("library-row", index)).is_some());
                let last = shown.clone().max().unwrap();
                let inside = shown
                    .filter(|&index| {
                        window.find(("library-row", index)).bounds().bottom() <= bottom
                    })
                    .max()
                    .unwrap();
                (last, inside)
            })
            .unwrap();
        if last == 59 {
            break;
        }
        scroll(window, ("library-row", inside), -5000., cx);
    }
    cx.update_window(window, |_, window, _| {
        assert!(window.find(("library-row", 59u32)).visible());
    })
    .unwrap();
    assert_eq!(fades(window, "library-screen", cx), (true, false));
}

/// Scrolls the area under the element `id` by `y` pixels. A negative `y` scrolls down.
fn scroll(window: AnyWindowHandle, id: impl Into<ElementId>, y: f32, cx: &mut TestAppContext) {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.scroll(id, ScrollDelta::Pixels(point(px(0.), px(y))), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Returns whether the top fade and the bottom fade show in the element `area`.
fn fades(window: AnyWindowHandle, area: &'static str, cx: &mut TestAppContext) -> (bool, bool) {
    cx.update_window(window, |_, window: &mut Window, cx| {
        window.render_frame(cx);
        let area = window.within(area);
        (
            area.try_find("scroll-fade-top").is_some(),
            area.try_find("scroll-fade-bottom").is_some(),
        )
    })
    .unwrap()
}
