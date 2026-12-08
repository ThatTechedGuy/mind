//! What: the containers: the views that hold state, call the services, and handle events.
//! Why: a reader finds each part of the window here, and finds its drawing-only parts in
//! `components`.
//! How: one module for each view. `main_window` is the root, and it places the others.

pub mod editor;
#[cfg(feature = "frame-meter")]
pub mod frame_meter;
pub mod library_screen;
pub mod main_window;
pub mod page_menu;
pub mod rename_popover;
pub mod search_window;
pub mod settings;
pub mod sidebar;
pub mod tabs;
