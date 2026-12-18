//! What: This file is responsible for the bar of an HTML artifact. The bar has the switch between
//! the code of the artifact and its page, the switch "Load from the internet", and the button of
//! the full view.
//! Why: the user types the HTML in the code, and sees the live page in the page. One click must
//! change between the two, as the tabs of a code sandbox do. A new artifact has no internet
//! (decision 6 of Slice 4), thus the user must see the state of the internet and change it with
//! one click. A page or a long code is easier to use when it fills the window.
//! How: one function. It gets the mode that shows, the state of the internet, and the callbacks.
//! Its text is in the small UI text, also over the code, which has a mono font.
//! The mode buttons are on the left. Each has the look of the language button of a code block:
//! small text in `content-secondary`, and the pointer states of a control. The button of the mode
//! that shows is in `content-primary` on the hover fill. The internet switch is on the right, in
//! the small size and the accent colour of the switches of the settings. In a narrow row, the
//! switch cuts its label, thus the button of the full view stays at the right end. The buttons
//! have the ids `("artifact-code", block)` and `("artifact-page", block)`, and the button of the
//! mode that shows is selected, for the tests. The switch has the id `("artifact-internet", block)`. The
//! button of the full view is at the right end, after the switch. It has two arrows out, or two
//! arrows in while the full view shows. It is clear until the pointer is on the hover group of the
//! row, and it always shows in the full view. Its id is `("artifact-full", block)`. A mouse down
//! on the bar does not reach the row, thus it does not move the caret or select the block.

use gpui_kit::{
    MouseButton, SharedString, TestSupportExt as _,
    assets::IconName,
    component::{Sizable as _, switch::Switch},
    div,
    prelude::*,
};

use crate::{
    components::{
        OnClick, OnPick,
        controls::{ControlStates as _, ShowOnHover as _, icon_button},
    },
    theme::{CONTROL_HEIGHT, LINE_SMALL, Palette, RADIUS_SMALL, SPACE, SPACE_2XS, TEXT_SMALL},
};

/// The label of the internet switch.
const INTERNET: &str = "Load from the internet";

/// The bar of artifact `block`, in the UI font `font`, which shows its page when `page` is true,
/// has the internet when `internet` is true, and fills the window when `full` is true. A click on a mode button gives
/// `on_pick` true for the page and false for the code. A click on the switch gives `on_internet`
/// the new state. A click on the button of the full view calls `on_full`. The button shows while
/// the pointer is on `group`, or always when `full` is true.
pub fn artifact_bar(
    block: usize,
    (page, internet, full): (bool, bool, bool),
    on_pick: OnPick<bool>,
    on_internet: OnPick<bool>,
    (on_full, group): (OnClick, SharedString),
    (palette, font): (&Palette, &'static str),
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
    let (icon, name) = match full {
        true => (IconName::Minimize2, "Close the full view"),
        false => (IconName::Maximize2, "Show in all of the window"),
    };
    let full_button = icon_button(
        ("artifact-full", block as u64),
        icon,
        CONTROL_HEIGHT,
        palette,
    )
    .on_click(move |_, window, cx| on_full(window, cx))
    // A clear button keeps its place, thus the switch does not move on hover.
    .when(!full, |this| this.show_on_hover(group))
    .test_support()
    .aria_label(name);
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(SPACE)
        // The bar is in the code of an artifact or over its page. It has the small text of the
        // UI in both, thus it does not get the font of the code.
        .font_family(font)
        .text_size(TEXT_SMALL)
        .line_height(LINE_SMALL)
        // A click on the bar does not also put the caret in the code or select the block.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex_none()
                .flex()
                .gap(SPACE_2XS)
                .child(button("Code", "artifact-code", false))
                .child(button("Page", "artifact-page", true)),
        )
        // In a narrow row, the switch gets the space that is left and cuts its label, thus the
        // button of the full view stays at the right end. The full view has room for all of it.
        .child(
            div()
                .ml_auto()
                .min_w_0()
                .overflow_hidden()
                // A label on many lines would make the bar high.
                .whitespace_nowrap()
                .text_color(palette.content_secondary)
                .child(switch),
        )
        .child(full_button)
}
