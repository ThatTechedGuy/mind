//! What: This file is responsible for the containers. A container is a view that holds state, calls
//! the services, and handles events.
//! Why: a reader finds each part of the window here, and finds its drawing-only parts in
//! `components`.
//! How: one module for each view. `main_window` is the root, and it places the others.
//! `drag_scroll`, `load`, `panel`, and `value_content` are not views: the views that scroll during a
//! drag, wait for the database, open over the window, or show a value of a database use them.

pub mod backlinks;
pub mod database;
mod drag_scroll;
pub mod editor;
pub mod library_screen;
pub mod load;
pub mod main_window;
mod page_history;
pub mod page_list;
pub mod page_menu;
mod panel;
pub mod rename_popover;
pub mod search_window;
pub mod settings;
mod shortcut_list;
pub mod sidebar;
pub mod tabs;
mod trash;
mod value_content;
pub mod value_editor;
