//! What: This file is responsible for the parts that the search window and the Library share to
//! sort and filter pages. These parts are the choices of Sort and of the Date filter, their menus,
//! and the title of a page with the letters of the search in bold.
//! Why: both lists show the same pages in the same ways. One copy of each choice and each menu
//! keeps them the same.
//! How: constants for the choices, and functions that fill a GPUI Kit menu. A click on an item
//! calls the callback that the container gives, with the choice. A click on the selected choice
//! of a filter gives `None`, which clears that filter.

use std::ops::Range;

use gpui_kit::{
    AnyElement, App, HighlightStyle, SharedString, StyledText,
    component::menu::{PopupMenu, PopupMenuItem},
    div,
    prelude::*,
};
use mind_core::{DateChoice, Direction, PageOrder, PageRow};

use crate::{
    components::OnPick,
    theme::{MENU_WIDTH, Palette, Theme, WEIGHT_BOLD},
};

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

/// The label of the Sort button: "Sort" with no pick, or "Sort: Title: A to Z".
pub fn sort_button_label(order: Option<PageOrder>) -> String {
    match order.and_then(sort_label) {
        Some(label) => format!("Sort: {label}"),
        None => "Sort".to_owned(),
    }
}

/// The label of a choice of the Date filter in the menus.
pub fn date_label(choice: DateChoice) -> &'static str {
    match choice {
        DateChoice::Today => "Today",
        DateChoice::LastWeek => "Last 7 days",
        DateChoice::LastMonth => "Last 30 days",
    }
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
            PopupMenuItem::new(date_label(choice))
                .checked(checked)
                .on_click(move |_, window, cx| on_pick((!checked).then_some(choice), window, cx)),
        )
    })
}

/// A menu of the width of the design standard.
pub fn menu(menu: PopupMenu, cx: &App) -> PopupMenu {
    menu.min_w(Theme::global(cx).to_px(MENU_WIDTH))
}

/// The title of a row, with the letters that match the search text in bold.
pub fn title_text(row: &PageRow, palette: &Palette) -> AnyElement {
    let title = row.page().title();
    if title.is_empty() {
        return div()
            .text_color(palette.content_tertiary)
            .child(super::UNTITLED)
            .into_any_element();
    }
    matched_text(title, row.highlights(), palette)
}

/// `text` with the parts `matches`, which match the search text, in bold.
pub fn matched_text(text: &str, matches: &[Range<usize>], palette: &Palette) -> AnyElement {
    let bold = HighlightStyle {
        font_weight: Some(WEIGHT_BOLD),
        color: Some(palette.content_primary.into()),
        ..HighlightStyle::default()
    };
    StyledText::new(SharedString::from(text.to_owned()))
        .with_highlights(matches.iter().map(|range| (range.clone(), bold)))
        .into_any_element()
}
