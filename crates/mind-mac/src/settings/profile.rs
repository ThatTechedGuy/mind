//! What: the Profile tab of the settings: the name of the user.
//! Why: Mind shows this name for the pages that the user made, such as in the Created by
//! filter of the search window.
//! How: one text field. The settings view saves each change of it to the store, and each page
//! points to the user, thus all the pages show the new name at once.

use gpui_kit::{
    App, Entity, TestSupportExt as _, Window, base::input::InputState, div, prelude::*, px,
};

use crate::theme::{RADIUS_SMALL, TEXT_SMALL, Theme};

/// The Profile tab.
#[derive(IntoElement)]
pub struct Profile {
    /// The field of the name.
    pub name: Entity<InputState>,
}

impl RenderOnce for Profile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        super::tab_body("Profile", palette)
            .child(div().pt(px(20.)).child("Preferred name"))
            .child(
                div()
                    .text_size(TEXT_SMALL)
                    .text_color(palette.content_secondary)
                    .child("Mind shows this name on the pages that you make."),
            )
            .child(
                div()
                    .id("profile-name")
                    .mt(px(12.))
                    .w(px(280.))
                    .h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(RADIUS_SMALL)
                    .border_1()
                    .border_color(palette.border_primary)
                    .bg(palette.bg_base)
                    .child(self.name.clone())
                    .test_support()
                    .aria_label(self.name.read(cx).value()),
            )
    }
}
