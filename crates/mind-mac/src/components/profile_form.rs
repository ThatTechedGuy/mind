//! What: the Profile tab of the settings: the name of the user.
//! Why: Mind keeps this name as the author of the pages that the user makes.
//! How: one text field. The settings view saves each change of it to the database, and each page
//! points to the user, thus all the pages show the new name at once.

use crate::theme::PROFILE_FIELD_WIDTH;
use gpui_kit::{
    App, Entity, TestSupportExt as _, Window, base::input::InputState, div, prelude::*,
};

use crate::{
    components::settings_tab::settings_tab,
    theme::{CONTROL_HEIGHT, RADIUS_SMALL, SPACE_IN_BORDER, SPACE_M, SPACE_XL, TEXT_SMALL, Theme},
};

/// The Profile tab.
#[derive(IntoElement)]
pub struct ProfileForm {
    /// The field of the name.
    pub name: Entity<InputState>,
}

impl RenderOnce for ProfileForm {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        settings_tab("Profile", palette)
            .child(div().pt(SPACE_XL).child("Preferred name"))
            .child(
                div()
                    .text_size(TEXT_SMALL)
                    .text_color(palette.content_secondary)
                    .child("Mind shows this name on the pages that you make."),
            )
            .child(
                div()
                    .id("profile-name")
                    .mt(SPACE_M)
                    .w(PROFILE_FIELD_WIDTH)
                    .h(CONTROL_HEIGHT)
                    .px(SPACE_IN_BORDER)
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
