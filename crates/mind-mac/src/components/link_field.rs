//! What: the link field of the editor: a text input with the address of the selected text, and
//! the "Remove link" button when the text has a link.
//! Why: as in Notion, ⌘K or the Link button of the toolbar gives the selected text a link. The
//! editor keeps the state and does the edit, thus this part only draws.
//! How: one `RenderOnce` type. It gets the input and a callback for the button. A mouse down on
//! the button does not take the focus from the input, thus the field stays open. The field has
//! the id "link-field", and its label is the text in the input. The button has the id
//! "link-remove".

use gpui_kit::{
    App, Entity, MouseButton, TestSupportExt as _, Window, assets::IconName,
    base::input::InputState, div, prelude::*,
};

use crate::{
    components::{OnClick, controls::icon_button},
    theme::{
        BORDER, CONTROL_HEIGHT, LINK_FIELD_WIDTH, RADIUS_LARGE, RADIUS_SMALL, SPACE, SPACE_2XS,
        Theme,
    },
};

/// The link field.
#[derive(IntoElement)]
pub struct LinkField {
    /// The input of the address.
    pub input: Entity<InputState>,
    /// Removes the link, or `None` when the selected text has no link.
    pub on_remove: Option<OnClick>,
}

impl RenderOnce for LinkField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let address = self.input.read(cx).value().to_string();
        let remove = self.on_remove.map(|on_remove| {
            icon_button("link-remove", IconName::Trash, CONTROL_HEIGHT, palette)
                // The input keeps the focus.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| on_remove(window, cx))
                .test_support()
                .aria_label("Remove link")
        });
        div()
            .id("link-field")
            .w(LINK_FIELD_WIDTH)
            .p(SPACE_2XS)
            .flex()
            .items_center()
            .gap(SPACE_2XS)
            .rounded(RADIUS_LARGE)
            .bg(palette.bg_elevated)
            .border(BORDER)
            .border_color(palette.divider)
            .shadow_md()
            // The text under the field must not get the click.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(CONTROL_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .rounded(RADIUS_SMALL)
                    .bg(palette.bg_base)
                    .child(self.input),
            )
            .children(remove)
            .test_support()
            // The tests read the address in the input from the label.
            .aria_label(address)
    }
}
