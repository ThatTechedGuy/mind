//! What: This file is responsible for testing HTML artifacts. The test checks that the switch to
//! the page gives a web view the typed HTML with the policy of no internet, at the place of the
//! row, that a drag of the bottom edge sets the height, that ⌘Z gives the web view the older HTML,
//! and that a row that leaves the screen drops its web view and gets a new one when it comes back.
//! Why: the mode, the height, and the HTML are in the block, thus undo and the other views must
//! obey them. A web view of a row off the screen costs memory, and a web view with the internet
//! could send the text of the notes out.
//! How: the app gets the fake web views of `support`, because the headless tests cannot run
//! WebKit. The fake proves what Mind asks of the page, not that WebKit obeys: a short list on a
//! Mac checks that. The test makes the artifact with the slash menu, types the HTML, clicks the
//! switch, drags the edge, presses ⌘Z, and scrolls, as the user does.

use std::rc::Rc;

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Pixels, ScrollDelta, TestAppContext, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_editor::artifact::{NO_INTERNET, PAGE_URL};

use crate::support::{FakeWebViews, click, keys, label, open_app_with, wait_until};

/// The first HTML that the test types.
const FIRST: &str = "<p id=\"hi\">Hi</p><script>hi.textContent += '!'</script>";

/// The HTML that the test adds to the first.
const MORE: &str = "<b>more</b>";

/// Draws two frames: a scroll moves the list in the first one.
fn draw(window: AnyWindowHandle, cx: &mut TestAppContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
}

/// The bounds of the frame of the page of artifact 0, or `None` when it does not show.
fn frame(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<Bounds<Pixels>> {
    draw(window, cx);
    cx.update_window(window, |_, window, _| {
        window
            .try_find(("artifact", 0u32))
            .map(|frame| frame.bounds())
    })
    .unwrap()
}

/// The HTML of the last page of the only web view that the app keeps.
fn shown_html(web_views: &FakeWebViews) -> String {
    let alive = web_views.alive();
    assert_eq!(alive.len(), 1, "the app keeps one web view");
    let pages = alive[0].pages.borrow();
    pages.last().expect("the web view has a page").html.clone()
}

/// Scrolls the page by `y` pixels, as a trackpad does. A negative `y` scrolls down.
fn scroll(y: f32, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let delta = ScrollDelta::Pixels(point(px(0.), px(y)));
    cx.update_window(window, |_, window, cx| window.scroll("editor", delta, cx))
        .unwrap();
    draw(window, cx);
}

#[gpui_kit::test]
fn an_artifact_page_gets_a_web_view_with_no_internet_only_while_it_shows(cx: &mut TestAppContext) {
    let folder = crate::support::TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    // Many paragraphs after the artifact, thus a scroll takes it far off the screen.
    let texts = [String::new()]
        .into_iter()
        .chain((1..=150).map(|n| format!("Line {n}")))
        .collect();
    block_on(service.add("Artifacts", texts)).unwrap();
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

    // The slash menu makes an artifact, which shows its code. The code takes the typed HTML,
    // and no web view is made.
    click(("block", 0u32), window, cx);
    keys(&["'/html", "enter"], window, cx);
    cx.update_window(window, |_, window, cx| window.input(FIRST, cx))
        .unwrap();
    draw(window, cx);
    let text = cx
        .update_window(window, |_, window, _| label(window, ("block", 0u32)))
        .unwrap();
    assert_eq!(text.as_deref(), Some(FIRST));
    assert_eq!(web_views.made(), 0);
    assert_eq!(frame(window, cx), None);

    // The switch to the page gives one web view the HTML, with the policy of no internet. The
    // page may not go to the internet. The web view is at the place of the frame, inside its
    // border, and the frame is 400 pixels high.
    click(("artifact-page", 0u32), window, cx);
    let bounds = frame(window, cx).expect("the page shows");
    assert_eq!(shown_html(&web_views), FIRST);
    {
        let alive = web_views.alive();
        let page = alive[0].pages.borrow()[0].clone();
        assert_eq!((page.url, page.csp), (PAGE_URL, NO_INTERNET));
        assert!((page.may_go)(PAGE_URL));
        assert!(!(page.may_go)("https://example.com/?text=secret"));
        let shown = alive[0].bounds.get().expect("the row painted the web view");
        assert!(bounds.contains(&shown.origin) && bounds.contains(&shown.bottom_right()));
        assert!(shown.size.height >= bounds.size.height - px(2.));
    }
    assert_eq!(bounds.size.height, px(400.));

    // A drag of the bottom edge to 200 pixels below the top sets the height. ⌘Z gives the old
    // height in one step.
    let edge = cx
        .update_window(window, |_, window, _| {
            window.find(("artifact-edge", 0u32)).bounds().center()
        })
        .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.drag(edge, point(edge.x, bounds.top() + px(200.)), cx);
    })
    .unwrap();
    assert_eq!(frame(window, cx).map(|b| b.size.height), Some(px(200.)));
    keys(&["cmd-z"], window, cx);
    assert_eq!(frame(window, cx).map(|b| b.size.height), Some(px(400.)));

    // Back to the code, more HTML, and the page again: the web view gets the new HTML.
    click(("artifact-code", 0u32), window, cx);
    cx.update_window(window, |_, window, cx| window.input(MORE, cx))
        .unwrap();
    click(("artifact-page", 0u32), window, cx);
    draw(window, cx);
    assert_eq!(shown_html(&web_views), format!("{FIRST}{MORE}"));

    // ⌘Z takes back the switch, the typed HTML, and the switch to the code. The page shows
    // again, and its web view has the older HTML.
    keys(&["cmd-z", "cmd-z", "cmd-z"], window, cx);
    assert!(frame(window, cx).is_some());
    assert_eq!(shown_html(&web_views), FIRST);

    // A scroll takes the row far off the screen, and the app drops its web view. When the row
    // comes back, it gets a new web view, with the same HTML.
    let made = web_views.made();
    scroll(-20_000., window, cx);
    assert_eq!(frame(window, cx), None);
    assert!(web_views.alive().is_empty());
    scroll(20_000., window, cx);
    assert!(frame(window, cx).is_some());
    assert_eq!(web_views.made(), made + 1);
    assert_eq!(shown_html(&web_views), FIRST);
}
