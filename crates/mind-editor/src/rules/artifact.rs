//! What: This file is responsible for the policy of the page of an HTML artifact. It tells what the
//! page can load, and to which addresses the page can go.
//! Why: an artifact can come from a paste or from an assistant. Its page must not send the text of
//! the notes out, thus the page gets no internet (decision 6 of Slice 4). The Mac app and the
//! iPhone app must give each page the same policy.
//! How: the app gives the HTML from memory at `PAGE_URL`, with the header `NO_INTERNET`. The
//! header comes with the response, thus the page cannot remove it: a `<meta>` policy in the page
//! can only add limits. The header lets the page run its own scripts and styles, and load data
//! from `data:` and `blob:` addresses, which hold their bytes in the address. It stops each load
//! from another address, each form, each frame, and each request of a script. `may_go` refuses
//! each move to another address, also a click on a link. The app refuses each new window, keeps
//! nothing of the page on the disk, and gives the page no message path to the app.

/// The address of the page of an artifact. The app gives the HTML from memory at this address.
pub const PAGE_URL: &str = "mind-artifact://page/";

/// The `Content-Security-Policy` header of a page with no internet. `'none'` stops each load
/// that a later part does not let through.
pub const NO_INTERNET: &str = "default-src 'none'; \
    script-src 'unsafe-inline' 'unsafe-eval' data: blob:; \
    style-src 'unsafe-inline' data: blob:; \
    img-src data: blob:; \
    font-src data: blob:; \
    media-src data: blob:; \
    connect-src 'none'; \
    form-action 'none'; \
    frame-src 'none'; \
    base-uri 'none'";

/// True when the page may go to `url`: only to `PAGE_URL`, also with a `#` part, which moves in
/// the page. The app refuses each other address, thus a link opens nothing.
pub fn may_go(url: &str) -> bool {
    url.split('#').next() == Some(PAGE_URL)
}
