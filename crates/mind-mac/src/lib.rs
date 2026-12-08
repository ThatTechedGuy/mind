//! What: the Mac app of Mind. It draws the notes and sends the commands of the user.
//! Why: a library, not only a program, lets the end-to-end tests open the real window.
//! How: one module for each part of the window. `app` starts the app and joins the parts.

// The GPUI derive macros write `gpui::` paths. This alias gives that name to GPUI Kit.
extern crate gpui_kit as gpui;

pub mod app;
pub mod editor_view;
#[cfg(feature = "frame-meter")]
pub mod frame_meter;
pub mod library;
pub mod library_screen;
pub mod note_icon;
pub mod page;
pub mod search_window;
pub mod settings;
pub mod sidebar;
pub mod theme;
