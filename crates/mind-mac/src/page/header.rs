//! What: the bar above the open note: its title, a lock with "Private", the time that the note
//! was made, and the `…` menu.
//! Why: as in Notion, the bar tells the user which note this is and where it is, and holds the
//! commands for the whole note, such as "Move to trash".
//! How: a row made from the note of the active tab. The time shows as "just now", "5m ago",
//! "3h ago", or a date in the time zone of the Mac. The `…` button opens a GPUI Kit menu.

use std::time::SystemTime;

use gpui_kit::{
    Anchor, Context, TestSupportExt as _,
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

use super::PageView;
use crate::theme::{MENU_WIDTH, SPACE, SPACE_XS, TOP_BAR_HEIGHT, Theme};

impl PageView {
    /// The bar of the active tab. The tab of the Library shows only "Library". A tab with no
    /// note has an empty bar.
    pub(super) fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
        let tab = &self.tabs[self.active];
        if tab.library_screen.is_some() {
            return row.child(
                div()
                    .id("header-title")
                    .text_color(palette.content_primary)
                    .child("Library")
                    .test_support()
                    .aria_label("Library"),
            );
        }
        let Some(page) = &tab.page else {
            return row;
        };
        let title = match page.title() {
            "" => "Untitled",
            title => title,
        };
        let created = format!("Created {}", time_ago(page.created(), SystemTime::now()));
        // The menu calls back into this view. A weak handle does not keep the view alive.
        let view = cx.entity().downgrade();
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
                    let view = view.clone();
                    // The width of a menu in the design standard.
                    menu.min_w(MENU_WIDTH).item(
                        // Red, as each command that deletes.
                        PopupMenuItem::new("Move to trash")
                            .icon(IconName::Trash)
                            .danger()
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |this, cx| this.trash_active(cx));
                            }),
                    )
                }),
        )
    }
}

/// Returns how long ago `then` was, in the short form of Notion: "just now", "5m ago",
/// "3h ago". After a day, it returns the date: "Dec 3", or "Dec 3, 2025" in an earlier year.
pub(crate) fn time_ago(then: SystemTime, now: SystemTime) -> String {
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
