//! What: This file is responsible for the controls of a table under the pointer. They are the row
//! handle, the column handle, and the `+` bars that add a row or a column.
//! Why: as in Notion, the user adds, copies, and removes rows and columns with the mouse (step
//! 5.3 of Slice 5). The controls show only on the table under the pointer, thus the other tables
//! draw nothing more.
//! How: stateless functions. A handle is a grip button that opens the table menu with a click or
//! a right-click. The row handle sits in a box of no width at the left of the first cell, as the
//! block handle does, and the column handle sits on the top line of its cell. A `+` bar is a
//! button with the hover fill, and the caller gives it its size. A mouse down on a control does
//! not also start a selection.

use gpui_kit::{
    AnyElement, Div, ElementId, MouseButton, Stateful, TestSupportExt as _, assets::IconName,
    component::Icon, div, prelude::*,
};

use crate::{
    components::{OnClick, controls::icon_button},
    theme::{
        BLOCK_ADD_SIZE, BLOCK_HANDLE_ICON, BLOCK_HANDLE_WIDTH, Palette, RADIUS_HANDLE, SPACE_XS,
    },
};

/// A grip button with the id `id` and `icon`, `width` wide and `height` high, that calls
/// `on_open` on a click and on a right-click.
fn grip(
    id: ElementId,
    icon: IconName,
    (width, height): (gpui_kit::Rems, gpui_kit::Rems),
    on_open: OnClick,
    palette: &Palette,
) -> Stateful<Div> {
    let on_right = on_open.clone();
    icon_button(id, icon, BLOCK_ADD_SIZE, palette)
        .w(width)
        .h(height)
        .rounded(RADIUS_HANDLE)
        .text_size(BLOCK_HANDLE_ICON)
        .bg(palette.bg_base)
        // A mouse down on the grip does not also put the caret in a cell or select the row.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            cx.stop_propagation();
            on_right(window, cx);
        })
        .on_click(move |_, window, cx| on_open(window, cx))
}

/// The handle of row `row`, which opens the table menu of the row. It has the id
/// `("row-handle", row)`.
pub fn row_handle(row: usize, on_open: OnClick, palette: &Palette) -> AnyElement {
    let size = (BLOCK_HANDLE_WIDTH, BLOCK_ADD_SIZE);
    let button = grip(
        ("row-handle", row).into(),
        IconName::GripVertical,
        size,
        on_open,
        palette,
    )
    .test_support()
    .aria_label("Open the menu of the row");
    div()
        .flex_none()
        .relative()
        .w_0()
        .child(div().absolute().top(SPACE_XS).right(SPACE_XS).child(button))
        .into_any_element()
}

/// The handle of the column of cell `cell`, which opens the table menu of the column. It sits
/// at the centre of the top line of the cell. It has the id `("column-handle", cell)`.
pub fn column_handle(cell: usize, on_open: OnClick, palette: &Palette) -> AnyElement {
    let size = (BLOCK_ADD_SIZE, BLOCK_HANDLE_WIDTH);
    let id = ("column-handle", cell).into();
    let button = grip(id, IconName::GripHorizontal, size, on_open, palette)
        .test_support()
        .aria_label("Open the menu of the column");
    div()
        .absolute()
        .top(-BLOCK_HANDLE_WIDTH / 2.)
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(button)
        .into_any_element()
}

/// A `+` bar with the id `id` that calls `on_add`. It shows the `+` icon when `plus` is true,
/// thus the bar at the right of the rows shows one `+`. The caller gives it its size, its
/// corners, and its label.
pub fn add_bar(
    id: impl Into<ElementId>,
    plus: bool,
    on_add: OnClick,
    palette: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(palette.bg_hover)
        .text_color(palette.content_secondary)
        .text_size(BLOCK_HANDLE_ICON)
        .cursor_pointer()
        .hover(|this| this.text_color(palette.content_primary))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_add(window, cx))
        .when(plus, |this| this.child(Icon::new(IconName::Plus)))
}
