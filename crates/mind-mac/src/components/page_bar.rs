//! What: the bar above the open note: its title, a lock with "Private", the time that the note
//! was last edited, and the `…` menu.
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
use jiff::{Timestamp, tz::TimeZone};

use mind_core::Page;

use crate::{
    components::{
        OnClick,
        controls::trash_item,
        page_filters,
        popup_side::{Align, dropdown},
    },
    theme::{SPACE, SPACE_XS, TOP_BAR_HEIGHT, Theme},
};

/// The time that "just now" lasts.
const JUST_NOW_SECONDS: u64 = 60;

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
            .pl(SPACE * 2.)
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

/// Whether `time_ago` gives "just now" for `then`.
pub fn is_just_now(then: SystemTime, now: SystemTime) -> bool {
    now.duration_since(then)
        .map_or(true, |since| since.as_secs() < JUST_NOW_SECONDS)
}

/// Returns how long ago `then` was, in the short form of Notion: "just now", "5m ago",
/// "3h ago". After a day, it returns the date: "Dec 3", or "Dec 3, 2025" in an earlier year.
pub fn time_ago(then: SystemTime, now: SystemTime) -> String {
    // A time in the future, from a Mac with a wrong clock, counts as now.
    let seconds = now.duration_since(then).map_or(0, |since| since.as_secs());
    match seconds {
        0..JUST_NOW_SECONDS => "just now".to_owned(),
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::{is_just_now, time_ago};

    #[test]
    fn just_now_ends_after_a_minute_and_matches_time_ago() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
        for (seconds_ago, just_now) in [(0, true), (59, true), (60, false)] {
            let then = now - Duration::from_secs(seconds_ago);
            assert_eq!(is_just_now(then, now), just_now);
            assert_eq!(time_ago(then, now) == "just now", just_now);
        }
        // A time in the future, from a wrong clock, counts as now.
        assert!(is_just_now(now + Duration::from_secs(5), now));
    }
}
