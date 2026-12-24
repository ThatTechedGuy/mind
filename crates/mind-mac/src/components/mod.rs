//! What: This file is responsible for the components. A component is a part of the window that
//! draws only what it gets, as props.
//! Why: a component has no state and calls no service, thus it is easy to read and to change.
//! A container gives it the data and the callbacks.
//! How: each one is a `RenderOnce` type, or a function that returns elements. A component
//! calls back into its container with an `OnClick`, an `OnTab` for one tab of a row, an
//! `OnPick` that gives a value, such as the pick in a menu, or a plain closure that the
//! container makes with `cx.listener`.

pub mod artifact_bar;
pub mod artifact_frame;
pub mod assistants_form;
pub mod backlinks;
pub mod block_handle;
pub mod block_marker;
pub mod breadcrumb;
pub mod callout_box;
pub mod change_bar;
pub mod chevron;
pub mod code_language;
pub mod colour_menu;
pub mod controls;
pub mod database_board;
pub mod database_cell;
pub mod database_settings;
pub mod database_table;
pub mod drop_line;
pub mod find_bar;
pub mod format_toolbar;
pub mod icon_picker;
pub mod image_frame;
pub mod library_table;
pub mod library_toolbar;
pub mod link_field;
pub mod link_menu;
pub mod met_list;
pub mod note_icon;
pub mod option_row;
pub mod page_bar;
pub mod page_filters;
pub mod page_row;
pub mod panel_row;
pub mod paper_fonts;
pub mod popup_side;
pub mod profile_form;
pub mod resize_edge;
pub mod row_field;
pub mod scroll_fades;
pub mod search_parts;
pub mod settings_tab;
pub mod sidebar_parts;
pub mod slash_menu;
pub mod sync_form;
pub mod sync_status;
pub mod tab_bar;
pub mod tab_strip;
pub mod table_cell;
pub mod table_controls;
pub mod theme_cards;
pub mod undo_toast;
pub mod wait_message;

use std::rc::Rc;

use gpui_kit::{App, Window, assets::IconName};

/// A callback for a click in a component. The container makes it from a weak handle to itself,
/// thus the component does not keep the container alive.
pub type OnClick = Rc<dyn Fn(&mut Window, &mut App)>;

/// A callback that gives a value to the container, such as the pick in a menu.
pub type OnPick<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// The icon of the Library: books on a shelf. The sidebar row and the tab of the Library show it.
pub const LIBRARY_ICON: IconName = IconName::LibraryBig;

/// The word for a note with no title. Each list, tab, and placeholder shows it.
pub const UNTITLED: &str = "Untitled";

/// The title of a note as the views show it: "Untitled" for an empty title.
pub fn shown_title(title: &str) -> &str {
    if title.is_empty() { UNTITLED } else { title }
}
