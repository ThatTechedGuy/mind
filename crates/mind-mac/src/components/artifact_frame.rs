//! What: This file is responsible for the frame of the page of an HTML artifact. The frame holds the
//! web view of the page.
//! Why: the page has a height that the user sets, thus the row has its height before the page
//! loads, and the page does not jump. A web view is a native view of macOS, thus the frame must
//! give it its exact place in each frame.
//! How: `artifact_frame` gets the height and the element of the web view. The frame is as wide as
//! the text column, with the `border-primary` border and the 6 px radius. The web view element
//! fills it. The resize edge is on the bottom side. It carries a drag value of a type that the
//! container chooses, and each move of the drag gives the container the new height through
//! `on_resize`. The frame has the id `("artifact", block)` and the label "artifact page", and its
//! edge has the id `("artifact-edge", block)`, for the tests.

use gpui_kit::{
    AnyElement, Axis, DragMoveEvent, Pixels, Rems, TestSupportExt as _,
    component::resizable::HandleEdge, div, prelude::*,
};

use crate::{
    components::{
        OnPick,
        resize_edge::{dragged_size, resize_edge},
    },
    theme::{BORDER, Palette, RADIUS_SMALL},
};

/// The frame of the page of artifact `block`: `height` high, with `page`, the element of its web
/// view, or nothing while it has none. A drag of its bottom edge carries `drag`, and gives
/// `on_resize` the new height of the frame.
pub fn artifact_frame<T: Copy + PartialEq + 'static>(
    block: usize,
    height: Rems,
    page: Option<AnyElement>,
    drag: T,
    on_resize: OnPick<Pixels>,
    palette: &Palette,
) -> AnyElement {
    div()
        .id(("artifact", block as u64))
        .relative()
        .w_full()
        .h(height)
        .rounded(RADIUS_SMALL)
        .overflow_hidden()
        .border(BORDER)
        .border_color(palette.border_primary)
        .bg(palette.bg_base)
        .children(page)
        // Each frame gets the moves of each drag of the type, thus it checks that the drag is
        // its own.
        .on_drag_move(move |event: &DragMoveEvent<T>, window, cx| {
            if *event.drag(cx) == drag {
                let height = dragged_size(Axis::Vertical, HandleEdge::Trailing, event);
                on_resize(height, window, cx);
            }
        })
        .child(resize_edge(
            ("artifact-edge", block as u64),
            Axis::Vertical,
            HandleEdge::Trailing,
            drag,
        ))
        .test_support()
        .aria_label("artifact page")
        .into_any_element()
}
