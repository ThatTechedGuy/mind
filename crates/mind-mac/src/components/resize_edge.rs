//! What: This file is responsible for the edge of a panel that the user drags to change the width
//! of the panel, such as the left edge of the side peek or the right edge of a picture.
//! Why: the user sets each panel to the width that is comfortable for the note in it.
//! How: a GPUI Kit resize handle on the edge. It draws the divider line of the panel, shows a
//! pill on hover and while the drag goes on, and shows the resize pointer. Its drag carries a
//! value of a type that the container chooses, thus GPUI tells the edges of two panels apart.
//! The container follows the drag with `on_drag_move` for that type on an element that holds
//! the panel and shares its far edge. Then `dragged_width` gives the new width of the panel.
//! The panel must be `relative`, because the edge is in an absolute position in it.

use gpui_kit::{
    AppContext as _, Axis, DragMoveEvent, ElementId, EmptyView, InteractiveElement as _,
    IntoElement, MouseButton, Pixels,
    component::resizable::{HandleEdge, resize_handle},
};

/// The drag edge of a panel. `edge` is the side of the panel that the edge is on, and `drag`
/// is the value that the drag carries.
pub fn resize_edge<T: 'static>(
    id: impl Into<ElementId>,
    edge: HandleEdge,
    drag: T,
) -> impl IntoElement {
    resize_handle::<T, EmptyView>(id, Axis::Horizontal)
        .inside(edge)
        // The panel under the edge must not also get the press, such as a row that a press
        // selects.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // The panel itself moves with the pointer, thus the drag shows no image of its own.
        .on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
}

/// The width of a panel with its drag edge at the pointer of `event`. `event` comes from an
/// element that holds the panel and shares its far edge: the right edge when the drag edge is
/// on the left of the panel, `HandleEdge::Leading`.
pub fn dragged_width<T>(edge: HandleEdge, event: &DragMoveEvent<T>) -> Pixels {
    let pointer = event.event.position.x;
    match edge {
        HandleEdge::Leading => event.bounds.right() - pointer,
        HandleEdge::Trailing => pointer - event.bounds.left(),
    }
}
