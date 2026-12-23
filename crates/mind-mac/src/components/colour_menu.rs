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

use gpui_kit::{App, Div, MouseButton, TestSupportExt as _, Window, div, prelude::*};
use mind_editor::{Colour, format::Paint};

use crate::{
    components::{OnPick, controls::floating_panel},
    theme::{
        BORDER, CONTROL_HEIGHT, ICON_SIZE, Palette, RADIUS_CHECKBOX, RADIUS_SMALL, SPACE_2XS,
        SPACE_XS, TEXT_SMALL, Theme, WEIGHT_BOLD, highlight_fill, text_colour,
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
        let texts = Colour::ALL.into_iter().enumerate().map(|(index, colour)| {
            colour_button(
                ("colour-text", index as u64),
                Paint::Text(colour),
                &self.on_pick,
                palette,
            )
            .text_size(TEXT_SMALL)
            .font_weight(WEIGHT_BOLD)
            .text_color(text_colour(colour).unwrap_or(palette.content_primary))
            .child("A")
        });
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
            .when(!self.fills_only, |this| {
                this.child(div().flex().items_center().children(texts))
            })
            .child(fill_row(
                self.no_fill,
                &self.on_pick,
                palette,
                theme.is_dark(),
            ))
            .test_support()
    }
}

/// The row of the ten highlight fills, or of nine with no "Default" when `no_fill` is false. The colours
/// of a choice of a database also use it.
pub fn fill_row(no_fill: bool, on_pick: &OnPick<Paint>, palette: &Palette, dark: bool) -> Div {
    let fills = Colour::ALL.into_iter().enumerate();
    let fills = fills.filter(move |&(_, colour)| no_fill || colour != Colour::Default);
    div()
        .flex()
        .items_center()
        .children(fills.map(|(index, colour)| {
            let swatch = div()
                .size(ICON_SIZE)
                .rounded(RADIUS_CHECKBOX)
                .border(BORDER)
                .border_color(palette.divider);
            colour_button(
                ("colour-highlight", index as u64),
                Paint::Highlight(colour),
                on_pick,
                palette,
            )
            .child(match highlight_fill(colour, dark) {
                Some(fill) => swatch.bg(fill),
                None => swatch,
            })
        }))
}

/// The button that gives `paint` to `on_pick`.
fn colour_button(
    id: (&'static str, u64),
    paint: Paint,
    on_pick: &OnPick<Paint>,
    palette: &Palette,
) -> impl IntoElement + Styled + ParentElement + use<> {
    let on_pick = on_pick.clone();
    let hover = palette.bg_hover;
    div()
        .id(id)
        .size(CONTROL_HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_SMALL)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_click(move |_, window, cx| on_pick(paint, window, cx))
        .test_support()
        .aria_label(paint.name())
}
