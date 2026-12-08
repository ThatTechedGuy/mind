//! What: the frame of one tab of the settings: its title over a line, and room for its rows.
//! Why: all the tabs of the settings look the same at the top, and scroll the same way.
//! How: a function that returns the frame. A tab adds its rows to it.

use gpui_kit::{Div, Stateful, div, prelude::*};

use crate::theme::{Palette, SPACE_2XL, SPACE_M, SPACE_XL, TEXT_BODY, WEIGHT_MEDIUM};

/// The common top of a tab: its title over a line. The tab adds its rows below.
/// When the window is short, the tab scrolls.
pub fn settings_tab(title: &'static str, palette: &Palette) -> Stateful<Div> {
    div()
        // A scroll position is state, and GPUI finds the state of an element by its id.
        .id("settings-tab-body")
        .size_full()
        .overflow_y_scroll()
        .px(SPACE_2XL)
        .py(SPACE_XL)
        .child(
            div()
                .pb(SPACE_M)
                .border_b_1()
                .border_color(palette.divider)
                .text_size(TEXT_BODY)
                .font_weight(WEIGHT_MEDIUM)
                .child(title),
        )
}
