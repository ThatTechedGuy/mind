//! What: This file is responsible for the boxes of the settings of a view of a database: a filter, a sort,
//! or a group.
//! Why: the user sees and changes the settings in one line above the rows. All the boxes look the same.
//! How: functions that return GPUI elements. A box has a thin line around its parts, such as the field,
//! the test, and the value of a filter. The caller adds the parts, their texts, and the clicks.

use gpui_kit::{Div, ElementId, Stateful, div, prelude::*};

use crate::{
    components::controls::ControlStates as _,
    theme::{
        BORDER, CONTROL_HEIGHT, FILTER_VALUE_MIN_WIDTH, Palette, RADIUS_SMALL, SETTING_PART_HEIGHT,
        SPACE, SPACE_XS,
    },
};

/// The box of one setting.
pub fn setting_box(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(CONTROL_HEIGHT)
        .max_w_full()
        .pr(SPACE_XS)
        .flex()
        // In a narrow window, the value and the × go on a second line.
        .flex_wrap()
        .items_center()
        .rounded(RADIUS_SMALL)
        .border(BORDER)
        .border_color(palette.border_primary)
        .text_color(palette.content_secondary)
}

/// A part of a setting with a text, such as the name of the test of a filter.
pub fn setting_part(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .h(SETTING_PART_HEIGHT)
        .flex_none()
        .max_w_full()
        .overflow_hidden()
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE_XS)
        .rounded(RADIUS_SMALL)
        .whitespace_nowrap()
        .control_states(palette)
}

/// The value of a filter. It keeps a width that the user can click also when it is empty.
pub fn setting_value(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .h(SETTING_PART_HEIGHT)
        .flex_1()
        .min_w(FILTER_VALUE_MIN_WIDTH)
        .overflow_hidden()
        .px(SPACE)
        .flex()
        .items_center()
        .rounded(RADIUS_SMALL)
        .text_color(palette.content_primary)
        .hover({
            let hover = palette.bg_hover;
            move |style| style.bg(hover)
        })
}
