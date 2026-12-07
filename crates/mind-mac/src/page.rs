//! What: the page area on the right of the window.
//! Why: the open note shows here. With no open note, a short message tells the user.
//! How: a column with the top bar, and below it the content.

use gpui_kit::{App, TestSupportExt as _, Window, div, prelude::*};

use crate::theme::{TEXT_BODY, TOP_BAR_HEIGHT, Theme};

/// The page area.
#[derive(IntoElement)]
pub struct Page;

impl RenderOnce for Page {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("page")
            .flex_1()
            // Lets the page get narrower than its content when the window is small.
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_base)
            .child(div().flex_none().h(TOP_BAR_HEIGHT))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(TEXT_BODY)
                    .text_color(palette.content_tertiary)
                    .child("No page is open"),
            )
            .test_support()
    }
}
