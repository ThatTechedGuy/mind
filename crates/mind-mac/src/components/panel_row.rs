//! What: This file is responsible for a row with two lines of text in a panel: a version of a page, a page
//! in the Trash, or a change that met.
//! Why: the lists look the same, and all their rows have one height, thus a long list draws only the rows
//! on the screen.
//! How: a component with an optional icon at the left, a line of text, a small grey line under it, and an
//! optional part at the right, such as the buttons of the row. A row that the user can select has a click.
//! A row with a tooltip shows its whole text, which a small window can cut.

use gpui_kit::{
    AnyElement, App, ElementId, SharedString, TestSupportExt as _, Window,
    component::tooltip::Tooltip, div, prelude::*,
};

use crate::{
    components::{OnClick, controls::ControlStates as _},
    theme::{LINE_SMALL, LINE_UI, PANEL_ROW_HEIGHT, RADIUS_SMALL, SPACE, TEXT_SMALL, Theme},
};

/// A row of a panel.
#[derive(IntoElement)]
pub struct PanelRow {
    /// The element id.
    pub id: ElementId,
    /// The part at the left.
    pub icon: Option<AnyElement>,
    /// The first line.
    pub text: SharedString,
    /// The second line.
    pub detail: SharedString,
    /// The part at the right.
    pub end: Option<AnyElement>,
    /// Whether the row is the selected one, and the click that selects it. `None` for a row that the user
    /// cannot select.
    pub select: Option<(bool, OnClick)>,
    /// The text that shows when the pointer stays on the row.
    pub tooltip: Option<SharedString>,
}

impl RenderOnce for PanelRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let label = format!("{}, {}", self.text, self.detail);
        div()
            .id(self.id)
            .w_full()
            .h(PANEL_ROW_HEIGHT)
            .px(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .rounded(RADIUS_SMALL)
            .when_some(self.select, |row, (selected, on_click)| {
                row.control_states(palette)
                    .when(selected, |row| row.bg(palette.bg_hover))
                    .on_click(move |_, window, cx| on_click(window, cx))
            })
            .when_some(self.tooltip, |row, tip| {
                row.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .children(self.icon)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().line_height(LINE_UI).child(self.text))
                    .child(
                        div()
                            .truncate()
                            .text_size(TEXT_SMALL)
                            .line_height(LINE_SMALL)
                            .text_color(palette.content_secondary)
                            .child(self.detail),
                    ),
            )
            .children(self.end)
            .test_support()
            .aria_label(label)
    }
}
