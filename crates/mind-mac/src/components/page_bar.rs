//! What: the bar above the open note: its title, a lock with "Private", the time that the note
//! was made, and the `…` menu.
//! Why: as in Notion, the bar tells the user which note this is and where it is, and holds the
//! commands for the whole note, such as "Move to trash".
//! How: a row made from the note of the active tab, which the tabs container gives. The time
//! shows as "just now", "5m ago", "3h ago", or a date in the time zone of the Mac. The `…`
//! button opens a GPUI Kit menu, and "Move to trash" calls back into the container.

use std::time::SystemTime;

use gpui_kit::{
    Anchor, App, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
};
use jiff::{Timestamp, tz::TimeZone};

use mind_core::Page;

use crate::{
    components::OnClick,
    theme::{MENU_WIDTH, SPACE, SPACE_XS, TOP_BAR_HEIGHT, Theme},
};

/// What the active tab shows.
pub enum PageBarContent {
    /// No note: the bar is empty.
    Empty,
    /// The Library: the bar shows only "Library".
    Library,
    /// A note.
    Page(Page),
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
            .pl(SPACE * 2.)
            // The `…` button is a box, thus its edge, not its icon, is one space from the edge.
            .pr(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .text_color(palette.content_secondary);
        let page = match self.content {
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
            PageBarContent::Page(page) => page,
        };
        let title = match page.title() {
            "" => "Untitled",
            title => title,
        };
        let created = format!("Created {}", time_ago(page.created(), SystemTime::now()));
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
                .id("page-created")
                .flex_none()
                .text_color(palette.content_tertiary)
                .child(created.clone())
                .test_support()
                .aria_label(created),
        )
        .child(
            Button::new("page-menu")
                .ghost()
                .small()
                .icon(IconName::Ellipsis)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                    let on_trash = on_trash.clone();
                    // The width of a menu in the design standard.
                    menu.min_w(MENU_WIDTH).item(
                        // Red, as each command that deletes.
                        PopupMenuItem::new("Move to trash")
                            .icon(IconName::Trash)
                            .danger()
                            .on_click(move |_, window, cx| on_trash(window, cx)),
                    )
                }),
        )
    }
}

/// Returns how long ago `then` was, in the short form of Notion: "just now", "5m ago",
/// "3h ago". After a day, it returns the date: "Dec 3", or "Dec 3, 2025" in an earlier year.
pub fn time_ago(then: SystemTime, now: SystemTime) -> String {
    // A time in the future, from a Mac with a wrong clock, counts as now.
    let seconds = now.duration_since(then).map_or(0, |since| since.as_secs());
    match seconds {
        0..60 => "just now".to_owned(),
        60..3_600 => format!("{}m ago", seconds / 60),
        3_600..86_400 => format!("{}h ago", seconds / 3_600),
        _ => {
            let (Ok(then), Ok(now)) = (Timestamp::try_from(then), Timestamp::try_from(now)) else {
                return String::new();
            };
            let zone = TimeZone::system();
            let then = then.to_zoned_datetime(zone.clone());
            let format = if then.year() == now.to_zoned_datetime(zone).year() {
                "%b %-d"
            } else {
                "%b %-d, %Y"
            };
            then.strftime(format).to_string()
        }
    }
}
