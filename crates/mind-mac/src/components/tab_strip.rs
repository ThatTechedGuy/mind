//! What: This file is responsible for a row of tab names in a page, with a `+` that adds a tab.
//! It also has `tab_name`, the look of one name, which the icon picker also uses.
//! Why: as in Notion, a tabs block shows the names of its tabs in one row, and the active name
//! has a line under it. The window tab bar is chrome with a × on each tab and a window drag,
//! thus it does not fit here. The names of the icon picker have the look that a tabs block
//! needs, thus the two use one `tab_name`.
//! How: `TabStrip` is one `RenderOnce` type. It gets the names, the active index, the input of
//! a rename, and the callbacks. A click on a name picks it, and the second click of a
//! double-click renames it. A right click opens its menu. While a name is renamed, an input is
//! in its place, and Esc in it calls `on_escape`. A mouse down on a name or on `+` does not
//! reach the row, thus it does not select the block. The strip has the id `("tab-strip",
//! block)`. Each name has the id `("tab-name", index)`, its label is the name, and the active
//! name is selected.

use gpui_kit::{
    App, Div, ElementId, Entity, MouseButton, SharedString, Stateful, TestSupportExt as _, Window,
    assets::IconName,
    base::input::{Escape, InputState},
    div,
    prelude::*,
};

use crate::{
    components::{OnClick, OnPick, controls::icon_button},
    theme::{
        BORDER, ICON_BUTTON, LINE_UI, Palette, SPACE, SPACE_XS, TAB_NAME_FIELD_WIDTH,
        TAB_UNDERLINE, TEXT_UI, Theme, WEIGHT_REGULAR,
    },
};

/// One tab name, with no text. The active name has the main text colour and a line under it,
/// as in Notion. The caller adds the text, its size, and the clicks.
pub fn tab_name(id: impl Into<ElementId>, active: bool, palette: &Palette) -> Stateful<Div> {
    let primary = palette.content_primary;
    div()
        .id(id)
        .flex_none()
        .px(SPACE)
        .py(SPACE_XS)
        .border_b(TAB_UNDERLINE)
        // A clear line keeps the height of each tab the same.
        .border_color(if active { primary } else { primary.alpha(0.) })
        .text_color(if active {
            primary
        } else {
            palette.content_secondary
        })
        .cursor_pointer()
        .hover(move |style| style.text_color(primary))
}

/// The row of the tab names of a tabs block.
#[derive(IntoElement)]
pub struct TabStrip {
    /// The index of the tabs block, for the id of the strip.
    pub block: usize,
    /// The names of the tabs, from left to right.
    pub names: Vec<SharedString>,
    /// The index of the active tab.
    pub active: usize,
    /// The index of the tab that the user renames now, and the input in its place.
    pub rename: Option<(usize, Entity<InputState>)>,
    /// Makes the tab at the index active.
    pub on_pick: OnPick<usize>,
    /// Starts a rename of the tab at the index.
    pub on_rename: OnPick<usize>,
    /// Opens the menu of the tab at the index.
    pub on_menu: OnPick<usize>,
    /// Ends a rename and keeps the old name.
    pub on_escape: OnClick,
    /// Adds a tab.
    pub on_add: OnClick,
}

impl RenderOnce for TabStrip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let names = self.names.iter().enumerate().map(|(index, name)| {
            let name_box = tab_name(("tab-name", index as u64), index == self.active, palette)
                // The row must not also get the mouse down, which selects the block.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            match &self.rename {
                Some((renamed, input)) if *renamed == index => {
                    let on_escape = self.on_escape.clone();
                    // The input does not use Esc, and sends it up to this element.
                    name_box
                        .w(TAB_NAME_FIELD_WIDTH)
                        .on_action(move |_: &Escape, window, cx| on_escape(window, cx))
                        .child(input.clone())
                }
                _ => {
                    let (on_pick, on_rename) = (self.on_pick.clone(), self.on_rename.clone());
                    let on_menu = self.on_menu.clone();
                    name_box
                        .whitespace_nowrap()
                        .on_click(move |event, window, cx| match event.click_count() {
                            2 => on_rename(index, window, cx),
                            _ => on_pick(index, window, cx),
                        })
                        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                            cx.stop_propagation();
                            on_menu(index, window, cx);
                        })
                        .child(name.clone())
                }
            }
            .test_support()
            .aria_label(name.clone())
            .aria_selected(index == self.active)
        });
        let on_add = self.on_add;
        div()
            .id(("tab-strip", self.block as u64))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(SPACE_XS)
            .overflow_x_scroll()
            .border_b(BORDER)
            .border_color(palette.divider)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            .children(names)
            .child(
                icon_button("tab-add", IconName::Plus, ICON_BUTTON, palette)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| on_add(window, cx))
                    .test_support()
                    .aria_label("Add a tab"),
            )
    }
}
