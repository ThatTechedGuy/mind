//! What: This file is responsible for the frame of one tab of the settings. The frame has a title
//! over a line and room for the rows. It also has the label and the row of one setting.
//! Why: all the tabs of the settings look the same, at the top and in each row.
//! How: functions that return the frame, the label, and the row. A tab adds its rows to the
//! frame. The settings view puts the tab in an area that scrolls.

use gpui_kit::{Div, SharedString, div, prelude::*};

use crate::theme::{
    BORDER, Palette, SPACE_2XL, SPACE_L, SPACE_M, SPACE_XL, TEXT_BODY, TEXT_SMALL, WEIGHT_MEDIUM,
};

/// The common top of a tab: its title over a line. The tab adds its rows below.
pub fn settings_tab(title: &'static str, palette: &Palette) -> Div {
    div().px(SPACE_2XL).py(SPACE_XL).child(
        div()
            .pb(SPACE_M)
            .border_b(BORDER)
            .border_color(palette.divider)
            .text_size(TEXT_BODY)
            .font_weight(WEIGHT_MEDIUM)
            .child(title),
    )
}

/// The title of a setting over its hint, in small grey text.
pub fn setting_label(title: &'static str, hint: impl Into<SharedString>, palette: &Palette) -> Div {
    div().child(title).child(
        div()
            .text_size(TEXT_SMALL)
            .text_color(palette.content_secondary)
            .child(hint.into()),
    )
}

/// The row of a setting: its title and hint at the left, and its control at the right.
pub fn setting_row(
    title: &'static str,
    hint: impl Into<SharedString>,
    palette: &Palette,
    control: impl IntoElement,
) -> Div {
    div()
        .pt(SPACE_XL)
        .flex()
        .items_center()
        .justify_between()
        .gap(SPACE_L)
        // A long hint wraps, thus the control stays in the panel.
        .child(setting_label(title, hint, palette).min_w_0())
        .child(div().flex_none().child(control))
}
