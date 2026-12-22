//! What: This file is responsible for the look of a drag. The drop line or the drop fill shows where
//! the dragged part goes at the mouse up, and the dragged part is pale.
//! Why: a drag of a block, of a row or a column of a table, and of a page show the place of the
//! drop with the same line. The look has one place, thus the drags look the same.
//! How: one function for the line and one for the fill. The caller gives the bounds in the
//! coordinates of its `relative` parent. A line is a wide and thin box for a horizontal line, or a
//! high and thin box for a vertical line. The line has the accent colour and round ends. The fill
//! goes over a row, and is the fill of selected text, thus the text under it stays clear.

use gpui_kit::{
    AnyElement, Bounds, ElementId, Pixels, SharedString, TestSupportExt as _, div, prelude::*,
};

use crate::theme::{Palette, RADIUS_SMALL};

/// The opacity of a part that a drag moves.
pub const DRAGGED_OPACITY: f32 = 0.4;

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

/// The drop fill in `bounds`, with the id `id`. It shows a drop into the row under it.
pub fn drop_fill(
    id: impl Into<ElementId>,
    bounds: Bounds<Pixels>,
    palette: &Palette,
) -> AnyElement {
    div()
        .id(id)
        .absolute()
        .left(bounds.left())
        .top(bounds.top())
        .w(bounds.size.width)
        .h(bounds.size.height)
        .rounded(RADIUS_SMALL)
        .bg(palette.text_selection)
        .test_support()
        .into_any_element()
}
