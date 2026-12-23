//! What: This file is responsible for the containers. A container is a view that holds state, calls
//! the services, and handles events.
//! Why: a reader finds each part of the window here, and finds its drawing-only parts in
//! `components`.
//! How: one module for each view. `main_window` is the root, and it places the others.
//! `drag_scroll` is not a view: the views that scroll during a drag use it.

pub mod database;
mod drag_scroll;
pub mod editor;
pub mod library_screen;
pub mod main_window;
pub mod page_list;
pub mod page_menu;
pub mod rename_popover;
pub mod search_window;
pub mod settings;
pub mod sidebar;
pub mod tabs;
pub mod value_editor;
