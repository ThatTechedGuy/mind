//! What: This file is responsible for the icon of a page in a row. It draws the own icon of the
//! page, such as an emoji or a line icon. When the page has none, it draws the page icon.
//! Why: the rows of the sidebar and the rename popover show the icon of a note in the same box,
//! thus all the titles line up.
//! How: a function that returns a box of one width with a `NoteIcon` or the page icon in it.

use gpui_kit::{AnyElement, ElementId, TestSupportExt as _, assets::IconName, div, prelude::*};
use mind_core::Page;

use crate::{components::note_icon::NoteIcon, theme::TEXT_BODY};

/// The icon of `page` in a row: its own icon, such as an emoji or a line icon, or the
/// page icon when it has none, as in Notion. A database has its own icon there. The tests read the
/// icon from the label of the element `id`.
pub fn page_icon(page: &Page, id: impl Into<ElementId>) -> AnyElement {
    // An emoji is wider than the page icon. A box of one width keeps all the titles in line.
    let icon = div()
        .id(id)
        .flex_none()
        .w(TEXT_BODY)
        // Without this, the box gets as wide as the emoji.
        .min_w_0()
        .flex()
        .justify_center()
        .text_size(TEXT_BODY);
    match page.icon() {
        Some(value) => icon
            .child(NoteIcon::new(value.to_owned(), TEXT_BODY))
            .test_support()
            .aria_label(value.to_owned())
            .into_any_element(),
        None => icon
            .child(match page.is_database() {
                true => IconName::Database,
                false => IconName::FileText,
            })
            .test_support()
            .aria_label("")
            .into_any_element(),
    }
}
