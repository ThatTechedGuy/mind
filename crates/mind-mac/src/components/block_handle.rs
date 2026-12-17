//! What: This file is responsible for the handle at the left of a block. The handle has the `+`
//! button and the drag handle. The `+` button adds a block below. The drag handle opens the menu of
//! the block and moves the block.
//! Why: as in Notion, the commands for one block are next to the block, and show only while
//! the pointer is on it, thus they do not take space from the text.
//! How: one function. It draws a box of no width at the start of the text of the block, and
//! the buttons to the left of that box, in the indent or in the side padding of the page. The
//! buttons are clear until the pointer is on the group of the item of the block. While the
//! menu of the block is open, they stay. The editor draws the menu. A drag of the drag handle
//! starts a GPUI drag that carries a value of a type that the container chooses, and shows no
//! image. The container follows it with `on_drag_move` and `on_drop`.

use gpui_kit::{
    AnyElement, AppContext as _, EmptyView, MouseButton, Rems, SharedString, TestSupportExt as _,
    assets::IconName, div, prelude::*,
};

use crate::{
    components::{
        OnClick,
        controls::{ShowOnHover as _, icon_button},
    },
    theme::{
        BLOCK_ADD_SIZE, BLOCK_HANDLE_ICON, BLOCK_HANDLE_WIDTH, BLOCK_PADDING_X, Palette,
        RADIUS_HANDLE,
    },
};

/// The handle of block `block`, which has lines of height `line`. It shows while the pointer is
/// on `group`. A click on `+` calls `on_add`, a click on the drag handle calls `on_open`, and a
/// drag of the drag handle carries `drag`. `on_open` is `None` while the menu of the block is
/// open: then the handle stays, and a click on it closes the menu. The buttons have the ids
/// `("block-add", block)` and `("block-handle", block)`.
pub fn block_handle<T: 'static>(
    block: usize,
    line: Rems,
    group: SharedString,
    on_add: OnClick,
    on_open: Option<OnClick>,
    drag: T,
    palette: &Palette,
) -> AnyElement {
    let button = |id, icon, width| {
        icon_button((id, block as u64), icon, BLOCK_ADD_SIZE, palette)
            .w(width)
            .rounded(RADIUS_HANDLE)
            .text_size(BLOCK_HANDLE_ICON)
    };
    let add = button("block-add", IconName::Plus, BLOCK_ADD_SIZE)
        .on_click(move |_, window, cx| on_add(window, cx))
        .test_support()
        .aria_label("Add a block below");
    let open = on_open.is_none();
    let handle = button("block-handle", IconName::GripVertical, BLOCK_HANDLE_WIDTH)
        .on_click(move |_, window, cx| {
            // A click on the handle of the open menu closes it: the menu does that.
            if let Some(on_open) = &on_open {
                on_open(window, cx);
            }
        })
        // The block itself shows where it goes, thus the drag shows no image of its own.
        .on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
        .test_support()
        .aria_label("Open the menu of the block");
    let buttons = div()
        .absolute()
        .top_0()
        // The space between the handle and the text.
        .right(BLOCK_PADDING_X)
        .h(line)
        .flex()
        .items_center()
        // A click on the handle does not also put the caret in the text.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // A clear button keeps its place, thus the pointer finds it where it shows.
        .when(!open, |this| this.show_on_hover(group))
        .child(add)
        .child(handle);
    div()
        .flex_none()
        .relative()
        .w_0()
        .child(buttons)
        .into_any_element()
}
