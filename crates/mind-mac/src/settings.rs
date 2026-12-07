//! What: the settings screen. It opens over the window, as in Notion.
//! Why: the user changes how Mind works here, such as the theme.
//! How: a view that the main window makes when the settings open and drops when they close.
//! It keeps the open tab, thus a click on a tab draws the panel again at once.
//! A click outside the panel or on its close button closes it.

mod appearance;
#[cfg(feature = "frame-meter")]
mod diagnostics;

use gpui_kit::{
    AnyElement, Context, Div, MouseButton, Stateful, TestSupportExt as _, Window, assets::IconName,
    div, prelude::*, px, relative,
};

use crate::{
    app::actions::CloseSettings,
    theme::{
        Palette, RADIUS_LARGE, RADIUS_SMALL, ROW_HEIGHT, TEXT_BODY, TEXT_SMALL, TOP_BAR_HEIGHT,
        Theme, WEIGHT_MEDIUM, modal_shadow,
    },
};

/// The settings screen. `Settings::default()` opens on the first tab.
#[derive(Default)]
pub struct Settings {
    open_tab: Tab,
    /// Whether the frame meter is on. The main window keeps it up to date.
    #[cfg(feature = "frame-meter")]
    frame_meter_on: bool,
}

impl Settings {
    /// Returns the settings with the switch of the frame meter in the state `on`.
    #[cfg(feature = "frame-meter")]
    pub fn with_frame_meter_on(mut self, on: bool) -> Self {
        self.frame_meter_on = on;
        self
    }

    /// Shows the new state of the frame meter on its switch.
    #[cfg(feature = "frame-meter")]
    pub fn set_frame_meter_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.frame_meter_on = on;
        cx.notify();
    }
}

/// A tab of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Appearance,
    #[cfg(feature = "frame-meter")]
    Diagnostics,
}

/// The tabs, in the order that they show: the tab, the element id, the label, and the icon.
const TABS: &[(Tab, &str, &str, IconName)] = &[
    (
        Tab::Appearance,
        "tab-appearance",
        "Appearance",
        IconName::Palette,
    ),
    #[cfg(feature = "frame-meter")]
    (
        Tab::Diagnostics,
        "tab-diagnostics",
        "Diagnostics",
        IconName::Cpu,
    ),
];

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let content: AnyElement = match self.open_tab {
            Tab::Appearance => appearance::Appearance.into_any_element(),
            #[cfg(feature = "frame-meter")]
            Tab::Diagnostics => diagnostics::Diagnostics {
                frame_meter_on: self.frame_meter_on,
            }
            .into_any_element(),
        };
        div()
            .id("settings-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.modal_backdrop)
            // The panel stays clear of the window buttons and the window edges.
            .p(TOP_BAR_HEIGHT)
            // Stops hover and clicks from reaching the window below.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.dispatch_action(Box::new(CloseSettings), cx);
            })
            .child(
                div()
                    .id("settings")
                    .w(px(860.))
                    .h(px(560.))
                    // In a small window, the panel gets smaller to fit in the margin.
                    .max_w(relative(1.))
                    .max_h(relative(1.))
                    .flex()
                    .flex_row()
                    .rounded(RADIUS_LARGE)
                    .overflow_hidden()
                    .bg(palette.bg_elevated)
                    .border_1()
                    .border_color(palette.divider)
                    .shadow(modal_shadow())
                    // A click in the panel must not reach the backdrop, which closes it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(self.tab_list(palette, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .relative()
                            .child(content)
                            .child(close_button(palette)),
                    )
                    .test_support(),
            )
    }
}

impl Settings {
    /// The list of tabs on the left. A click on a tab opens it.
    fn tab_list(&self, palette: &'static Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .w(px(220.))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(8.))
            .pt(px(12.))
            .bg(palette.bg_chrome)
            .child(
                div()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Settings"),
            )
            .children(TABS.iter().map(|&(tab, id, label, icon)| {
                let selected = tab == self.open_tab;
                div()
                    .id(id)
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(if selected {
                        palette.content_primary
                    } else {
                        palette.content_secondary
                    })
                    .when(selected, |this| this.bg(palette.bg_hover))
                    // Keep a hover style on every row, also the selected one, where it changes
                    // nothing. GPUI tracks hover only on an element with a hover style. A row that
                    // had none while selected keeps a stale "hovered" look when it is deselected.
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    // `notify` tells GPUI that this view changed and must draw again.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_tab = tab;
                        cx.notify();
                    }))
                    .child(div().text_size(TEXT_BODY).child(icon))
                    .child(label)
                    .test_support()
            }))
    }
}

/// The common top of a tab: its title over a line. The tab adds its rows below.
/// When the window is short, the tab scrolls.
fn tab_body(title: &'static str, palette: &Palette) -> Stateful<Div> {
    div()
        // A scroll position is state, and GPUI finds the state of an element by its id.
        .id("settings-tab-body")
        .size_full()
        .overflow_y_scroll()
        .px(px(48.))
        .pt(px(36.))
        .pb(px(36.))
        .child(
            div()
                .pb(px(12.))
                .border_b_1()
                .border_color(palette.divider)
                .text_size(TEXT_BODY)
                .font_weight(WEIGHT_MEDIUM)
                .child(title),
        )
}

/// The × button at the top right of the panel.
fn close_button(palette: &Palette) -> impl IntoElement {
    div()
        .id("settings-close")
        .absolute()
        .top(px(12.))
        .right(px(12.))
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_SMALL)
        .text_size(TEXT_BODY)
        .text_color(palette.content_secondary)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(palette.bg_hover)
                .text_color(palette.content_primary)
        })
        .active(|style| style.bg(palette.bg_pressed))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseSettings), cx))
        .child(IconName::Close)
        .test_support()
}
