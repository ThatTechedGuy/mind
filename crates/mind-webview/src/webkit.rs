//! What: This file is responsible for a WebKit web view in a GPUI window on macOS. It is the only
//! file of Mind with `unsafe` code.
//! Why: GPUI Fast shows a native view of macOS between the GPUI content and the menus, and `wry`
//! makes a `WKWebView`. Both calls that join them are `unsafe`, because the compiler cannot see
//! that the view is alive and that it is in no other view.
//! How: `WebView::new` makes an empty `NSView`, the host, and gives it to GPUI as a `NativeView`.
//! GPUI puts the host in the window at once, and from then on sets its frame, hides it when its
//! element did not paint, and puts the menus over it. Then `wry` puts the `WKWebView` into the
//! host, and the web view follows the size of the host. The struct keeps the host for the life of
//! the web view, thus safe code cannot give GPUI a dead view. The web view gets its page from a
//! handler of the address of the page, which gives the HTML from memory with the
//! `Content-Security-Policy` header. It refuses each address that the page may not go to and each
//! new window, and gives the address to `OnLink` in a GPUI task. The task runs after the WebKit
//! callback, thus the app is not in use when `OnLink` gets it. Before each load, the web view turns
//! WebRTC on or off for the page, through the private switch of WebKit, because the policy header
//! cannot stop WebRTC. Without that switch, no web view opens. The data store is in memory only,
//! and the page has no message path to the app, because the web view has no IPC handler.

use std::{
    borrow::Cow,
    ffi::c_void,
    ptr::NonNull,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
};

use anyhow::Context as _;
use gpui_kit::{AnyElement, App, IntoElement as _, NativeView, Result, Window};
use objc2::{
    MainThreadMarker, msg_send,
    rc::Retained,
    runtime::{Bool, NSObjectProtocol as _},
    sel,
};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use wry::{
    NewWindowResponse, WebViewBuilder, WebViewExtMacOS as _, WryWebView,
    http::{Response, StatusCode, header::CONTENT_TYPE},
    raw_window_handle::{
        AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
    },
};

use crate::{OnLink, Page};

/// A WebKit web view in a GPUI window. Dropping it removes it from the window.
pub struct WebView {
    /// The web view of `wry`, inside `host`.
    webview: wry::WebView,
    /// The page that the web view shows. The handler of the page address reads it.
    shown: Arc<Mutex<Page>>,
    /// The handle with which GPUI places and shows `host`.
    native: NativeView,
    /// The view that holds the web view. GPUI also keeps it while `native` lives.
    _host: Retained<NSView>,
}

/// The host view, as the parent window that `wry` asks for.
struct Host<'a>(&'a NSView);

