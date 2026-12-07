//! What: the sidebar on the left of the window.
//! Why: as in Notion, the sidebar is where the user finds the pages and the settings.
//! How: a fixed-width column in the sidebar colour: the pages at the top, the settings at the bottom.

use gpui_kit::{App, TestSupportExt as _, Window, assets::IconName, div, prelude::*, px};

use crate::{
    app::actions::OpenSettings,
    theme::{
        RADIUS_SMALL, ROW_HEIGHT, SIDEBAR_WIDTH, TEXT_BODY, TEXT_SMALL, TOP_BAR_HEIGHT, Theme,
        WEIGHT_MEDIUM,
    },
};

/// The sidebar.
// `IntoElement` with `RenderOnce` makes a light element: it has no state and draws one time
// for each frame of its parent.
#[derive(IntoElement)]
pub struct Sidebar;

impl RenderOnce for Sidebar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("sidebar")
            .flex_none()
            .w(SIDEBAR_WIDTH)
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_chrome)
            .pt(TOP_BAR_HEIGHT)
            .px(px(8.))
            .pb(px(8.))
            .child(
                div()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Pages"),
            )
            // An empty part that takes all the free height, thus the next row goes to the bottom.
            .child(div().flex_1())
            .child(
                div()
                    .id("open-settings")
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
                    // An icon takes the text size of its parent as its size.
                    .child(div().text_size(TEXT_BODY).child(IconName::Settings))
                    .child("Settings")
                    .test_support(),
            )
            // Lets the tests find this element by its id. In the app, it does nothing.
            .test_support()
    }
}
