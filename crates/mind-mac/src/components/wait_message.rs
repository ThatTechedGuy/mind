//! What: This file is responsible for the text in the middle of a view that has no content to show. The
//! content loads for long, did not load, or is empty.
//! Why: an empty view looks broken. After an error, the user must be able to try again.
//! How: a component with the text and an optional "Try again" button. It fills its parent.

use gpui_kit::{
    App, SharedString, TestSupportExt as _, Window, component::button::Button, div, prelude::*,
};

use crate::{
    components::OnClick,
    theme::{SPACE_M, SPACE_XL, TEXT_BODY, Theme},
};

/// The text in the place of the content.
#[derive(IntoElement)]
pub struct WaitMessage {
    /// The element id.
    pub id: &'static str,
    /// The text, such as "Loading…".
    pub text: SharedString,
    /// The element id of the "Try again" button, and its click. `None` for no button.
    pub again: Option<(&'static str, OnClick)>,
}

impl RenderOnce for WaitMessage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(SPACE_M)
            .px(SPACE_XL)
            .text_center()
            .text_size(TEXT_BODY)
            .text_color(Theme::global(cx).palette().content_tertiary)
            .child(self.text.clone())
            .children(self.again.map(|(id, on_again)| {
                Button::new(id)
                    .label("Try again")
                    .on_click(move |_, window, cx| on_again(window, cx))
            }))
            .test_support()
            .aria_label(self.text)
    }
}
