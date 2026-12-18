//! What: This file is responsible for testing the full view of an HTML artifact. The test checks
//! that the button of the full view shows on hover, that a click gives the web view the frame of
//! all of the window below the tabs, and that the button and Esc give it the frame of the row
//! again, with no new web view and no new load. It also checks that text typed in the code in the
//! full view goes into the block, and that the full view fits the smallest window at 150% zoom.
//! Why: the owner asked for the full view on 2026-12-18. It is a state of the view, thus it must
//! not load the page again or change the block.
//! How: the app gets the fake web views of `support`, because the headless tests cannot run
//! WebKit. The fake keeps the place where the row painted the web view. A short check on a Mac
//! proves that WebKit follows it.

use std::rc::Rc;

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Pixels, ScrollDelta, TestAppContext, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_mac::{
    app::commands::OpenSettings,
    theme::{TAB_BAR_HEIGHT, WINDOW_MIN_SIZE},
};

use crate::support::{FakeWebViews, click, keys, label, open_app_with, wait_until};

/// The HTML that the test types.
const HTML: &str = "<p>Hi</p>";

/// Draws two frames, thus the web view gets the place of this frame.
fn draw(window: AnyWindowHandle, cx: &mut TestAppContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
}

/// The place of the only web view in the last frame, the bounds of the sidebar, the bottom of
/// the tab bar, and the size of the window.
fn places(
    web_views: &FakeWebViews,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> (Bounds<Pixels>, Bounds<Pixels>, Pixels, Bounds<Pixels>) {
    draw(window, cx);
    let alive = web_views.alive();
    assert_eq!(alive.len(), 1, "the app keeps one web view");
    let shown = alive[0].bounds.get().expect("the web view painted");
    cx.update_window(window, |_, window, _| {
        let sidebar = window.find("sidebar").bounds();
        // The tab bar is at the top of the window.
        let tabs = TAB_BAR_HEIGHT.to_pixels(window.rem_size());
        let size = window.viewport_size();
        (shown, sidebar, tabs, Bounds::new(Default::default(), size))
    })
    .unwrap()
}

/// Moves the pointer onto the bar of artifact 0, thus its button shows, and clicks the button.
/// The middle of the row can be below a small window.
fn open_full_view(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.hover(("artifact-page", 0u32), cx)
    })
    .unwrap();
    click(("artifact-full", 0u32), window, cx);
}

/// True when the button of the full view of artifact 0 shows.
fn button_shows(window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    draw(window, cx);
    cx.update_window(window, |_, window, _| {
        window.find(("artifact-full", 0u32)).visible()
    })
    .unwrap()
}

