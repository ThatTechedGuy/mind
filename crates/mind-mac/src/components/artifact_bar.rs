//! What: This file is responsible for the bar of an HTML artifact. The bar has the switch between
//! the code of the artifact and its page.
//! Why: the user types the HTML in the code, and sees the live page in the page. One click must
//! change between the two, as the tabs of a code sandbox do.
//! How: one function. It gets the mode that shows and the callback of a pick. Each button has the
//! look of the language button of a code block: small text in `content-secondary`, and the
//! pointer states of a control. The button of the mode that shows is in `content-primary` on the
//! hover fill. The buttons have the ids `("artifact-code", block)` and `("artifact-page", block)`,
//! and the button of the mode that shows is selected, for the tests.

use gpui_kit::{MouseButton, TestSupportExt as _, div, prelude::*};

use crate::{
    components::{OnPick, controls::ControlStates as _},
    theme::{CONTROL_HEIGHT, Palette, RADIUS_SMALL, SPACE, SPACE_2XS, TEXT_SMALL},
};

/// The bar of artifact `block`, which shows its page when `page` is true. A click on a button
/// gives `on_pick` true for the page and false for the code.
pub fn artifact_bar(
    block: usize,
    page: bool,
    on_pick: OnPick<bool>,
    palette: &Palette,
) -> impl IntoElement {
    let button = |name: &'static str, id: &'static str, mode: bool| {
        let on_pick = on_pick.clone();
        let shown = mode == page;
        div()
            .id((id, block as u64))
            .h(CONTROL_HEIGHT)
            .px(SPACE)
            .flex()
            .items_center()
            .rounded(RADIUS_SMALL)
            .text_size(TEXT_SMALL)
            .text_color(palette.content_secondary)
            .control_states(palette)
            .when(shown, |this| {
                this.bg(palette.bg_hover)
                    .text_color(palette.content_primary)
            })
            // A click on the button does not also put the caret in the code.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| on_pick(mode, window, cx))
            .child(name)
            .test_support()
            .aria_label(name)
            .aria_selected(shown)
    };
    div()
        .flex()
        .gap(SPACE_2XS)
        .child(button("Code", "artifact-code", false))
        .child(button("Page", "artifact-page", true))
}
