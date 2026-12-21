//! What: This file is responsible for the drop line of a drag. The line shows where the dragged
//! part goes at the mouse up.
//! Why: a drag of a block, of a row of a table, and of a column of a table show the place of the
//! drop with the same line. The look has one place, thus the drags look the same.
//! How: one function. The caller gives the bounds of the line in the coordinates of its
//! `relative` parent: a wide and thin box for a horizontal line, or a high and thin box for a
//! vertical line. The line has the accent colour and round ends.

use gpui_kit::{
    AnyElement, Bounds, ElementId, Pixels, SharedString, TestSupportExt as _, div, prelude::*,
};

use crate::theme::Palette;

/// The drop line in `bounds`, with the id `id` and the label `label`, such as the depth of the
/// drop.
pub fn drop_line(
    id: impl Into<ElementId>,
    bounds: Bounds<Pixels>,
    label: impl Into<SharedString>,
    palette: &Palette,
) -> AnyElement {
    let thick = bounds.size.width.min(bounds.size.height);
    div()
        .id(id)
        .absolute()
        .left(bounds.left())
        .top(bounds.top())
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded(thick / 2.)
        .bg(palette.accent)
        .test_support()
        .aria_label(label)
        .into_any_element()
}
