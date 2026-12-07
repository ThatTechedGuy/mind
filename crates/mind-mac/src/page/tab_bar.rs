//! What: the row of tabs at the top of the page area, and the `+` button that adds a tab.
//! Why: the user sees which notes are open, goes to one with a click, and closes the ones that
//! are not needed.
//! How: one element for each tab, as in a browser. A line runs under the tabs. The active tab
//! has the colour of the page and covers the line, thus it joins the bar below it. The × of a tab shows while the pointer is on the tab. The
//! empty part of the row moves the window, as a title bar of macOS does.

use gpui_kit::{
    Context, MouseButton, MouseDownEvent, Pixels, SharedString, TestSupportExt as _,
    assets::IconName, div, prelude::*, px,
};

use super::{PageView, Tab};
use crate::theme::{Palette, RADIUS_SMALL, TEXT_BODY, TOP_BAR_HEIGHT, Theme};

/// The height of a tab. The tabs sit at the bottom of the row.
const TAB_HEIGHT: Pixels = px(32.);

/// The widest that a tab gets. When many tabs do not fit, they all get narrower.
const TAB_MAX_WIDTH: Pixels = px(220.);

impl PageView {
    /// The row of tabs.
    pub(super) fn tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("tab-bar")
            .relative()
            .flex_none()
            .h(TOP_BAR_HEIGHT)
            .px(px(8.))
            .flex()
            .items_end()
            .gap(px(2.))
            .bg(palette.bg_chrome)
            // The line under the tabs. It is drawn before the tabs, thus the active tab covers it
            // and joins the bar below. A border would draw over the tabs.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.))
                    .bg(palette.divider),
            )
            .children(
                self.tabs
                    .iter()
                    .enumerate()
                    .map(|(index, tab)| self.tab(index, tab, palette, cx)),
            )
            .child(
                div()
                    .id("new-tab")
                    .flex_none()
                    .size(px(28.))
                    .mb(px(2.))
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
                    .on_click(cx.listener(|this, _, _, cx| this.new_tab(cx)))
                    .child(IconName::Plus)
                    .test_support(),
            )
            .child(
                // The rest of the row. A drag here moves the window, and a double-click zooms
                // it, as on the title bar of a Mac app.
                div().flex_1().h_full().on_mouse_down(
                    MouseButton::Left,
                    |event: &MouseDownEvent, window, _| {
                        if event.click_count == 2 {
                            window.titlebar_double_click();
                        } else {
                            window.start_window_move();
                        }
                    },
                ),
            )
    }

    /// One tab: the page icon, the title, and the × button.
    fn tab(
        &self,
        index: usize,
        tab: &Tab,
        palette: &'static Palette,
        cx: &mut Context<Self>,
        // `use<>`: the tab borrows nothing, thus the row can make the next tab with `cx`.
    ) -> impl IntoElement + use<> {
        let active = index == self.active;
        let title = match tab.page.as_ref().map(|page| page.title()) {
            None => "New tab",
            Some("") => "Untitled",
            Some(title) => title,
        };
        // The × shows while the pointer is anywhere on this tab, thus each tab is its own group.
        let group = SharedString::from(format!("tab-{index}"));
        div()
            .id(("tab", index as u64))
            .group(group.clone())
            // Each tab takes an equal share of the row, up to its widest.
            .flex_1()
            .min_w_0()
            .max_w(TAB_MAX_WIDTH)
            .h(TAB_HEIGHT)
            .pl(px(10.))
            .pr(px(4.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded_t(RADIUS_SMALL)
            .text_color(if active {
                palette.content_primary
            } else {
                palette.content_secondary
            })
            .when(active, |this| this.bg(palette.bg_base))
            .when(!active, |this| {
                this.cursor_pointer().hover(|style| {
                    style
                        .bg(palette.bg_hover)
                        .text_color(palette.content_primary)
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| this.activate(index, cx)))
            .child(
                div()
                    .flex_none()
                    .text_size(TEXT_BODY)
                    .child(IconName::FileText),
            )
            .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
            .child(
                div()
                    .id(("close-tab", index as u64))
                    .flex_none()
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    // A clear colour, not `invisible`, keeps the button in its place and lets it
                    // get the click.
                    .text_color(palette.content_secondary.alpha(0.))
                    .group_hover(group, |style| style.text_color(palette.content_secondary))
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // The click must not also reach the tab, which would make it active.
                        cx.stop_propagation();
                        this.close(index, cx);
                    }))
                    .child(IconName::Close)
                    .test_support(),
            )
            .test_support()
            // The tests read the title of a tab from its label.
            .aria_label(title.to_owned())
    }
}
