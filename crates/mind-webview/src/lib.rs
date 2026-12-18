//! What: This file is responsible for the safe API of a web view in a GPUI window. A web view shows
//! one HTML page that the app gives from memory.
//! Why: the live page of an artifact needs WebKit, and the call that puts a WebKit view into a
//! GPUI window is `unsafe`. The other crates of Mind forbid `unsafe`, thus the call is here,
//! behind an API that safe code cannot use in a wrong way (decision 5 of Slice 4). This crate
//! knows GPUI and WebKit, and nothing of the notes.
//! How: `Page` is what the web view shows and the rules that it obeys. `WebView::new` makes the
//! view, `load` gives it a new page, and `element` is the element that shows it in a row. The
//! web view gives each address that it refuses to the `OnLink` of its caller, which decides if
//! the browser opens it. On
//! macOS, `webkit` holds the work. On the other systems, `WebView::new` fails, thus the Linux
//! tests build no WebKit and use a fake.

#[cfg(target_os = "macos")]
mod webkit;

#[cfg(target_os = "macos")]
pub use webkit::WebView;

/// One HTML page and the rules that its web view obeys.
#[derive(Debug, Clone)]
pub struct Page {
    /// The address of the page, such as "mind-artifact://page/". The web view gives the HTML at
    /// this address from memory, thus no file and no server is necessary.
    pub url: &'static str,
    /// The HTML of the page.
    pub html: String,
    /// The `Content-Security-Policy` header that comes with the HTML. The page cannot remove it.
    pub csp: &'static str,
    /// True for each address that the page may go to. The web view refuses the others, and
    /// each new window.
    pub may_go: fn(&str) -> bool,
    /// True when the page may use WebRTC. The header cannot stop WebRTC, which can send data to
    /// any address, thus a page that must not send data out gets false.
    pub webrtc: bool,
}

/// Gets each address that a web view refused: a move of the page to another address, such as a
/// click on a link, and each new window. GPUI calls it after the refusal, with the app.
pub type OnLink = std::rc::Rc<dyn Fn(String, &mut gpui_kit::App)>;

/// A web view on a system with no WebKit. No value of it exists: `new` always fails.
#[cfg(not(target_os = "macos"))]
pub struct WebView(std::convert::Infallible);

#[cfg(not(target_os = "macos"))]
impl WebView {
    /// Fails, because this system has no WebKit.
    pub fn new(
        _page: Page,
        _on_link: OnLink,
        _window: &mut gpui_kit::Window,
        _cx: &mut gpui_kit::App,
    ) -> gpui_kit::Result<Self> {
        Err(anyhow::anyhow!("this system has no WebKit"))
    }

    /// Shows `page` in place of the page that the web view shows.
    pub fn load(&self, _page: Page) {
        match self.0 {}
    }

    /// The element that shows the web view.
    pub fn element(&self) -> gpui_kit::AnyElement {
        match self.0 {}
    }
}
