//! What: This file is responsible for the parts that each panel over the window has: the dark area
//! behind it, and its header with the × button.
//! Why: the settings, the history of a page, the Trash, and the list of the shortcuts open and close in
//! the same way.
//! How: functions that return elements. A click outside the panel or on the × sends `ClosePanel` to the
//! main window, which owns the open panel. The window has a key context for Esc.

use gpui_kit::{
    Div, MouseButton, Role, Stateful, TestSupportExt as _, assets::IconName, div, prelude::*,
};

use crate::{
    app::commands::ClosePanel,
    components::controls::icon_button,
    theme::{CONTROL_HEIGHT, Palette, SPACE_L, SPACE_M, TOP_BAR_HEIGHT, WEIGHT_MEDIUM},
};

/// The area behind a panel. The caller adds the panel, which sits in its middle.
pub fn panel_backdrop(id: &'static str, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(palette.modal_backdrop)
        // The panel stays clear of the window buttons and the window edges.
        .p(TOP_BAR_HEIGHT)
        // Stops hover and clicks from reaching the window below.
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.dispatch_action(Box::new(ClosePanel), cx);
        })
}

/// The × button of a panel, with the id `id`.
pub fn panel_close(id: &'static str, palette: &Palette) -> impl IntoElement + Styled {
    icon_button(id, IconName::Close, CONTROL_HEIGHT, palette)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ClosePanel), cx))
        .test_support()
        .role(Role::Button)
        .aria_label("Close")
}

/// The header of a panel: its name, and the × at the right, with the id `close`.
pub fn panel_header(
    name: &'static str,
    close: &'static str,
    palette: &Palette,
) -> impl IntoElement {
    div()
        .flex_none()
        .h(TOP_BAR_HEIGHT)
        .pl(SPACE_L)
        .pr(SPACE_M)
        .flex()
        .items_center()
        .justify_between()
        .font_weight(WEIGHT_MEDIUM)
        .child(div().min_w_0().truncate().child(name))
        .child(panel_close(close, palette))
}
