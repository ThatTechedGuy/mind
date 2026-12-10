//! What: the handle at the left of a block: the `+` button, which adds a block below, and the
//! drag handle, which opens the menu of the block.
//! Why: as in Notion, the commands for one block are next to the block, and show only while
//! the pointer is on it, thus they do not take space from the text.
//! How: one function. It draws a box of no width at the start of the text of the block, and
//! the buttons to the left of that box, in the indent or in the side padding of the page. The
//! buttons are clear until the pointer is on the group of the item of the block. While the
//! menu of the block is open, they stay. The editor draws the menu.

use gpui_kit::{
    AnyElement, MouseButton, Rems, SharedString, TestSupportExt as _, assets::IconName, div,
    prelude::*,
};

use crate::{
    components::{OnClick, controls::icon_button},
    theme::{
        BLOCK_ADD_SIZE, BLOCK_HANDLE_ICON, BLOCK_HANDLE_WIDTH, BLOCK_PADDING_X, Palette,
        RADIUS_HANDLE,
    },
};

/// The handle of block `block`, which has lines of height `line`. It shows while the pointer is
/// on `group`, and while the menu of the block is `open`. A click on `+`
/// calls `on_add`, and a click on the drag handle calls `on_open`. The buttons have the ids
/// `("block-add", block)` and `("block-handle", block)`.
pub fn block_handle(
    block: usize,
    line: Rems,
    group: SharedString,
    open: bool,
    on_add: OnClick,
    on_open: OnClick,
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
    let handle = button("block-handle", IconName::GripVertical, BLOCK_HANDLE_WIDTH)
        .on_click(move |_, window, cx| {
            // A click on the handle of the open menu closes it: the menu does that.
            if !open {
                on_open(window, cx);
            }
        })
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
        .when(!open, |this| {
            this.opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
        })
        .child(add)
        .child(handle);
    div()
        .flex_none()
        .relative()
        .w_0()
        .child(buttons)
        .into_any_element()
}
