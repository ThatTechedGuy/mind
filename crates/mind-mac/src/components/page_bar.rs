//! What: This file is responsible for the bar above the open note. The bar has the title, a lock
//! with "Private", the time that the note was last edited, and the `…` menu.
//! Why: as in Notion, the bar tells the user which note this is and where it is, and holds the
//! commands for the whole note, such as "Move to trash".
//! How: a row made from the note of the active tab, which the tabs container gives. The time
//! shows as "just now", "5m ago", "3h ago", or a date in the time zone of the Mac. The `…`
//! button opens a GPUI Kit menu, and "Move to trash" calls back into the container.

use std::time::SystemTime;

use gpui_kit::{
    App, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
};
use mind_core::{Page, time_ago};

use crate::{
    components::{
        OnClick,
        controls::trash_item,
        page_filters,
        popup_side::{Align, dropdown},
    },
    theme::{SPACE, SPACE_L, SPACE_XS, TOP_BAR_HEIGHT, Theme},
};

/// What the active tab shows.
pub enum PageBarContent {
    /// No note: the bar is empty.
    Empty,
    /// The Library: the bar shows only "Library".
    Library,
    /// A note, and the time of its last change. `None` while the database has not answered.
    Page(Page, Option<SystemTime>),
}

/// The bar of the active tab.
#[derive(IntoElement)]
pub struct PageBar {
    /// What the active tab shows.
    pub content: PageBarContent,
    /// Moves the note of the active tab to the Trash.
    pub on_trash: OnClick,
}

impl RenderOnce for PageBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let row = div()
            .id("page-header")
            .flex_none()
            .h(TOP_BAR_HEIGHT)
            .pl(SPACE_L)
            // The `…` button is a box, thus its edge, not its icon, is one space from the edge.
            .pr(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .text_color(palette.content_secondary);
        let (page, edited) = match self.content {
            PageBarContent::Empty => return row,
            PageBarContent::Library => {
                return row.child(
                    div()
                        .id("header-title")
                        .text_color(palette.content_primary)
                        .child("Library")
                        .test_support()
                        .aria_label("Library"),
                );
            }
            PageBarContent::Page(page, edited) => (page, edited),
        };
        let title = super::shown_title(page.title());
        let edited = edited.map_or_else(String::new, |edited| {
            format!("Last edited {}", time_ago(edited, SystemTime::now()))
        });
        let on_trash = self.on_trash;
        row.child(
            div()
                .id("header-title")
                .min_w_0()
                .truncate()
                .text_color(palette.content_primary)
                .child(title.to_owned())
                .test_support()
                .aria_label(title.to_owned()),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(SPACE_XS)
                .child(IconName::Lock)
                .child("Private"),
        )
        // Takes the free space, thus the rest goes to the right end.
        .child(div().flex_1())
        .child(
            div()
                .id("page-edited")
                .flex_none()
                .text_color(palette.content_tertiary)
                .child(edited.clone())
                .test_support()
                .aria_label(edited),
        )
        .child(dropdown(
            "page-menu",
            Button::new("page-menu")
                .ghost()
                .small()
                .icon(IconName::Ellipsis),
            Align::Right,
            move |menu, _, cx| {
                let on_trash = on_trash.clone();
                page_filters::menu(menu, cx).item(trash_item(palette, move |_, window, cx| {
                    on_trash(window, cx)
                }))
            },
        ))
    }
}
