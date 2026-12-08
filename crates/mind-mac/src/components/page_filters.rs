//! What: the parts that the search window and the Library share to sort and filter pages: the
//! choices of Sort and of the Date filter, the menus of Sort, Date, and Created by, the name of
//! a person in a menu, and the title of a page with the letters of the search in bold.
//! Why: both lists show the same pages in the same ways. One copy of each choice and each menu
//! keeps them the same.
//! How: constants for the choices, and functions that fill a GPUI Kit menu. A click on an item
//! calls the callback that the container gives, with the choice. A click on the selected choice
//! of a filter gives `None`, which clears that filter.

use std::time::{Duration, SystemTime};

use gpui_kit::{
    AnyElement, HighlightStyle, SharedString, StyledText,
    component::menu::{PopupMenu, PopupMenuItem},
    div,
    prelude::*,
};
use jiff::{Timestamp, tz::TimeZone};
use mind_core::{Direction, PageOrder, PageRow, Person, PersonId};

use crate::{
    components::OnPick,
    theme::{MENU_WIDTH, Palette, WEIGHT_BOLD},
};

/// One day. A day with a change of daylight saving time is an hour longer or shorter, thus a
/// page near midnight on that day can go into the group next to its own.
pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The choices of Sort, in the order of its menu, with their labels.
pub const SORTS: [(PageOrder, &str); 9] = [
    (PageOrder::BestMatch, "Best match"),
    (PageOrder::Title(Direction::Ascending), "Title: A to Z"),
    (PageOrder::Title(Direction::Descending), "Title: Z to A"),
    (
        PageOrder::Edited(Direction::Descending),
        "Last edited: Newest first",
    ),
    (
        PageOrder::Edited(Direction::Ascending),
        "Last edited: Oldest first",
    ),
    (
        PageOrder::Created(Direction::Descending),
        "Created: Newest first",
    ),
    (
        PageOrder::Created(Direction::Ascending),
        "Created: Oldest first",
    ),
    (
        PageOrder::Visited(Direction::Descending),
        "Last visited: Newest first",
    ),
    (
        PageOrder::Visited(Direction::Ascending),
        "Last visited: Oldest first",
    ),
];

/// The label of `order` in the Sort menu.
pub fn sort_label(order: PageOrder) -> Option<&'static str> {
    SORTS
        .iter()
        .find(|(choice, _)| *choice == order)
        .map(|(_, label)| *label)
}

/// A choice of the Date filter: pages changed since this time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateChoice {
    /// Since the start of today.
    Today,
    /// Today and the 6 days before it.
    LastWeek,
    /// Today and the 29 days before it.
    LastMonth,
}

impl DateChoice {
    /// The choices, in the order of the menu.
    pub const ALL: [DateChoice; 3] = [Self::Today, Self::LastWeek, Self::LastMonth];

    /// The label of the choice in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::LastWeek => "Last 7 days",
            Self::LastMonth => "Last 30 days",
        }
    }

    /// The start of the range, from the start of today in the time zone of the Mac.
    pub fn since(self, today: SystemTime) -> SystemTime {
        let days = match self {
            Self::Today => 0,
            Self::LastWeek => 6,
            Self::LastMonth => 29,
        };
        today - DAY * days
    }
}

/// The start of today in the time zone of the Mac.
pub fn start_of_today() -> SystemTime {
    Timestamp::now()
        .to_zoned_datetime(TimeZone::system())
        .start_of_day()
        .ok()
        .and_then(|start| SystemTime::try_from(start.timestamp()).ok())
        .unwrap_or_else(SystemTime::now)
}

/// The name that the menus show for a person. A person with no name yet is "You", because
/// Mind has one user.
pub fn name_of(person: &Person) -> String {
    match person.name() {
        "" => "You".to_owned(),
        name => name.to_owned(),
    }
}

/// The people of the Created by menu: their ids and the names that the menu shows.
pub fn people_choices(people: &[Person]) -> Vec<(PersonId, String)> {
    people
        .iter()
        .map(|person| (person.id(), name_of(person)))
        .collect()
}

/// Adds the Sort choices to `menu`, with a check on `current`. A pick gives its order.
pub fn sort_items(menu: PopupMenu, current: PageOrder, on_pick: &OnPick<PageOrder>) -> PopupMenu {
    SORTS.iter().fold(menu, |menu, &(order, label)| {
        let on_pick = on_pick.clone();
        menu.item(
            PopupMenuItem::new(label)
                .checked(order == current)
                .on_click(move |_, window, cx| on_pick(order, window, cx)),
        )
    })
}

/// Adds the Date choices to `menu`, with a check on `current`. A pick gives its choice, or
/// `None` for a click on the checked choice.
pub fn date_items(
    menu: PopupMenu,
    current: Option<DateChoice>,
    on_pick: &OnPick<Option<DateChoice>>,
) -> PopupMenu {
    DateChoice::ALL.iter().fold(menu, |menu, &choice| {
        let on_pick = on_pick.clone();
        let checked = current == Some(choice);
        menu.item(
            PopupMenuItem::new(choice.label())
                .checked(checked)
                .on_click(move |_, window, cx| on_pick((!checked).then_some(choice), window, cx)),
        )
    })
}

/// Adds the people to `menu`, with a check on `current`. A pick gives the person, or `None` for
/// a click on the checked person.
pub fn person_items(
    menu: PopupMenu,
    people: &[(PersonId, String)],
    current: Option<PersonId>,
    on_pick: &OnPick<Option<PersonId>>,
) -> PopupMenu {
    people.iter().fold(menu, |menu, (id, name)| {
        let (on_pick, id) = (on_pick.clone(), *id);
        let checked = current == Some(id);
        menu.item(
            PopupMenuItem::new(name.clone())
                .checked(checked)
                .on_click(move |_, window, cx| on_pick((!checked).then_some(id), window, cx)),
        )
    })
}

/// A menu of the width of the design standard.
pub fn menu(menu: PopupMenu) -> PopupMenu {
    menu.min_w(MENU_WIDTH)
}

/// The title of a row, with the letters that match the search text in bold.
pub fn title_text(row: &PageRow, palette: &Palette) -> AnyElement {
    let title = row.page().title();
    if title.is_empty() {
        return div()
            .text_color(palette.content_tertiary)
            .child("Untitled")
            .into_any_element();
    }
    let bold = HighlightStyle {
        font_weight: Some(WEIGHT_BOLD),
        color: Some(palette.content_primary.into()),
        ..HighlightStyle::default()
    };
    StyledText::new(SharedString::from(title.to_owned()))
        .with_highlights(row.highlights().iter().map(|range| (range.clone(), bold)))
        .into_any_element()
}
