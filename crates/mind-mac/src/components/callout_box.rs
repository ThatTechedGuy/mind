//! What: This file is responsible for the box of a callout. The box has the icon and the text of
//! the callout on the fill of its colour.
//! Why: a callout shows its text in a coloured box, as in Notion. The look comes from the design
//! standard, thus it has one place.
//! How: one function. It gets the colour, the icon, and the text, and it returns the box. The
//! fill is the highlight fill of the colour in the appearance of the theme, as for highlighted
//! text. The box fills the width of the text column and grows with the text. Its label is
//! "callout", and its value is the name of the colour and the hex of the fill, for the tests.

use gpui_kit::{AnyElement, TestSupportExt as _, div, prelude::*};
use mind_editor::Colour;

use crate::theme::{
    CALLOUT_GAP, CALLOUT_PADDING, CALLOUT_PADDING_ICON, RADIUS_SMALL, highlight_fill,
};

/// The box of callout `block` with the fill of `colour`, in a dark theme for `dark`. `icon` is
/// at its left, and `text` fills the rest. The box has the id `("callout", block)`.
pub fn callout_box(
    block: usize,
    colour: Colour,
    icon: Option<AnyElement>,
    text: impl IntoElement,
    dark: bool,
) -> AnyElement {
    let fill = highlight_fill(colour, dark);
    // The value tells the tests which fill shows: the colour name and the hex of the fill.
    let value = match fill {
        Some(fill) => format!("{} {:06x}", colour.name(), u32::from(fill) >> 8),
        None => colour.name().to_owned(),
    };
    div()
        .id(("callout", block as u64))
        // `min_w_0` keeps the box in the text column when a long word wraps.
        .flex_1()
        .min_w_0()
        .flex()
        .gap(CALLOUT_GAP)
        .pl(CALLOUT_PADDING_ICON)
        .pr(CALLOUT_PADDING)
        .py(CALLOUT_PADDING)
        .rounded(RADIUS_SMALL)
        .when_some(fill, |this, fill| this.bg(fill))
        .children(icon)
        .child(text)
        .test_support()
        .aria_label("callout")
        .aria_value(value)
        .into_any_element()
}
