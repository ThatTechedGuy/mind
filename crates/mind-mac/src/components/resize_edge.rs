//! What: This file is responsible for the edge of a panel that the user drags to change the size of
//! the panel, such as the left edge of the side peek, the right edge of a picture, or the bottom
//! edge of the page of an artifact.
//! Why: the user sets each panel to the width that is comfortable for the note in it.
//! How: a GPUI Kit resize handle on the edge. It draws the divider line of the panel, shows a
//! pill on hover and while the drag goes on, and shows the resize pointer. Its drag carries a
//! value of a type that the container chooses, thus GPUI tells the edges of two panels apart.
//! The container follows the drag with `on_drag_move` for that type on an element that holds
//! the panel and shares its far edge. Then `dragged_size` gives the new width or height of the
//! panel, along the axis of the edge. `with_trailing_edge` does both for a panel whose edge is on
//! its right or bottom side, such as a picture or the page of an artifact.
//! The panel must be `relative`, because the edge is in an absolute position in it.

use gpui_kit::{
    AppContext as _, Axis, Div, DragMoveEvent, ElementId, EmptyView, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, Stateful,
    component::resizable::{HandleEdge, resize_handle},
};

use crate::components::OnPick;

/// The drag edge of a panel. `axis` is the axis that the drag resizes: `Horizontal` for a width.
/// `edge` is the side of the panel that the edge is on, and `drag` is the value that the drag
/// carries.
pub fn resize_edge<T: 'static>(
    id: impl Into<ElementId>,
    axis: Axis,
    edge: HandleEdge,
    drag: T,
) -> impl IntoElement {
    resize_handle::<T, EmptyView>(id, axis)
        .inside(edge)
        // The panel under the edge must not also get the press, such as a row that a press
        // selects.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // The panel itself moves with the pointer, thus the drag shows no image of its own.
        .on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
}

/// The size along `axis` of a panel with its drag edge at the pointer of `event`: its width for
/// `Horizontal`, and its height for `Vertical`. `event` comes from an element that holds the
/// panel and shares its far edge: the right edge when the drag edge is on the left of the
/// panel, `HandleEdge::Leading`.
pub fn dragged_size<T>(axis: Axis, edge: HandleEdge, event: &DragMoveEvent<T>) -> Pixels {
    let (pointer, bounds) = (event.event.position, event.bounds);
    match (axis, edge) {
        (Axis::Horizontal, HandleEdge::Leading) => bounds.right() - pointer.x,
        (Axis::Horizontal, HandleEdge::Trailing) => pointer.x - bounds.left(),
        (Axis::Vertical, HandleEdge::Leading) => bounds.bottom() - pointer.y,
        (Axis::Vertical, HandleEdge::Trailing) => pointer.y - bounds.top(),
    }
}

/// `panel` with a drag edge on its trailing side: the right side for `Horizontal`, and the bottom
/// side for `Vertical`. The edge has the id `id` and carries `drag`. Each move of that drag gives
/// `on_resize` the new size of the panel along `axis`. The panel must be `relative`.
pub fn with_trailing_edge<T: Copy + PartialEq + 'static>(
    panel: Stateful<Div>,
    id: impl Into<ElementId>,
    axis: Axis,
    drag: T,
    on_resize: OnPick<Pixels>,
) -> Stateful<Div> {
    panel
        // Each panel gets the moves of each drag of the type, thus it checks that the drag is
        // its own.
        .on_drag_move(move |event: &DragMoveEvent<T>, window, cx| {
            if *event.drag(cx) == drag {
                on_resize(dragged_size(axis, HandleEdge::Trailing, event), window, cx);
            }
        })
        .child(resize_edge(id, axis, HandleEdge::Trailing, drag))
}
