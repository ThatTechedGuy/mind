//! What: the Diagnostics tab of the settings: the frame meter on or off.
//! Why: tools that measure the app are for checks, not for daily use. They have their own place.
//! How: a switch that sends the same command as View → Frame Meter. The app has this tab only in
//! a build with the `frame-meter` feature.

use gpui_kit::{App, Window, component::switch::Switch, div, prelude::*};

use crate::{
    app::actions::ToggleFrameMeter,
    theme::{SPACE_L, SPACE_XL, TEXT_SMALL, Theme},
};

/// The Diagnostics tab.
#[derive(IntoElement)]
pub struct Diagnostics {
    /// Whether the frame meter is on.
    pub frame_meter_on: bool,
}

impl RenderOnce for Diagnostics {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        super::tab_body("Diagnostics", palette).child(
            div()
                .pt(SPACE_XL)
                .flex()
                .items_center()
                .justify_between()
                .gap(SPACE_L)
                .child(
                    div().child("Frame meter").child(
                        div()
                            .text_size(TEXT_SMALL)
                            .text_color(palette.content_secondary)
                            .child("Show the frame times at the bottom right of the window."),
                    ),
                )
                .child(
                    Switch::new("frame-meter-switch")
                        .checked(self.frame_meter_on)
                        .color(palette.accent)
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(ToggleFrameMeter), cx);
                        }),
                ),
        )
    }
}
