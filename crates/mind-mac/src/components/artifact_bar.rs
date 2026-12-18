//! What: This file is responsible for the bar of an HTML artifact. The bar has the switch between
//! the code of the artifact and its page, and the switch "Load from the internet".
//! Why: the user types the HTML in the code, and sees the live page in the page. One click must
//! change between the two, as the tabs of a code sandbox do. A new artifact has no internet
//! (decision 6 of Slice 4), thus the user must see the state of the internet and change it with
//! one click.
//! How: one function. It gets the mode that shows, the state of the internet, and the callbacks.
//! The mode buttons are on the left. Each has the look of the language button of a code block:
//! small text in `content-secondary`, and the pointer states of a control. The button of the mode
//! that shows is in `content-primary` on the hover fill. The internet switch is on the right, in
//! the small size and the accent colour of the switches of the settings. The buttons have the ids
//! `("artifact-code", block)` and `("artifact-page", block)`, and the button of the mode that
//! shows is selected, for the tests. The switch has the id `("artifact-internet", block)`. A mouse
//! down on the bar does not reach the row, thus it does not move the caret or select the block.

use gpui_kit::{
    MouseButton, TestSupportExt as _,
    component::{Sizable as _, switch::Switch},
    div,
    prelude::*,
};

use crate::{
    components::{OnPick, controls::ControlStates as _},
    theme::{CONTROL_HEIGHT, Palette, RADIUS_SMALL, SPACE, SPACE_2XS, TEXT_SMALL},
};

/// The label of the internet switch.
const INTERNET: &str = "Load from the internet";

/// The bar of artifact `block`, which shows its page when `page` is true, and has the internet
/// when `internet` is true. A click on a mode button gives `on_pick` true for the page and false
/// for the code. A click on the switch gives `on_internet` the new state.
pub fn artifact_bar(
    block: usize,
    (page, internet): (bool, bool),
    on_pick: OnPick<bool>,
    on_internet: OnPick<bool>,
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
            .text_color(palette.content_secondary)
            .control_states(palette)
            .when(shown, |this| {
                this.bg(palette.bg_hover)
                    .text_color(palette.content_primary)
            })
            .on_click(move |_, window, cx| on_pick(mode, window, cx))
            .child(name)
            .test_support()
            .aria_label(name)
            .aria_selected(shown)
    };
    let switch = Switch::new(("artifact-internet", block as u64))
        .checked(internet)
        .small()
        .color(palette.accent)
        .label(INTERNET)
        .on_click(move |on, window, cx| on_internet(*on, window, cx));
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(SPACE)
        .text_size(TEXT_SMALL)
        // A click on the bar does not also put the caret in the code or select the block.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .gap(SPACE_2XS)
                .child(button("Code", "artifact-code", false))
                .child(button("Page", "artifact-page", true)),
        )
        .child(
            div()
                .flex_none()
                .text_color(palette.content_secondary)
                .child(switch),
        )
}
