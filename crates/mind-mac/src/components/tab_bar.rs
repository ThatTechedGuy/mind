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
//! row moves the window, as a title bar of macOS does. A right click on a tab opens its menu
//! under the tab, thus the tab stays in view: move its note to the side peek, close the other
//! tabs, the tabs on its left or right, or all the tabs. The commands that have nothing to do
//! are disabled. The tabs container keeps the open menu, and gives the titles, the active tab,
//! and the callbacks for the clicks. When the sidebar is hidden, the row starts with an empty part under the window buttons and the sidebar button.

use std::rc::Rc;

use gpui_kit::{
    App, Entity, MouseButton, MouseDownEvent, Pixels, Rgba, SharedString, TestSupportExt as _,
    Window, anchored,
    assets::IconName,
    base::POPUP_PRIORITY,
    component::menu::{PopupMenu, PopupMenuItem},
    deferred, div, linear_color_stop, linear_gradient,
    prelude::*,
    px,
};

use crate::{
    app::assets::LIBRARY_ICON,
    components::OnClick,
    theme::{
        BORDER, ICON_BUTTON, ICON_SIZE, LINE_UI, MENU_WIDTH, Palette, RADIUS_SMALL, SPACE, SPACE_L,
        SPACE_XS, TAB_BAR_BUTTON, TAB_BAR_HEIGHT, TAB_CLOSE_MIN_WIDTH, TAB_MAX_WIDTH,
        TAB_MIN_WIDTH, TEXT_TAB, Theme, WEIGHT_REGULAR, WINDOW_CONTROLS_WIDTH,
    },
};

/// A callback for a click on the tab at an index.
pub type OnTab = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A command in the menu of a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabCommand {
    /// Shows the note of the tab in the side peek, and closes the tab.
    MoveToSidePeek,
    /// Closes all the tabs but this one.
    CloseOthers,
    /// Closes the tabs on the left of this one.
    CloseLeft,
    /// Closes the tabs on the right of this one.
    CloseRight,
    /// Closes all the tabs.
    CloseAll,
}

/// A callback for a command in the menu of the tab at an index.
pub type OnTabCommand = Rc<dyn Fn(usize, TabCommand, &mut Window, &mut App)>;

/// One tab, as the row shows it.
pub struct TabItem {
    /// The title: the title of the note, "Untitled", "New tab", or "Library".
    pub title: String,
    /// `true` for the tab of the Library, which also shows the Library icon.
    pub library: bool,
    /// `true` when the tab shows a note. Only such a tab can move to the side peek.
    pub note: bool,
}

/// The row of tabs.
#[derive(IntoElement)]
pub struct TabBar {
    /// The tabs, from left to right.
    pub tabs: Vec<TabItem>,
    /// The index of the active tab.
    pub active: usize,
    /// The left edge of the row in the window: the width of the sidebar, or 0 when it is hidden.
    pub left: Pixels,
    /// Makes the tab at the index active.
    pub on_activate: OnTab,
    /// Closes the tab at the index.
    pub on_close: OnTab,
    /// Adds a tab.
    pub on_new_tab: OnClick,
    /// The open menu and the index of its tab, when a menu is open.
    pub menu: Option<(usize, Entity<PopupMenu>)>,
    /// Opens the menu of the tab at the index.
    pub on_open_menu: OnTab,
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The row has the window less the sidebar. The window buttons, when the sidebar does not
        // hold them, the `+` button, and the space at its two sides take a part of the row.
        let inset = (WINDOW_CONTROLS_WIDTH - self.left).max(px(0.));
        let room = window.viewport_size().width - self.left - inset - TAB_BAR_BUTTON - SPACE * 2.;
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
            .when(inset > px(0.), |this| {
                this.child(
                    // Under the window buttons and the sidebar button. As the empty part of the
                    // row, it moves the window.
                    div()
                        .flex_none()
                        .w(inset)
                        .h_full()
                        .border_b_1()
                        .border_color(palette.divider)
                        .on_mouse_down(MouseButton::Left, move_window),
                )
            })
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
                    .on_mouse_down(MouseButton::Left, move_window),
            )
    }
}

/// Moves the window on a drag, and zooms it on a double-click, as the title bar of a Mac app
/// does.
fn move_window(event: &MouseDownEvent, window: &mut Window, _: &mut App) {
    if event.click_count == 2 {
        window.titlebar_double_click();
    } else {
        window.start_window_move();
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
            .on_mouse_down(MouseButton::Right, {
                let on_open_menu = self.on_open_menu.clone();
                move |_, window, cx| on_open_menu(index, window, cx)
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
            .children(
                self.menu
                    .as_ref()
                    .filter(|(menu_index, _)| *menu_index == index)
                    .map(|(_, menu)| {
                        // A box a little under the bottom left corner of the tab. The menu
                        // opens from it, over the rest of the window. It moves away from the
                        // edges of the window when it does not fit.
                        div()
                            .absolute()
                            .top(TAB_BAR_HEIGHT + SPACE_XS)
                            .left_0()
                            .child(
                                deferred(
                                    anchored()
                                        .snap_to_window_with_margin(px(8.))
                                        .child(menu.clone()),
                                )
                                .with_priority(POPUP_PRIORITY),
                            )
                    }),
            )
            .test_support()
            // The tests read the title of a tab from its label.
            .aria_label(title.to_owned())
    }
}

/// Adds the items of the menu of the tab at `index`, in a row of `count` tabs, to `menu`.
/// `note` is `true` when the tab shows a note.
pub fn tab_menu(
    menu: PopupMenu,
    index: usize,
    count: usize,
    note: bool,
    on_command: &OnTabCommand,
) -> PopupMenu {
    let item = |label: &'static str, command: TabCommand, enabled: bool| {
        let on_command = on_command.clone();
        PopupMenuItem::new(label)
            .disabled(!enabled)
            .on_click(move |_, window, cx| on_command(index, command, window, cx))
    };
    menu.min_w(MENU_WIDTH)
        .item(item("Move to side peek", TabCommand::MoveToSidePeek, note))
        .separator()
        .item(item("Close other tabs", TabCommand::CloseOthers, count > 1))
        .item(item(
            "Close tabs to the left",
            TabCommand::CloseLeft,
            index > 0,
        ))
        .item(item(
            "Close tabs to the right",
            TabCommand::CloseRight,
            index + 1 < count,
        ))
        .separator()
        .item(item("Close all tabs", TabCommand::CloseAll, true))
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
