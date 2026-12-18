//! What: This file is responsible for the policy of the page of an HTML artifact. It tells what the
//! page can load, to which addresses the page can go, and which links Mind opens in the browser.
//! Why: an artifact can come from a paste or from an assistant. Its page must not send the text of
//! the notes out, thus a new artifact gets no internet (decision 6 of Slice 4). The user can turn
//! on the internet for one artifact. The Mac app and the iPhone app must give each page the same
//! policy.
//! How: the app gives the HTML from memory at `PAGE_URL`, with the header that `policy` gives for
//! the switch. The header comes with the response, thus the page cannot remove it: a `<meta>`
//! policy in the page can only add limits. `NO_INTERNET` lets the page run its own scripts and
//! styles, and load data from `data:` and `blob:` addresses, which hold their bytes in the address.
//! It stops each load from another address, each form, each frame, and each request of a script.
//! The header cannot stop WebRTC, thus `webrtc` turns it off while the switch is off. `INTERNET`
//! also lets the page load scripts, styles, pictures, fonts, and media, and send requests, over
//! `http` and `https`. Forms and frames stay stopped in both. `may_go` refuses each move of the
//! page to another address. The app gives each refused address to `opens`, which opens a link in
//! the browser only while the switch is on, and only by the link rule of `crate::link`. Mind cannot
//! tell a click from a script that goes to an address with the text of the page in it, thus while
//! the switch is off no link opens. A script can also ask for many links at once, thus `opens`
//! refuses a link that comes less than `LINK_GAP` after the last link that opened. The app also
//! opens no link while its window is not in front, such as after a link took the browser to the
//! front. The app refuses each new window, keeps nothing of the page on the disk, and gives the
//! page no message path to the app.

use std::time::Duration;

use crate::link;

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

/// The `Content-Security-Policy` header of a page with the internet. It is `NO_INTERNET` with
/// `http` and `https` loads, and `ws` and `wss` requests. Forms and frames stay stopped.
pub const INTERNET: &str = "default-src 'none'; \
    script-src 'unsafe-inline' 'unsafe-eval' data: blob: https: http:; \
    style-src 'unsafe-inline' data: blob: https: http:; \
    img-src data: blob: https: http:; \
    font-src data: blob: https: http:; \
    media-src data: blob: https: http:; \
    connect-src https: http: wss: ws:; \
    form-action 'none'; \
    frame-src 'none'; \
    base-uri 'none'";

/// The `Content-Security-Policy` header of a page: `INTERNET` when `internet` is true, and
/// `NO_INTERNET` when it is false.
pub fn policy(internet: bool) -> &'static str {
    match internet {
        true => INTERNET,
        false => NO_INTERNET,
    }
}

/// True when the page may use WebRTC: only while the switch `internet` is on. WebRTC can send
/// data to any address, and the header cannot stop it, thus the app turns it off in the web view.
pub fn webrtc(internet: bool) -> bool {
    internet
}

/// True when the page may go to `url`: only to `PAGE_URL`, also with a `#` part, which moves in
/// the page. The app refuses each other address.
pub fn may_go(url: &str) -> bool {
    url.split('#').next() == Some(PAGE_URL)
}

/// The least time between two links that the pages of one view open in the browser.
pub const LINK_GAP: Duration = Duration::from_secs(1);

/// True when Mind opens `url`, a refused address of a page, in the browser. Only while the switch
/// `internet` is on, and only an address that a link of the text opens: `http`, `https`, or
/// `mailto`. Thus a `file:` link never opens. `since_last` is the time since the last link that
/// opened, or `None` when no link opened. A link that comes before `LINK_GAP` does not open.
pub fn opens(url: &str, internet: bool, since_last: Option<Duration>) -> bool {
    internet && link::opens(url) && since_last.is_none_or(|time| time >= LINK_GAP)
}
