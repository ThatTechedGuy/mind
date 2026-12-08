//! What: the row of tabs at the top of the page area, and the `+` button that adds a tab.
//! Why: the user sees which notes are open, goes to one with a click, and closes the ones that
//! are not needed.
//! How: one element for each tab, as in a browser. The tabs are square, and sit in the middle
//! of the row, on the line of the window buttons, with the same space above, below, and between
//! them. A line runs under the full row. The active tab has the colour of the page and a
//! border. The × of a tab shows while the pointer is on the tab. The empty part of the row moves
//! the window, as a title bar of macOS does.

use gpui_kit::{
    Context, MouseButton, MouseDownEvent, Pixels, SharedString, TestSupportExt as _,
    assets::IconName, div, prelude::*, px,
};

use super::{PageView, Tab};
use crate::{
    library_screen::LIBRARY_ICON,
    theme::{
        BORDER, CONTROL_HEIGHT, ICON_BUTTON, Palette, SPACE, SPACE_IN_BORDER, TEXT_BODY,
        TOP_BAR_HEIGHT, Theme,
    },
};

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
            .px(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .bg(palette.bg_chrome)
            .border_b_1()
            .border_color(palette.divider)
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
                    .size(CONTROL_HEIGHT)
                    .flex()
                    .items_center()
                    .justify_center()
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
            None if tab.library_screen.is_some() => "Library",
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
            .h(CONTROL_HEIGHT)
            .pl(SPACE_IN_BORDER)
            // The × button has the same space to the right edge as to the top and bottom edges.
            // The × button has the same space to the right edge as to the top and bottom
            // edges, inside the border.
            .pr((CONTROL_HEIGHT - BORDER * 2. - ICON_BUTTON) / 2.)
            .flex()
            .items_center()
            .gap(SPACE)
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .text_color(if active {
                palette.content_primary
            } else {
                palette.content_secondary
            })
            .when(active, |this| {
                this.bg(palette.bg_base)
                    .border_color(palette.border_primary)
            })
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
                    .child(match tab.library_screen {
                        Some(_) => LIBRARY_ICON,
                        None => IconName::FileText,
                    }),
            )
            .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
            .child(
                div()
                    .id(("close-tab", index as u64))
                    .flex_none()
                    .size(ICON_BUTTON)
                    .flex()
                    .items_center()
                    .justify_center()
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
