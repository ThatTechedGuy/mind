//! What: This file is responsible for the bar above the open note. The bar has the path of the note,
//! a lock with "Private", the time that the note was last edited, and the `…` menu.
//! Why: as in Notion, the bar tells the user which note this is and where it is, and holds the
//! commands for the whole note, such as "Move to trash".
//! How: a row made from the path of the note of the active tab, which the tabs container gives. The
//! path gets the room that the other parts leave. In a narrow bar, the time goes away first, and
//! then "Private", thus the user can still read the path. The time shows as "just now", "5m ago",
//! "3h ago", or a date in the time zone of the Mac. The `…` button opens a GPUI Kit menu, and "Move
//! to trash" calls back into the container.

use std::{rc::Rc, time::SystemTime};

use gpui_kit::{
    App, Pixels, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px,
};
use mind_core::{Page, PageId, time_ago};

use crate::{
    components::{
        OnClick, OnPick,
        breadcrumb::Breadcrumb,
        controls::trash_item,
        page_filters,
        popup_side::{Align, dropdown},
    },
    theme::{
        BREADCRUMB_MIN_WIDTH, CONTROL_HEIGHT, PAGE_BAR_EDITED_WIDTH, PAGE_BAR_PRIVATE_WIDTH, SPACE,
        SPACE_M, SPACE_XS, TOP_BAR_HEIGHT, Theme,
    },
};

/// What the active tab shows.
pub enum PageBarContent {
    /// No note: the bar is empty.
    Empty,
    /// The Library: the bar shows only "Library".
    Library,
    /// The path of a note, and the time of its last change. `None` while the database has not
    /// answered.
    Page(Rc<[Page]>, Option<SystemTime>),
}

/// The bar of the active tab.
#[derive(IntoElement)]
pub struct PageBar {
    /// What the active tab shows.
    pub content: PageBarContent,
    /// The width of the bar.
    pub width: Pixels,
    /// Opens a page of the path.
    pub on_open: OnPick<PageId>,
    /// Moves the note of the active tab to the Trash.
    pub on_trash: OnClick,
}

impl RenderOnce for PageBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let row = div()
            .id("page-header")
            .flex_none()
            .h(TOP_BAR_HEIGHT)
            // The parts of the path and the `…` button are boxes, thus their edges, not their text
            // and icon, are at these spaces from the edges of the bar.
            .pl(SPACE_M)
            .pr(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .text_color(palette.content_secondary)
            .test_support();
        let (path, edited) = match self.content {
            PageBarContent::Empty => return row,
            PageBarContent::Library => {
                return row.child(
                    div()
                        .id("header-title")
                        .px(SPACE_XS)
                        .text_color(palette.content_primary)
                        .child("Library")
                        .test_support()
                        .aria_label("Library"),
                );
            }
            PageBarContent::Page(path, edited) => (path, edited),
        };
        // The room without the padding, the `…` button, and the space at the two sides of the free
        // space in the middle.
        let room = self.width - theme.to_px(SPACE_M + SPACE * 3. + CONTROL_HEIGHT);
        let [private, time, least] = [
            PAGE_BAR_PRIVATE_WIDTH,
            PAGE_BAR_EDITED_WIDTH,
            BREADCRUMB_MIN_WIDTH,
        ]
        .map(|width| theme.to_px(width));
        let (private, time) = match room - least {
            free if free >= private + time => (private, time),
            free if free >= private => (private, px(0.)),
            _ => (px(0.), px(0.)),
        };
        let edited = edited.map_or_else(String::new, |edited| {
            format!("Last edited {}", time_ago(edited, SystemTime::now()))
        });
        let on_trash = self.on_trash;
        row.child(Breadcrumb {
            path,
            room: (room - private - time).max(px(0.)),
            on_open: self.on_open,
        })
        .when(private > px(0.), |row| {
            row.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(SPACE_XS)
                    .child(IconName::Lock)
                    .child("Private"),
            )
        })
        // Takes the free space, thus the rest goes to the right end.
        .child(div().flex_1())
        .when(time > px(0.), |row| {
            row.child(
                div()
                    .id("page-edited")
                    .flex_none()
                    .text_color(palette.content_tertiary)
                    .child(edited.clone())
                    .test_support()
                    .aria_label(edited),
            )
        })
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
