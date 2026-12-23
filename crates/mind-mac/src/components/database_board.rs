//! What: This file is responsible for the parts of a board view of a database: a column, its header, and a
//! card.
//! Why: these parts only draw what the container gives. The container keeps the rows, the selected card,
//! and the drag.
//! How: functions that return GPUI elements, with the sizes of the design standard. A card has the title of
//! its row, and a line for each value. The selected card has the focus ring. A card that moves is pale
//! at its old place, and follows the pointer as a `CardImage`.

use gpui_kit::{
    AnyElement, Context, Div, ElementId, SharedString, Stateful, Window, div, prelude::*,
};

use crate::{
    components::{
        UNTITLED,
        database_cell::{CellContent, cell_content},
    },
    theme::{
        BOARD_COLUMN_WIDTH, BORDER, CARD_PADDING, LINE_UI, Palette, RADIUS_LARGE, SPACE, SPACE_XS,
        TABLE_ROW_HEIGHT, TEXT_SMALL, TEXT_UI, Theme, WEIGHT_MEDIUM,
    },
};

/// A column of a board, as high as its room. The caller adds the header and the cards.
pub fn board_column(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(BOARD_COLUMN_WIDTH)
        .h_full()
        .flex()
        .flex_col()
        .rounded(RADIUS_LARGE)
}

/// The header of a column: its choice, the number of its cards, and the button `add`.
pub fn board_header(
    value: AnyElement,
    count: usize,
    add: impl IntoElement,
    palette: &Palette,
) -> Div {
    div()
        .flex_none()
        .h(TABLE_ROW_HEIGHT)
        .px(SPACE_XS)
        .flex()
        .items_center()
        .gap(SPACE)
        .font_weight(WEIGHT_MEDIUM)
        .child(value)
        .child(
            div()
                .flex_1()
                .text_size(TEXT_SMALL)
                .text_color(palette.content_tertiary)
                .child(count.to_string()),
        )
        .child(add)
}

/// A card with `title`, which can be an input, and the values `values`. `selected` is true for the card
/// with the keys. The caller adds the clicks and the drag.
pub fn board_card(
    id: impl Into<ElementId>,
    title: AnyElement,
    values: Vec<CellContent>,
    selected: bool,
    palette: &Palette,
    dark: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .w_full()
        .p(CARD_PADDING)
        .flex()
        .flex_col()
        .gap(SPACE_XS)
        .rounded(RADIUS_LARGE)
        .bg(palette.bg_elevated)
        .border(BORDER)
        .border_color(palette.divider)
        .shadow_sm()
        .cursor_pointer()
        .child(div().w_full().font_weight(WEIGHT_MEDIUM).child(title))
        .children(values.into_iter().map(|value| {
            div()
                .w_full()
                .text_size(TEXT_SMALL)
                .child(cell_content(value, palette, dark))
        }))
        // The ring takes no room, thus the card does not move.
        .when(selected, |card| {
            card.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(RADIUS_LARGE)
                    .border_2()
                    .border_color(palette.focus_ring),
            )
        })
}

/// The title of a card, or "Untitled" in a pale colour.
pub fn card_title(title: &str, palette: &Palette) -> Div {
    let line = div().w_full().line_clamp(2);
    match title.is_empty() {
        true => line.text_color(palette.content_tertiary).child(UNTITLED),
        false => line.child(SharedString::from(title.to_owned())),
    }
}

/// The image of a card under the pointer while it moves.
pub struct CardImage(pub String);

impl Render for CardImage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let title = card_title(&self.0, palette).into_any_element();
        div()
            .w(BOARD_COLUMN_WIDTH)
            .font_family(theme.fonts().ui)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .text_color(palette.content_primary)
            .child(board_card(
                "card-image",
                title,
                Vec::new(),
                false,
                palette,
                theme.is_dark(),
            ))
    }
}
