//! What: This file is responsible for the look of a value of a database: a text, a number, a web link,
//! the chips of choices, a checkbox, and the names of linked pages.
//! Why: a table, a card of a board, and the fields of a row that is open as a page show the same values.
//! One copy keeps their look the same.
//! How: `CellContent` is a value that is ready to draw. The container makes it from the content of the
//! database, thus this part knows no ids. `cell_content` draws it on one line and cuts it at the end of
//! its box. An empty value draws nothing.

use gpui_kit::{AnyElement, Div, SharedString, assets::IconName, div, prelude::*};
use mind_editor::Colour;

use crate::theme::{
    BORDER, CHIP_HEIGHT, ICON_SIZE, Palette, RADIUS_CHECKBOX, RADIUS_HANDLE, SPACE_XS, TEXT_SMALL,
    highlight_fill,
};

/// A value that is ready to draw.
pub enum CellContent {
    /// A text, a number, or a day.
    Text(SharedString),
    /// The address of a web page.
    Link(SharedString),
    /// The names and the colours of choices.
    Chips(Vec<(SharedString, Colour)>),
    /// The titles of linked pages.
    Pages(Vec<SharedString>),
    /// A checkbox, checked or not.
    Check(bool),
}

/// Draws `content` on one line, in the colours of `palette`. `dark` is true in a dark theme.
pub fn cell_content(content: CellContent, palette: &Palette, dark: bool) -> AnyElement {
    let line = || {
        div()
            .flex()
            .items_center()
            .gap(SPACE_XS)
            .min_w_0()
            .overflow_hidden()
    };
    match content {
        CellContent::Text(text) => div().min_w_0().truncate().child(text).into_any_element(),
        CellContent::Link(address) => div()
            .min_w_0()
            .truncate()
            .underline()
            .text_color(palette.content_secondary)
            .child(address)
            .into_any_element(),
        CellContent::Chips(chips) => line()
            .children(
                chips
                    .into_iter()
                    .map(|(name, colour)| choice_chip(name, colour, palette, dark)),
            )
            .into_any_element(),
        CellContent::Pages(titles) => line()
            .children(titles.into_iter().map(|title| {
                div()
                    .flex_none()
                    .underline()
                    .text_decoration_color(palette.content_tertiary)
                    .child(title)
            }))
            .into_any_element(),
        CellContent::Check(checked) => check_mark(checked, palette).into_any_element(),
    }
}

/// The chip of a choice: its name on the highlight fill of its colour.
pub fn choice_chip(name: SharedString, colour: Colour, palette: &Palette, dark: bool) -> Div {
    div()
        .flex_none()
        .max_w_full()
        .h(CHIP_HEIGHT)
        .px(SPACE_XS)
        .flex()
        .items_center()
        .rounded(RADIUS_HANDLE)
        // A choice with no colour is grey, thus each choice has the look of a chip.
        .bg(highlight_fill(colour, dark).unwrap_or(palette.bg_hover))
        .text_color(palette.content_primary)
        .child(div().min_w_0().truncate().child(name))
}

/// The box of a checkbox value. The cell takes the click, thus the box has no click of its own.
fn check_mark(checked: bool, palette: &Palette) -> Div {
    let mark = div()
        .flex_none()
        .size(ICON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_CHECKBOX);
    match checked {
        true => mark
            .bg(palette.accent)
            .text_color(palette.on_accent)
            // An icon takes the text size of its parent as its size.
            .child(div().text_size(TEXT_SMALL).child(IconName::Check)),
        false => mark.border(BORDER).border_color(palette.content_tertiary),
    }
}
