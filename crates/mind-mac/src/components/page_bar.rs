//! What: This file is responsible for the bar above the open note. The bar has the back and forward
//! arrows, the path of the note, a lock with "Private", the time that the note was last edited, and
//! the `…` menu.
//! Why: as in Notion, the bar tells the user which note this is and where it is, goes back to the
//! note before it, and holds the commands for the whole note, such as "Page history" and "Move to
//! trash".
//! How: a row made from the path of the note of the active tab, which the tabs container gives. The
//! path gets the room that the other parts leave. In a narrow bar, the time goes away first, and
//! then "Private", thus the user can still read the path. The arrows also show for the Library and in
//! an empty tab, thus they stay at one place. They go away only in a bar with no room for them and
//! the `…` button, next to a wide side peek. An arrow with no place to go to is disabled. The time
//! shows as "just now", "5m ago", "3h ago", or a date in the time zone of the Mac. The `…` button opens a GPUI Kit menu, and "Move to trash" calls back into the container.

use std::{rc::Rc, time::SystemTime};

use gpui_kit::{
    App, Pixels, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Disableable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px,
};
use mind_core::{HistoryStep, Page, PageId, time_ago};

use crate::{
    components::{
        OnClick, OnPick,
        breadcrumb::Breadcrumb,
        controls::{history_item, trash_item},
        page_filters,
        popup_side::{Align, dropdown},
    },
    theme::{
        BREADCRUMB_MIN_WIDTH, CONTROL_HEIGHT, PAGE_BAR_ARROWS_WIDTH, PAGE_BAR_EDITED_WIDTH,
        PAGE_BAR_PRIVATE_WIDTH, SPACE, SPACE_M, SPACE_XS, TOP_BAR_HEIGHT, Theme,
    },
};

/// What the active tab shows.
pub enum PageBarContent {
    /// No note: the bar shows only the arrows.
    Empty,
    /// The Library: the bar shows only the arrows and "Library".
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
    /// Whether the tab has a place to go back to.
    pub can_go_back: bool,
    /// Whether the tab has a place to go forward to.
    pub can_go_forward: bool,
    /// Goes back or forward in the history of the tab.
    pub on_go: OnPick<HistoryStep>,
    /// Opens a page of the path.
    pub on_open: OnPick<PageId>,
    /// Opens the history of the note. `None` for a database, whose history has only its title.
    pub on_history: Option<OnClick>,
    /// Moves the note of the active tab to the Trash.
    pub on_trash: OnClick,
}

impl RenderOnce for PageBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        // The room without the padding, the `…` button, and the space before it.
        let room = self.width - theme.to_px(SPACE_M + SPACE * 2. + CONTROL_HEIGHT);
        let arrows = theme.to_px(PAGE_BAR_ARROWS_WIDTH);
        let has_arrows = room >= arrows;
        let room = if has_arrows { room - arrows } else { room };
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
            .when(has_arrows, |row| row.child(self.arrows()))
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
        let (on_history, on_trash) = (self.on_history, self.on_trash);
        row.child(
            div()
                // Takes the free space, thus the rest goes to the right end.
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(SPACE)
                .child(Breadcrumb {
                    path,
                    room: (room - private - time).max(px(0.)),
                    on_open: self.on_open,
                })
                .when(private > px(0.), |row| row.child(private_label())),
        )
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
                let (on_history, on_trash) = (on_history.clone(), on_trash.clone());
                page_filters::menu(menu, cx)
                    .when_some(on_history, |menu, on_history| {
                        menu.item(history_item(palette, move |_, window, cx| {
                            on_history(window, cx)
                        }))
                    })
                    .item(trash_item(palette, move |_, window, cx| {
                        on_trash(window, cx)
                    }))
            },
        ))
    }
}

impl PageBar {
    /// The back and forward arrows. An arrow with no place to go to is disabled.
    fn arrows(&self) -> impl IntoElement + use<> {
        let arrow = |id, icon, tooltip, step, enabled: bool| {
            let on_go = self.on_go.clone();
            Button::new(id)
                .ghost()
                .small()
                .icon(icon)
                .tooltip(tooltip)
                .disabled(!enabled)
                .on_click(move |_, window, cx| on_go(step, window, cx))
        };
        let (back, forward) = (HistoryStep::Back, HistoryStep::Forward);
        let (left, right) = (IconName::ArrowLeft, IconName::ArrowRight);
        div()
            .flex_none()
            .flex()
            .gap(SPACE_XS)
            .child(arrow("go-back", left, "Back", back, self.can_go_back))
            .child(arrow(
                "go-forward",
                right,
                "Forward",
                forward,
                self.can_go_forward,
            ))
    }
}

/// The lock and "Private". Each page is private, because Mind has one user.
fn private_label() -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(SPACE_XS)
        .child(IconName::Lock)
        .child("Private")
}
