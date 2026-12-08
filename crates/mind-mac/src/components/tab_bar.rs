//! What: the row of tabs at the top of the tabs area, and the `+` button that adds a tab.
//! Why: the user sees which notes are open, goes to one with a click, and closes the ones that
//! are not needed.
//! How: one element for each tab, as in the tab bar of the Notion app. The tabs are square
//! and fill the height of the row. A thin line is at the left of each tab and at the right of
//! the last one. The active tab has the colour of the page and no line under it, thus it joins
//! the page. The other tabs have the colour of the row, and a line under them, as the rest of
//! the row has. All the tabs have one width: an equal share of the row, from `TAB_MIN_WIDTH`
//! to `TAB_MAX_WIDTH`. The width comes from the window width, thus the row is not measured.
//! When the tabs do not fit, they scroll, and the `+` stays on the right. The title of an
//! inactive tab is cut and fades out, thus it shows more text than with `…`. A note tab shows
//! only its title. The Library tab also shows the Library icon. The × of a tab
//! shows while the pointer is on the tab. A narrow inactive tab has no ×. The empty part of the
//! row moves the window, as a title bar of macOS does. The tabs container gives the titles,
//! the active tab, and the callbacks for the clicks.

use std::rc::Rc;

use gpui_kit::{
    App, MouseButton, MouseDownEvent, Pixels, Rgba, SharedString, TestSupportExt as _, Window,
    assets::IconName, div, linear_color_stop, linear_gradient, prelude::*,
};

use crate::{
    app::assets::LIBRARY_ICON,
    components::OnClick,
    theme::{
        BORDER, ICON_BUTTON, ICON_SIZE, LINE_UI, Palette, RADIUS_SMALL, SIDEBAR_WIDTH, SPACE,
        SPACE_L, TAB_BAR_BUTTON, TAB_BAR_HEIGHT, TAB_CLOSE_MIN_WIDTH, TAB_MAX_WIDTH, TAB_MIN_WIDTH,
        TEXT_TAB, Theme, WEIGHT_REGULAR,
    },
};

/// A callback for a click on the tab at an index.
pub type OnTab = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One tab, as the row shows it.
pub struct TabItem {
    /// The title: the title of the note, "Untitled", "New tab", or "Library".
    pub title: String,
    /// `true` for the tab of the Library, which also shows the Library icon.
    pub library: bool,
}

/// The row of tabs.
#[derive(IntoElement)]
pub struct TabBar {
    /// The tabs, from left to right.
    pub tabs: Vec<TabItem>,
    /// The index of the active tab.
    pub active: usize,
    /// Makes the tab at the index active.
    pub on_activate: OnTab,
    /// Closes the tab at the index.
    pub on_close: OnTab,
    /// Adds a tab.
    pub on_new_tab: OnClick,
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The sidebar always shows, with a fixed width, thus the row has the rest of the window.
        // The `+` button and the space at its two sides take a part of the row.
        let room = window.viewport_size().width - SIDEBAR_WIDTH - TAB_BAR_BUTTON - SPACE * 2.;
        let width = (room / self.tabs.len() as f32)
            .floor()
            .clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
        div()
            .id("tab-bar")
            .relative()
            .flex_none()
            .h(TAB_BAR_HEIGHT)
            .flex()
            .bg(palette.bg_chrome)
            .child(
                div()
                    .id("tab-strip")
                    .min_w_0()
                    .h_full()
                    .flex()
                    .overflow_x_scroll()
                    .children(
                        self.tabs
                            .iter()
                            .enumerate()
                            .map(|(index, tab)| self.tab(index, tab, width, palette)),
                    ),
            )
            .child(
                // The `+` is not in the strip, thus it stays on the screen when the strip
                // scrolls.
                div()
                    .flex_none()
                    .h_full()
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(palette.divider)
                    .child(
                        div()
                            .id("new-tab")
                            .size(TAB_BAR_BUTTON)
                            .rounded(RADIUS_SMALL)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(ICON_SIZE)
                            .text_color(palette.content_secondary)
                            .cursor_pointer()
                            .hover(|style| style.bg(palette.bg_hover))
                            .active(|style| style.bg(palette.bg_pressed))
                            .on_click({
                                let on_new_tab = self.on_new_tab.clone();
                                move |_, window, cx| on_new_tab(window, cx)
                            })
                            .child(IconName::Plus)
                            .test_support(),
                    ),
            )
            .child(
                // The rest of the row. A drag here moves the window, and a double-click zooms
                // it, as on the title bar of a Mac app.
                div()
                    .flex_1()
                    .h_full()
                    .border_b_1()
                    .border_color(palette.divider)
                    .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
                        if event.click_count == 2 {
                            window.titlebar_double_click();
                        } else {
                            window.start_window_move();
                        }
                    }),
            )
    }
}

