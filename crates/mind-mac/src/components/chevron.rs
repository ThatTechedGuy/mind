//! What: This file is responsible for the chevron of a part that opens and closes, such as a
//! toggle in a note or a page in the sidebar.
//! Why: the design standard gives all of them one look and one turn. One copy keeps them the
//! same.
//! How: a function that returns a box with the icon in its centre. The chevron points right while
//! the part is closed, and down while it is open. A spring turns it, and a chevron that comes on
//! the screen shows at its place with no turn. The caller adds the click.

use std::f32::consts::FRAC_PI_2;

use gpui_kit::{
    AnimationExt as _, Div, ElementId, SpringAnimation, Transformation, assets::IconName, div,
    prelude::*, radians, svg,
};

use crate::theme::{CHEVRON_SIZE, CHEVRON_TURN, ICON_SIZE, Palette, RADIUS_HANDLE};

/// The chevron of a part that is `open` or closed. The spring keeps its state under `id`, thus
/// the id must belong to the part and not to its place on the screen.
pub fn chevron(id: impl Into<ElementId>, open: bool, palette: &Palette) -> Div {
    // A quarter turn from right to down, as a value from 0 to 1.
    let turn = SpringAnimation::new(CHEVRON_TURN).to(if open { 1. } else { 0. });
    div()
        .flex_none()
        .size(ICON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_HANDLE)
        .hover(|style| style.bg(palette.bg_hover))
        .child(
            svg()
                .path(IconName::ChevronRight.path())
                .size(CHEVRON_SIZE)
                .text_color(palette.content_secondary)
                .with_spring(id, turn, |icon, turn| {
                    icon.with_transformation(Transformation::rotate(radians(turn * FRAC_PI_2)))
                }),
        )
}