impl HasWindowHandle for Host<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let view = NonNull::from(self.0).cast::<c_void>();
        let raw = RawWindowHandle::AppKit(AppKitWindowHandle::new(view));
        // SAFETY: the handle points to the view that `self` borrows, thus the view lives for
        // longer than the handle, which borrows `self`.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl WebView {
    /// Makes a web view in `window` that shows `page`, and gives each address that it refuses
    /// to `on_link`. It fails when it is not on the main thread, or when WebKit fails.
    pub fn new(page: Page, on_link: OnLink, window: &mut Window, cx: &mut App) -> Result<Self> {
        let main = MainThreadMarker::new().context("a web view needs the main thread")?;
        let host = NSView::new(main);
        let view = NonNull::from(&*host).cast::<c_void>();
        // SAFETY: `view` points to a live `NSView` that is in no view: it is new. `Self` keeps
        // it alive while it keeps `native`. Only GPUI sets its frame, hides it, and orders it.
        let native = unsafe { NativeView::new(view, window, cx) }?;
        let (url, scheme) = (page.url, page.url.split("://").next().unwrap_or_default());
        let shown = Arc::new(Mutex::new(page));
        let (served, rules) = (shown.clone(), shown.clone());
        let refused = refused(on_link, cx);
        let refused_window = refused.clone();
        // The builder loads no address: WebRTC first gets the state of the page.
        let webview = WebViewBuilder::new()
            .with_custom_protocol(scheme.to_owned(), move |_, request| {
                respond(&served, &request.uri().to_string())
            })
            .with_navigation_handler(move |to| {
                let may_go = (lock(&rules).may_go)(&to);
                if !may_go {
                    refused(to);
                }
                may_go
            })
            .with_new_window_req_handler(move |to, _| {
                refused_window(to);
                NewWindowResponse::Deny
            })
            .with_incognito(true)
            .with_devtools(false)
            .with_focused(false)
            .build_as_child(&Host(&host))
            .context("WebKit did not make the web view")?;
        // The web view fills the host, also when GPUI gives the host a new size.
        let page_view = &webview.webview();
        page_view.setFrame(host.bounds());
        page_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let webrtc = lock(&shown).webrtc;
        set_webrtc(page_view, webrtc)?;
        webview
            .load_url(url)
            .context("WebKit did not load the page")?;
        Ok(Self {
            webview,
            shown,
            native,
            _host: host,
        })
    }

    /// Shows `page` in place of the page that the web view shows.
    pub fn load(&self, page: Page) {
        let (url, webrtc) = (page.url, page.webrtc);
        // `new` checked that WebKit has the switch of WebRTC, thus this does not fail.
        if let Err(error) = set_webrtc(&self.webview.webview(), webrtc) {
            eprintln!("mind: the web view did not load the page: {error:#}");
            return;
        }
        *lock(&self.shown) = page;
        if let Err(error) = self.webview.load_url(url) {
            eprintln!("mind: the web view did not load the page: {error}");
        }
    }

    /// The element that shows the web view. The element fills its parent.
    pub fn element(&self) -> AnyElement {
        self.native.clone().into_any_element()
    }
}

/// Turns WebRTC on in `view` when `on` is true, or else off, for the pages that it loads next.
/// It fails when WebKit has no switch for WebRTC, thus a page never gets WebRTC by mistake.
fn set_webrtc(view: &WryWebView, on: bool) -> Result<()> {
    // SAFETY: `view` is a live web view on the main thread, and both getters return a retained
    // object that the call does not keep.
    let preferences = unsafe { view.configuration().preferences() };
    // The switch is private in WebKit: no public API turns WebRTC off.
    let setter = sel!(_setPeerConnectionEnabled:);
    anyhow::ensure!(
        preferences.respondsToSelector(setter),
        "WebKit has no switch for WebRTC"
    );
    // SAFETY: the preferences answer the selector, which takes one `BOOL` and returns nothing.
    let () = unsafe { msg_send![&*preferences, _setPeerConnectionEnabled: Bool::new(on)] };
    Ok(())
}

/// A function that gives a refused address to `on_link` in a GPUI task. WebKit calls the
/// handlers of the web view on the main thread, maybe while GPUI uses the app, thus the task
/// waits until the app is free.
fn refused(on_link: OnLink, cx: &App) -> Rc<dyn Fn(String)> {
    let app = cx.to_async();
    Rc::new(move |url| {
        let on_link = on_link.clone();
        app.spawn(async move |cx| cx.update(|cx| on_link(url, cx)))
            .detach();
    })
}

/// The page in `page`. A panic in another thread does not change a `Page`, thus a poisoned lock
/// still holds a correct page.
fn lock(page: &Mutex<Page>) -> std::sync::MutexGuard<'_, Page> {
    page.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The answer to a request of the web view for `uri`: the HTML of `page` at an address that the
/// page may go to, and no content at the others. Each answer has the policy header.
fn respond(page: &Mutex<Page>, uri: &str) -> Response<Cow<'static, [u8]>> {
    let page = lock(page);
    let (status, body) = match (page.may_go)(uri) {
        true => (StatusCode::OK, page.html.clone().into_bytes()),
        false => (StatusCode::NOT_FOUND, Vec::new()),
    };
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "text/html; charset=utf-8")
        .header("Content-Security-Policy", page.csp)
        // Only a header that is not valid fails, and an empty answer then shows nothing.
        .body(Cow::Owned(body))
        .unwrap_or_default()
}
