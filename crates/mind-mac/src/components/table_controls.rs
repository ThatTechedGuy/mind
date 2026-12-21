//! What: This file is responsible for the controls of a table under the pointer. They are the row
//! handle, the column handle, the `+` bars that add a row or a column, and the corner handle. It
//! also draws the new cells that a drag of the corner adds.
//! Why: as in Notion, the user adds, copies, removes, and moves rows and columns with the mouse
//! (steps 5.3 and 5.6 of Slice 5). The controls show only on the table under the pointer, thus
//! the other tables draw nothing more.
//! How: stateless functions. A handle is a grip button that opens the table menu with a click or
//! a right-click, and that starts a GPUI drag with a value of the type that the container
//! chooses. GPUI starts the drag only after the pointer moves a few pixels, and then the click
//! does not come, thus a click opens the menu and a drag moves. The row handle sits in a box of
//! no width at the left of the first cell, as the block handle does, and the column handle sits
//! on the top line of its cell. A `+` bar is a button with the hover fill, and the caller gives
//! it its size. The corner handle has the look of a `+` bar, and a drag of it adds rows and
//! columns. A mouse down on a control does not also start a selection.

use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Div, ElementId, EmptyView, MouseButton, Pixels,
    SharedString, Stateful, TestSupportExt as _, assets::IconName, component::Icon, div,
    prelude::*,
};

use crate::{
    components::{OnClick, controls::icon_button},
    theme::{
        BLOCK_ADD_SIZE, BLOCK_HANDLE_ICON, BLOCK_HANDLE_WIDTH, BORDER, Palette, RADIUS_HANDLE,
        RADIUS_SMALL, SPACE_XS,
    },
};

/// A grip button with the id `id` and `icon`, `width` wide and `height` high, that calls
/// `on_open` on a click and on a right-click, and whose drag carries `drag`.
fn grip<T: 'static>(
    id: ElementId,
    icon: IconName,
    (width, height): (gpui_kit::Rems, gpui_kit::Rems),
    (on_open, drag): (OnClick, T),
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
        // The container draws where the part goes, thus the drag shows no image of its own.
        .on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
}

/// The handle of row `row`, which opens the table menu of the row, and whose drag carries
/// `drag`. It has the id `("row-handle", row)`.
pub fn row_handle<T: 'static>(
    row: usize,
    on_open: OnClick,
    drag: T,
    palette: &Palette,
) -> AnyElement {
    let size = (BLOCK_HANDLE_WIDTH, BLOCK_ADD_SIZE);
    let button = grip(
        ("row-handle", row).into(),
        IconName::GripVertical,
        size,
        (on_open, drag),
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

/// The handle of the column of cell `cell`, which opens the table menu of the column, and whose
/// drag carries `drag`. It sits at the centre of the top line of the cell. It has the id
/// `("column-handle", cell)`.
pub fn column_handle<T: 'static>(
    cell: usize,
    on_open: OnClick,
    drag: T,
    palette: &Palette,
) -> AnyElement {
    let size = (BLOCK_ADD_SIZE, BLOCK_HANDLE_WIDTH);
    let id = ("column-handle", cell).into();
    let button = grip(id, IconName::GripHorizontal, size, (on_open, drag), palette)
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
    bar(id, plus, palette)
        .cursor_pointer()
        .on_click(move |_, window, cx| on_add(window, cx))
}

/// The handle at the bottom right corner of a table, with the id `id`, whose drag carries
/// `drag`. A drag of it adds rows and columns. The caller gives it its size and its label.
pub fn corner_handle<T: 'static>(
    id: impl Into<ElementId>,
    drag: T,
    palette: &Palette,
) -> Stateful<Div> {
    bar(id, true, palette)
        .rounded(RADIUS_SMALL)
        .cursor_nwse_resize()
        // The new cells show where the table goes, thus the drag shows no image of its own.
        .on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
}

/// A bar with the hover fill and the id `id`, with the `+` icon when `plus` is true. A mouse
/// down on it does not also start a selection.
fn bar(id: impl Into<ElementId>, plus: bool, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(palette.bg_hover)
        .text_color(palette.content_secondary)
        .text_size(BLOCK_HANDLE_ICON)
        .hover(|this| this.text_color(palette.content_primary))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .when(plus, |this| this.child(Icon::new(IconName::Plus)))
}

/// The new cells that a drag of the corner adds, while it goes on: `columns`, the area of the
/// new columns at the right of the table, and `rows`, the area of the new rows below it, in the
/// coordinates of the `relative` parent. Each area is `None` when the drag adds none. The label
/// is the size of the table at the drop. It has the id `"table-grow"`.
pub fn new_cells(
    (columns, rows): (Option<Bounds<Pixels>>, Option<Bounds<Pixels>>),
    label: SharedString,
    palette: &Palette,
) -> AnyElement {
    let area = |bounds: Bounds<Pixels>| {
        div()
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .rounded(RADIUS_SMALL)
            .border(BORDER)
            .border_color(palette.accent)
            .bg(palette.text_selection)
    };
    div()
        .id("table-grow")
        .absolute()
        .top_0()
        .left_0()
        .size_0()
        .children(columns.map(area))
        .children(rows.map(area))
        .test_support()
        .aria_label(label)
        .into_any_element()
}
