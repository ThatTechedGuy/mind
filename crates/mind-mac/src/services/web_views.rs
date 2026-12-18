//! What: This file is responsible for the web views that show the pages of HTML artifacts. It
//! defines what the editor needs of a web view, and makes the WebKit web views.
//! Why: the headless tests cannot run WebKit. A fake web view in the tests must take the place of
//! WebKit, thus the editor sees a web view only through one trait. This is the one trait of the
//! slice, and it has two implementations: WebKit and the fake of the tests.
//! How: `WebView` is the trait. `MakeWebView` makes a web view in a window, and gives it the
//! `OnLink` that gets each address that the web view refused. `open_main_window`
//! gets it from its caller: the app gives `webkit`, which makes a `mind_webview::WebView`, and a
//! test gives its fake. The library keeps it, and gives it to each editor.

use std::rc::Rc;

use gpui_kit::{AnyElement, App, Result, Window};

pub use mind_webview::{OnLink, Page};

/// A web view that shows one page.
pub trait WebView {
    /// Shows `page` in place of the page that the web view shows.
    fn load(&self, page: Page);

    /// The element that shows the web view. It fills its parent. A web view whose element did
    /// not paint in a frame is hidden.
    fn element(&self) -> AnyElement;
}

/// Makes a web view in a window that shows a page, and gives each address that the web view
/// refused to the `OnLink`.
pub type MakeWebView = Rc<dyn Fn(Page, OnLink, &mut Window, &mut App) -> Result<Rc<dyn WebView>>>;

impl WebView for mind_webview::WebView {
    fn load(&self, page: Page) {
        mind_webview::WebView::load(self, page);
    }

    fn element(&self) -> AnyElement {
        mind_webview::WebView::element(self)
    }
}

/// Makes the WebKit web views of the app.
pub fn webkit() -> MakeWebView {
    Rc::new(|page, on_link, window, cx| {
        let view = mind_webview::WebView::new(page, on_link, window, cx)?;
        Ok(Rc::new(view))
    })
}
