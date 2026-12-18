//! What: This file is responsible for the frame of a picture block. The frame shows the picture,
//! or a pale box while the picture loads. An empty picture block shows the button "Add an image".
//! Why: the row of a picture must have its height before the file loads, thus the page does not
//! jump when the picture comes. The user sets the width of a picture with a drag of its edge.
//! How: `image_frame` gets the width and the shape of the picture from its kind. The width is
//! at most the width of the text column, and the shape gives the height. The resize edge is on
//! the right side. It carries a drag value of a type that the container chooses, and each move
//! of the drag gives the container the new width through `on_resize`. Its label is "image", and
//! its value is "loaded" when the bytes are there, for the tests. `add_image` is the button of
//! an empty block.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, Axis, DragMoveEvent, Image, MouseButton, Pixels, Rems, TestSupportExt as _,
    component::resizable::HandleEdge, div, img, prelude::*,
};

use crate::{
    components::{
        OnClick, OnPick,
        resize_edge::{dragged_size, resize_edge},
    },
    theme::{Palette, RADIUS_SMALL, SPACE, SPACE_M},
};

/// The frame of picture block `block`: `width` wide at most, with the shape `ratio` (width
/// divided by height). It shows `image`, or a pale box while it is `None`. A drag of its right
/// edge carries `drag`, and gives `on_resize` the new width of the frame. The frame has the id
/// `("image", block)`, and its edge `("image-edge", block)`.
pub fn image_frame<T: Copy + PartialEq + 'static>(
    block: usize,
    width: Rems,
    ratio: f32,
    image: Option<Arc<Image>>,
    drag: T,
    on_resize: OnPick<Pixels>,
    palette: &Palette,
) -> AnyElement {
    let loaded = image.is_some();
    div()
        .id(("image", block as u64))
        .relative()
        .w(width)
        .max_w_full()
        .aspect_ratio(ratio)
        .rounded(RADIUS_SMALL)
        .overflow_hidden()
        .bg(palette.bg_hover)
        .children(image.map(|image| img(image).size_full()))
        // Each frame gets the moves of each drag of the type, thus it checks that the drag is
        // its own.
        .on_drag_move(move |event: &DragMoveEvent<T>, window, cx| {
            if *event.drag(cx) == drag {
                on_resize(
                    dragged_size(Axis::Horizontal, HandleEdge::Trailing, event),
                    window,
                    cx,
                );
            }
        })
        .child(resize_edge(
            ("image-edge", block as u64),
            Axis::Horizontal,
            HandleEdge::Trailing,
            drag,
        ))
        .test_support()
        .aria_label("image")
        .aria_value(if loaded { "loaded" } else { "loading" })
        .into_any_element()
}

/// The button "Add an image" of empty picture block `block`. A click calls `on_add`. The button
/// has the id `("image-add", block)`.
pub fn add_image(block: usize, on_add: OnClick, palette: &Palette) -> AnyElement {
    div()
        .id(("image-add", block as u64))
        .flex_1()
        .px(SPACE_M)
        .py(SPACE)
        .rounded(RADIUS_SMALL)
        .bg(palette.bg_hover)
        .text_color(palette.content_secondary)
        .cursor_pointer()
        // A click on the button must not also select the block.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_add(window, cx))
        .child("Add an image")
        .test_support()
        .aria_label("Add an image")
        .into_any_element()
}