impl TabBar {
    /// One tab, `width` wide: the title, the Library icon before it on the Library tab, and the
    /// × button.
    fn tab(
        &self,
        index: usize,
        tab: &TabItem,
        width: Pixels,
        palette: &'static Palette,
        // `use<>`: the tab borrows nothing, thus the row can make the next tab.
    ) -> impl IntoElement + use<> {
        let active = index == self.active;
        let title = tab.title.as_str();
        // The hover colour is clear, thus it is put on the colour of the row. A fade must end
        // in a solid colour to hide the text under it.
        let hover = palette.bg_chrome.blend(palette.bg_hover);
        let fill = if active {
            palette.bg_base
        } else {
            palette.bg_chrome
        };
        // As in Notion, the padding is a quarter of the width, between 8 and 16 px.
        let padding = (width / 4.).clamp(SPACE, SPACE_L);
        // The × button has the same space to the right edge as to the top and bottom edges.
        let close_inset = (TAB_BAR_HEIGHT - ICON_BUTTON) / 2.;
        // The × shows while the pointer is anywhere on this tab, thus each tab is its own group.
        let group = SharedString::from(format!("tab-{index}"));
        div()
            .id(("tab", index as u64))
            .group(group.clone())
            .relative()
            .flex_none()
            .w(width)
            .h_full()
            .px(padding)
            .flex()
            .items_center()
            .gap(SPACE)
            .overflow_hidden()
            .border_l_1()
            .when(index + 1 == self.tabs.len(), |this| this.border_r_1())
            // The line under an inactive tab takes 1 px of its height. The same space under
            // the active tab keeps the titles of all the tabs on one line.
            .map(|this| {
                if active {
                    this.pb(BORDER)
                } else {
                    this.border_b_1()
                }
            })
            .border_color(palette.divider)
            .bg(fill)
            .text_size(TEXT_TAB)
            .line_height(LINE_UI)
            // The same weight as the note rows of the sidebar.
            .font_weight(WEIGHT_REGULAR)
            .text_color(if active {
                palette.content_primary
            } else {
                palette.content_secondary
            })
            .when(!active, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(hover).text_color(palette.content_primary))
            })
            .on_click({
                let on_activate = self.on_activate.clone();
                move |_, window, cx| on_activate(index, window, cx)
            })
            .when(tab.library, |this| {
                this.child(
                    div()
                        .id(("tab-icon", index as u64))
                        .flex_none()
                        .text_size(ICON_SIZE)
                        .child(LIBRARY_ICON)
                        .test_support(),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    // The active tab ends a long title with `…`. The others cut it and fade it
                    // out, thus they show more of the title.
                    .when(active, |this| this.text_ellipsis())
                    .child(title.to_owned()),
            )
            .when(!active, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right(padding)
                        .w(SPACE)
                        .bg(fade(palette.bg_chrome, 1.))
                        .group_hover(group.clone(), |style| style.bg(fade(hover, 1.))),
                )
            })
            .when(active || width > TAB_CLOSE_MIN_WIDTH, |this| {
                // The × sits on a box of the colour of the tab, which fades in over the title.
                let solid = ICON_BUTTON + close_inset * 2.;
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .pl(SPACE_L + close_inset)
                        .pr(close_inset)
                        .flex()
                        .items_center()
                        .bg(fade(
                            if active { palette.bg_base } else { hover },
                            SPACE_L / (SPACE_L + solid),
                        ))
                        // Opacity 0, not `invisible`, keeps the button in its place and lets it
                        // get the click.
                        .opacity(0.)
                        .group_hover(group, |style| style.opacity(1.))
                        .child(
                            div()
                                .id(("close-tab", index as u64))
                                .size(ICON_BUTTON)
                                .rounded(RADIUS_SMALL)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(ICON_SIZE)
                                .text_color(palette.content_tertiary)
                                .hover(|style| style.bg(palette.bg_hover))
                                .on_click({
                                    let on_close = self.on_close.clone();
                                    move |_, window, cx| {
                                        // The click must not also reach the tab, which would
                                        // make it active.
                                        cx.stop_propagation();
                                        on_close(index, window, cx);
                                    }
                                })
                                .child(IconName::Close)
                                .test_support(),
                        ),
                )
            })
            .test_support()
            // The tests read the title of a tab from its label.
            .aria_label(title.to_owned())
    }
}

/// A fill that goes from clear on the left to `colour` at `end`, a fraction of the width, and
/// stays `colour` to the right edge.
fn fade(colour: Rgba, end: f32) -> gpui_kit::Background {
    linear_gradient(
        90.,
        linear_color_stop(colour.alpha(0.), 0.),
        linear_color_stop(colour, end),
    )
}
