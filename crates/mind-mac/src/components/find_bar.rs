//! What: This file is responsible for the find bar of a page. The bar has a text field, the number
//! of the current match and the count of the matches, and the buttons for the previous match, the
//! next match, and the end of the search.
//! Why: as in a browser, ⌘F finds text in the open page. The editor keeps the matches, thus this
//! part only draws.
//! How: one `RenderOnce` type. It gets the input and a callback for each button. A mouse down on a
//! button does not take the focus from the input, thus the user can type on. The bar has the id
//! "find-bar", and its label is the count, such as "2 of 5".

use gpui_kit::{
    App, Entity, MouseButton, TestSupportExt as _, Window, assets::IconName,
    base::input::InputState, div, prelude::*,
};

use crate::{
    components::{
        OnClick,
        controls::{floating_panel, icon_button},
    },
    theme::{
        CONTROL_HEIGHT, FIND_BAR_WIDTH, LINE_UI, RADIUS_SMALL, SPACE, SPACE_2XS, TEXT_SMALL,
        TEXT_UI, Theme, WEIGHT_REGULAR,
    },
};

/// The find bar.
#[derive(IntoElement)]
pub struct FindBar {
    /// The input of the text to find.
    pub input: Entity<InputState>,
    /// The number of the current match, from 1, and the count of the matches. `None` while the
    /// input is empty.
    pub count: Option<(usize, usize)>,
    /// Goes to the match before.
    pub on_previous: OnClick,
    /// Goes to the next match.
    pub on_next: OnClick,
    /// Closes the bar.
    pub on_close: OnClick,
}

impl RenderOnce for FindBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let count = match self.count {
            None => String::new(),
            Some((_, 0)) => "No results".to_owned(),
            Some((current, count)) => format!("{current} of {count}"),
        };
        let found = self.count.is_some_and(|(_, count)| count > 0);
        let button = |id, icon, label, on_click: OnClick, enabled: bool| {
            icon_button(id, icon, CONTROL_HEIGHT, palette)
                .when(!enabled, |this| this.text_color(palette.content_tertiary))
                // The input keeps the focus.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| on_click(window, cx))
                .test_support()
                .aria_label(label)
        };
        floating_panel("find-bar", palette)
            .w(FIND_BAR_WIDTH)
            .max_w_full()
            .p(SPACE_2XS)
            .flex()
            .items_center()
            .gap(SPACE_2XS)
            .font_family(theme.fonts().ui)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            // The text under the bar must not get the click.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(CONTROL_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .gap(SPACE)
                    .rounded(RADIUS_SMALL)
                    .bg(palette.bg_base)
                    .child(div().flex_1().min_w_0().child(self.input))
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_SMALL)
                            .text_color(palette.content_secondary)
                            .child(count.clone()),
                    ),
            )
            .child(button(
                "find-previous",
                IconName::ChevronUp,
                "Previous match",
                self.on_previous,
                found,
            ))
            .child(button(
                "find-next",
                IconName::ChevronDown,
                "Next match",
                self.on_next,
                found,
            ))
            .child(button(
                "find-close",
                IconName::Close,
                "Close",
                self.on_close,
                true,
            ))
            .test_support()
            .aria_label(count)
    }
}
