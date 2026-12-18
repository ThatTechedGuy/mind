//! What: This file is responsible for the button of the language at the top left of a code block,
//! such as "Rust".
//! Why: as in Notion, the user sees the language of the colours, and a click on it opens the
//! list of the languages, thus the user picks one when the guess is wrong.
//! How: one function. It gets the name to show and the callback of a click. The editor keeps
//! the menu. The button has the id `("code-language", block)`, and its label is the name.

use gpui_kit::{MouseButton, TestSupportExt as _, div, prelude::*};

use crate::{
    components::{OnClick, controls::ControlStates as _},
    theme::{CONTROL_HEIGHT, Palette, RADIUS_SMALL, SPACE, SPACE_XS, TEXT_SMALL},
};

/// The button of the language of code block `block`, with the name `name` in the UI font `font`.
pub fn code_language(
    block: usize,
    name: &'static str,
    on_click: OnClick,
    (palette, font): (&Palette, &'static str),
) -> impl IntoElement {
    div()
        .id(("code-language", block as u64))
        .absolute()
        .top(SPACE_XS)
        .left(SPACE_XS)
        .h(CONTROL_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .rounded(RADIUS_SMALL)
        // The button is in the code, but it is a control: it does not get the mono font.
        .font_family(font)
        .text_size(TEXT_SMALL)
        .text_color(palette.content_secondary)
        .control_states(palette)
        // A click on the button does not also put the caret in the code.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(name)
        .test_support()
        .aria_label(name)
}
