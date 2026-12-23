//! What: This file is responsible for the menu of the pages that a typed "[[" opens. The menu shows
//! the pages whose title matches the typed text, and "New page" for a title that no page has.
//! Why: as in Notion, the user links to a page with the keyboard only. The editor keeps the state of
//! the menu, thus this part only draws.
//! How: one `RenderOnce` type with the frame and the items of the slash menu. It gets the items, the
//! index of the active item, the height that the menu can have, and the scroll position. A click on
//! an item gives it to `on_pick`. Each item has the id `("link-item", index)`, and its label is the
//! title of its page, or "New page" and the title.

use gpui_kit::{
    App, Pixels, ScrollHandle, SharedString, TestSupportExt as _, Window, div, prelude::*,
};
use mind_core::PageRow;

use crate::{
    components::{
        OnPick,
        page_filters::title_text,
        page_row::page_icon,
        shown_title,
        slash_menu::{menu_item, menu_panel, sign_box},
    },
    theme::{SLASH_ICON, SPACE, Theme},
};

/// One item of the menu.
#[derive(Clone)]
pub enum LinkItem {
    /// Link to this page.
    Page(Box<PageRow>),
    /// Make a page with this title, and link to it.
    New(String),
}

/// The menu of the pages.
#[derive(IntoElement)]
pub struct LinkMenu {
    /// The pages that match the typed text, the best first, and then "New page".
    pub items: Vec<LinkItem>,
    /// The index of the active item in `items`: Enter picks it.
    pub active: usize,
    /// The text above the items, such as when the pages did not load.
    pub message: Option<&'static str>,
    /// The most height of the menu, with its frame. A longer menu scrolls.
    pub max_height: Pixels,
    /// The scroll position of the items. The editor scrolls the active item into view.
    pub scroll: ScrollHandle,
    /// Gives the item that the user clicked.
    pub on_pick: OnPick<LinkItem>,
}

impl RenderOnce for LinkMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let items = self.items.into_iter().enumerate().map(|(index, item)| {
            let (sign, name, label) = match &item {
                LinkItem::Page(row) => (
                    // The icon has the width of the sign box of the other items.
                    div()
                        .flex_none()
                        .w(SLASH_ICON)
                        .flex()
                        .justify_center()
                        .child(page_icon(row.page(), ("link-icon", index as u64)))
                        .into_any_element(),
                    title_text(row, palette),
                    shown_title(row.page().title()).to_owned(),
                ),
                LinkItem::New(title) => {
                    let label = format!("New page “{title}”");
                    let name = SharedString::from(label.clone()).into_any_element();
                    (sign_box("+", palette).into_any_element(), name, label)
                }
            };
            let on_pick = self.on_pick.clone();
            menu_item(("link-item", index as u64), index == self.active, palette)
                .on_click(move |_, window, cx| on_pick(item.clone(), window, cx))
                .child(sign)
                .child(div().flex_1().min_w_0().truncate().child(name))
                .test_support()
                .aria_label(label)
        });
        let message = self.message.map(|message| {
            div()
                .px(SPACE)
                .text_color(palette.content_tertiary)
                .child(message)
        });
        menu_panel("link-menu", self.max_height, &self.scroll, theme)
            .children(items)
            .children(message)
            .test_support()
    }
}
