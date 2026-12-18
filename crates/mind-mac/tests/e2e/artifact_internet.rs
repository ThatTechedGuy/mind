//! What: This file is responsible for testing the internet switch of an HTML artifact. The test
//! checks that a new artifact gives its web view the policy of no internet, that a click on the
//! switch loads the page again with the policy of the internet, and that ⌘Z takes it back. It also
//! checks which links of the page open in the browser: a web link only while the switch is on, and
//! a `file:` link never.
//! Why: an artifact can come from a paste or from an assistant. While its switch is off, its page
//! must not load from the internet, and no link of it may open, because Mind cannot tell a click
//! from a script that sends text out in an address (decision 6 of Slice 4).
//! How: the app gets the fake web views of `support`, because the headless tests cannot run
//! WebKit. The fake proves what Mind asks of the page, not that WebKit obeys: a short check on a
//! Mac does that. `click_link` refuses an address as WebKit does and gives it to the app. The
//! test reads `opened_url` of the test platform, which keeps the last address that the app opened.

use std::rc::Rc;

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, VisualTestContext, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_editor::artifact::{INTERNET, NO_INTERNET};

use crate::support::{FakeWebViews, click, keys, open_app_with, wait_until};

/// Draws the window, thus the editor gives its web views their pages.
fn draw(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

/// The policy of the last page of the only web view that the app keeps: its header, and true
/// when it may use WebRTC.
fn shown_policy(web_views: &FakeWebViews) -> (&'static str, bool) {
    let alive = web_views.alive();
    assert_eq!(alive.len(), 1, "the app keeps one web view");
    let pages = alive[0].pages.borrow();
    let page = pages.last().expect("the web view has a page");
    (page.csp, page.webrtc)
}

/// Clicks a link to `url` in the page of the only web view, and lets the app answer.
fn click_link(url: &str, web_views: &FakeWebViews, cx: &mut TestAppContext) {
    let view = web_views.alive().pop().expect("a web view");
    cx.update(|cx| view.click_link(url, cx));
    cx.run_until_parked();
}

/// True when the internet switch of artifact 0 is on.
fn switch_on(window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.update_window(window, |_, window, _| {
        window.find(("artifact-internet", 0u32)).checked() == Some(true)
    })
    .unwrap()
}

#[gpui_kit::test]
fn an_artifact_gets_the_internet_and_opens_links_only_while_its_switch_is_on(
    cx: &mut TestAppContext,
) {
    let folder = crate::support::TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Internet", vec![String::new()])).unwrap();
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

    // A new artifact has the switch off, also in its code. Its page gets the policy of no
    // internet, and no WebRTC, which the header cannot stop.
    click(("block", 0u32), window, cx);
    keys(&["'/html", "enter"], window, cx);
    cx.update_window(window, |_, window, cx| window.input("<a href=x>x</a>", cx))
        .unwrap();
    draw(window, cx);
    assert!(!switch_on(window, cx));
    click(("artifact-page", 0u32), window, cx);
    draw(window, cx);
    assert_eq!(shown_policy(&web_views), (NO_INTERNET, false));
    assert!(!switch_on(window, cx));

    // While the switch is off, a link to the web opens nothing.
    click_link("https://example.com", &web_views, cx);
    assert_eq!(cx.opened_url(), None);

    // A click on the switch loads the page again in the same web view, with the policy of the
    // internet.
    click(("artifact-internet", 0u32), window, cx);
    draw(window, cx);
    assert!(switch_on(window, cx));
    assert_eq!(shown_policy(&web_views), (INTERNET, true));
    assert_eq!(web_views.made(), 1);

    // While the switch is on, a `file:` link and a script address open nothing, and a link to
    // the web opens in the browser.
    click_link("file:///etc/hosts", &web_views, cx);
    click_link("javascript:alert(1)", &web_views, cx);
    assert_eq!(cx.opened_url(), None);
    // While the window of Mind is not in front, such as after a link took the browser to the
    // front, a script of the page opens nothing.
    VisualTestContext::from_window(window, cx).deactivate_window();
    click_link("https://example.com", &web_views, cx);
    assert_eq!(cx.opened_url(), None);
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    click_link("https://example.com", &web_views, cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
    // A script can ask for many links at once. Mind opens the next link only after a gap, thus
    // the page cannot fill the browser with windows.
    click_link("https://example.com/again", &web_views, cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));

    // ⌘Z turns the switch off again, and the page gets the policy of no internet. A link to
    // another web address then opens nothing: the last address that opened stays the same.
    keys(&["cmd-z"], window, cx);
    draw(window, cx);
    assert!(!switch_on(window, cx));
    assert_eq!(shown_policy(&web_views), (NO_INTERNET, false));
    click_link("https://example.com/after-undo", &web_views, cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
}