#[gpui_kit::test]
fn an_artifact_fills_the_window_and_goes_back_into_its_row(cx: &mut TestAppContext) {
    let folder = crate::support::TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Full", vec![String::new()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let web_views = Rc::new(FakeWebViews::default());
    let (window, _) = open_app_with(paths, &web_views, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["'/html", "enter"], window, cx);
    cx.update_window(window, |_, window, cx| window.input(HTML, cx))
        .unwrap();
    click(("artifact-page", 0u32), window, cx);

    // The button shows only while the pointer is on the artifact.
    cx.update_window(window, |_, window, cx| window.hover(("page-row", 0u32), cx))
        .unwrap();
    assert!(!button_shows(window, cx));
    cx.update_window(window, |_, window, cx| window.hover(("block", 0u32), cx))
        .unwrap();
    assert!(button_shows(window, cx));
    let (row, sidebar, _, _) = places(&web_views, window, cx);
    assert!(
        row.left() >= sidebar.right(),
        "the row is in the text column"
    );

    // A click gives the same web view the frame of all of the window below the tabs, over the
    // sidebar. The page does not load again.
    click(("artifact-full", 0u32), window, cx);
    let (full, sidebar, tabs, area) = places(&web_views, window, cx);
    assert!(
        full.left() < sidebar.right(),
        "the full view covers the sidebar"
    );
    assert!(full.top() >= tabs && full.size.width > row.size.width);
    assert!(area.contains(&full.origin) && full.bottom() <= area.bottom());
    assert_eq!(web_views.made(), 1);
    assert_eq!(web_views.alive()[0].pages.borrow().len(), 1);
    assert!(button_shows(window, cx), "the close button always shows");

    // The close button gives the web view the frame of the row again.
    click(("artifact-full", 0u32), window, cx);
    // The list keeps its scroll, thus the row is at the same place.
    assert_eq!(places(&web_views, window, cx).0, row);

    // Esc in the full view does the same.
    open_full_view(window, cx);
    assert_ne!(places(&web_views, window, cx).0, row);
    keys(&["escape"], window, cx);
    assert_eq!(places(&web_views, window, cx).0, row);
    assert_eq!(web_views.made(), 1);
    assert_eq!(web_views.alive()[0].pages.borrow().len(), 1);

    // In the smallest window at 150% zoom, the full view and its bar fit in the window.
    keys(&["cmd-="; 10], window, cx);
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);
    // The big title takes the row down, thus the test scrolls to it.
    let delta = ScrollDelta::Pixels(point(px(0.), px(-200.)));
    cx.update_window(window, |_, window, cx| window.scroll("editor", delta, cx))
        .unwrap();
    draw(window, cx);
    // In the narrow row, the bar stays one line high: the page starts just below it.
    cx.update_window(window, |_, window, _| {
        let code = window.find(("artifact-code", 0u32)).bounds();
        let page = window.find(("artifact", 0u32)).bounds();
        assert!(
            page.top() - code.bottom() < code.size.height,
            "the bar is too high: {code:?} {page:?}"
        );
    })
    .unwrap();
    open_full_view(window, cx);
    let (full, sidebar, tabs, area) = places(&web_views, window, cx);
    assert!(full.left() < sidebar.right() && full.top() >= tabs);
    assert!(full.right() <= area.right() && full.bottom() <= area.bottom());
    cx.update_window(window, |_, window, _| {
        for id in ["artifact-internet", "artifact-full", "artifact-code"] {
            let bounds = window.find((id, 0u32)).bounds();
            assert!(
                area.contains(&bounds.origin) && bounds.right() <= area.right(),
                "{id} is out of the window: {bounds:?}"
            );
        }
    })
    .unwrap();

    // Text typed in the code in the full view goes into the block.
    click(("artifact-code", 0u32), window, cx);
    cx.update_window(window, |_, window, cx| window.input("<b>more</b>", cx))
        .unwrap();
    draw(window, cx);
    let text = cx
        .update_window(window, |_, window, _| label(window, ("block", 0u32)))
        .unwrap();
    assert_eq!(text.as_deref(), Some("<p>Hi</p><b>more</b>"));
    let code = cx
        .update_window(window, |_, window, _| window.find(("block", 0u32)).bounds())
        .unwrap();
    assert!(code.left() < sidebar.right(), "the code fills the window");
    keys(&["escape"], window, cx);
    let code = cx
        .update_window(window, |_, window, _| window.find(("block", 0u32)).bounds())
        .unwrap();
    assert!(
        code.left() >= sidebar.right(),
        "the code is in its row again"
    );

    // The settings take the focus, and they draw under the full view. Thus the full view closes
    // when they open. A window that is not in front gets no focus events.
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    open_full_view(window, cx);
    draw(window, cx);
    let full_view = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, _| {
            window.try_find("artifact-full-view").is_some()
        })
        .unwrap()
    };
    assert!(full_view(cx));
    cx.update_window(window, |_, window, cx| {
        window.dispatch_action(Box::new(OpenSettings), cx);
    })
    .unwrap();
    draw(window, cx);
    assert!(!full_view(cx), "the full view closes for the settings");
    cx.update_window(window, |_, window, _| {
        assert!(window.find("settings").visible());
    })
    .unwrap();
}
