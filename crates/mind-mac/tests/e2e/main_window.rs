//! What: This file is responsible for testing the empty window: the sidebar and the page.
//! Why: these parts are the base of the app, and the user sees them first.
//! How: it opens the app and checks where the parts are.

use gpui_kit::{AppContext as _, TestAppContext, px, test::TestWindowExt as _};

use crate::support::{TempFolder, open_app};

#[gpui_kit::test]
fn shows_the_sidebar_and_the_page(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    // The database loads the notes on its own thread, also while this test draws.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);

    // The sidebar is on the left, 240 px wide, and the page is next to it.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let sidebar = window.find("sidebar");
        let page = window.find("page");
        assert!(sidebar.visible() && page.visible());
        assert_eq!(sidebar.bounds().size.width, px(240.));
        assert_eq!(page.bounds().left(), sidebar.bounds().right());
        assert!(page.bounds().size.width > px(0.));
    })
    .unwrap();
}
