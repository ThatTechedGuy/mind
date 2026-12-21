//! What: This file is responsible for the colour menu. The menu of the format toolbar has the ten
//! text colours and the ten highlights. The menu of a callout or of cells has only the fills.
//! Why: as in Notion, the user gives the selected text a colour or a highlight with the mouse,
//! and gives a callout or cells of a table a fill. The editor keeps the state, thus this part
//! only draws.
//! How: one `RenderOnce` type with two rows of buttons from `Colour::ALL`: an "A" in each text
//! colour, and a swatch in each highlight fill of the appearance of the theme. "Default" is first
//! in each row, and it removes the colour. With `fills_only`, the menu has only the swatches. With
//! `no_fill` false, the fills have no "Default", because each callout has a fill. The menu does not
//! take the keyboard focus. Each button has the id `("colour-text", index)` or
//! `("colour-highlight", index)`, with the index in `Colour::ALL`, and a label such as "red text".

use gpui_kit::{App, MouseButton, TestSupportExt as _, Window, div, prelude::*};
use mind_editor::{Colour, format::Paint};

use crate::{
    components::{OnPick, controls::floating_panel},
    theme::{
        BORDER, CONTROL_HEIGHT, ICON_SIZE, RADIUS_CHECKBOX, RADIUS_SMALL, SPACE_2XS, SPACE_XS,
        TEXT_SMALL, Theme, WEIGHT_BOLD, highlight_fill, text_colour,
    },
};

/// The colour menu.
#[derive(IntoElement)]
pub struct ColourMenu {
    /// Gives the colour that the user clicked.
    pub on_pick: OnPick<Paint>,
    /// True to show only the fills, with no text colours.
    pub fills_only: bool,
    /// True to show "Default" in the fills, which removes the fill or the highlight. A callout
    /// always has a fill, thus its menu has no "Default".
    pub no_fill: bool,
}

impl RenderOnce for ColourMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let dark = theme.is_dark();
        let button = |id: &'static str, index: usize, paint: Paint| {
            let on_pick = self.on_pick.clone();
            div()
                .id((id, index as u64))
                .size(CONTROL_HEIGHT)
                .flex()
                .items_center()
                .justify_center()
                .rounded(RADIUS_SMALL)
                .cursor_pointer()
                .hover(|style| style.bg(palette.bg_hover))
                .on_click(move |_, window, cx| on_pick(paint, window, cx))
                .test_support()
                .aria_label(paint.name())
        };
        let texts = Colour::ALL.into_iter().enumerate().map(|(index, colour)| {
            button("colour-text", index, Paint::Text(colour))
                .text_size(TEXT_SMALL)
                .font_weight(WEIGHT_BOLD)
                .text_color(text_colour(colour).unwrap_or(palette.content_primary))
                .child("A")
        });
        let (fills_only, no_fill) = (self.fills_only, self.no_fill);
        let highlights = Colour::ALL.into_iter().enumerate();
        let highlights = highlights
            .filter(move |&(_, colour)| no_fill || colour != Colour::Default)
            .map(|(index, colour)| {
                let swatch = div()
                    .size(ICON_SIZE)
                    .rounded(RADIUS_CHECKBOX)
                    .border(BORDER)
                    .border_color(palette.divider);
                button("colour-highlight", index, Paint::Highlight(colour)).child(
                    match highlight_fill(colour, dark) {
                        Some(fill) => swatch.bg(fill),
                        None => swatch,
                    },
                )
            });
        let row = || div().flex().items_center();
        floating_panel("colour-menu", palette)
            .p(SPACE_XS)
            .flex()
            .flex_col()
            .gap(SPACE_2XS)
            // The text under the menu must not get the click, and the text keeps the focus.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .when(!fills_only, |this| this.child(row().children(texts)))
            .child(row().children(highlights))
            .test_support()
    }
}
