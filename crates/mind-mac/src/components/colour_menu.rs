//! What: the colour menu of the format toolbar: the ten text colours and the ten highlights.
//! Why: as in Notion, the user gives the selected text a colour or a highlight with the mouse.
//! The editor keeps the state, thus this part only draws.
//! How: one `RenderOnce` type with two rows of buttons from `Colour::ALL`: an "A" in each text
//! colour, and a swatch in each highlight fill of the appearance of the theme. "Default" is
//! first in each row, and it removes the colour. The menu does not take the keyboard focus.
//! Each button has the id `("colour-text", index)` or `("colour-highlight", index)`, and a label
//! such as "red text".

use gpui_kit::{App, MouseButton, TestSupportExt as _, Window, div, prelude::*};
use mind_editor::{Colour, format::Paint};

use crate::{
    components::OnPick,
    theme::{
        BORDER, CONTROL_HEIGHT, ICON_SIZE, RADIUS_CHECKBOX, RADIUS_LARGE, RADIUS_SMALL, SPACE_2XS,
        SPACE_XS, TEXT_SMALL, Theme, WEIGHT_BOLD, highlight_fill, text_colour,
    },
};

/// The colour menu.
#[derive(IntoElement)]
pub struct ColourMenu {
    /// Gives the colour that the user clicked.
    pub on_pick: OnPick<Paint>,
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
                .aria_label(match paint {
                    Paint::Text(colour) => format!("{} text", colour.name()),
                    Paint::Highlight(colour) => format!("{} highlight", colour.name()),
                })
        };
        let texts = Colour::ALL.into_iter().enumerate().map(|(index, colour)| {
            button("colour-text", index, Paint::Text(colour))
                .text_size(TEXT_SMALL)
                .font_weight(WEIGHT_BOLD)
                .text_color(text_colour(colour).unwrap_or(palette.content_primary))
                .child("A")
        });
        let highlights = Colour::ALL.into_iter().enumerate().map(|(index, colour)| {
            let swatch = div()
                .size(ICON_SIZE)
                .rounded(RADIUS_CHECKBOX)
                .border(BORDER)
                .border_color(palette.divider);
            button("colour-highlight", index, Paint::Highlight(colour)).child(match highlight_fill(
                colour, dark,
            ) {
                Some(fill) => swatch.bg(fill),
                None => swatch,
            })
        });
        let row = || div().flex().items_center();
        div()
            .id("colour-menu")
            .p(SPACE_XS)
            .flex()
            .flex_col()
            .gap(SPACE_2XS)
            .rounded(RADIUS_LARGE)
            .bg(palette.bg_elevated)
            .border(BORDER)
            .border_color(palette.divider)
            .shadow_md()
            // The text under the menu must not get the click, and the text keeps the focus.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(row().children(texts))
            .child(row().children(highlights))
            .test_support()
    }
}
