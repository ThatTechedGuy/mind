//! The Mac app of Mind: the editor view, the input handlers, and the layout.

mod agent;
mod blocks;
mod db;
mod drag;
mod editor;
mod find;
mod find_in_page;
mod handle;
mod help;
mod links;
mod marks;
mod shell;
mod slash;
mod sync;
mod theme;
mod toolbar;
mod window;

use std::process;

use gpui_kit::{AppContext as _, Context, Empty, IntoElement, Render, Window, WindowOptions};

/// The root view of a window. It is empty until the app shell (task 2.8).
struct Root;

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Starts the app and opens one empty window.
///
/// If the window does not open, this function reports the error and exits, because the app loop
/// gives no return value.
pub fn run() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        let opened = gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Root));
        if let Err(error) = opened {
            eprintln!("mind: the window did not open: {error:#}");
            process::exit(1);
        }
    });
}
