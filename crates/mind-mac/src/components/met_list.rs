//! What: This file is responsible for the list of the changes that met, in the Sync tab of the settings. Each
//! item tells what happened, on which page, and what the other version was. It has a button for the other
//! version of the page and a button that removes the item. A button removes all the items.
//! Why: the user did not see the merge, and must find the page, the line, and the other version. A list that
//! only grows would hide the new items, thus the user removes the items that are done.
//! How: a component. The settings own the list and give each click to a callback. A click on an item opens
//! its page, when the page is still there. The list shows eight items, then it scrolls, and it draws only
//! the items on the screen.

use std::rc::Rc;

use gpui_kit::{
    App, SharedString, TestSupportExt as _, UniformListScrollHandle, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    uniform_list,
};

use crate::{
    components::{OnClick, OnPick, panel_row::PanelRow, scroll_fades::scroll_fades},
    theme::{PANEL_ROW_HEIGHT, SPACE, SPACE_L, SPACE_XL, SPACE_XS, TEXT_SMALL, Theme},
};

/// The most items that show before the list scrolls.
const SHOWN_ITEMS: usize = 8;

/// One change that met.
#[derive(Debug, Clone, PartialEq)]
pub struct MetItem {
    /// What happened, on which page.
    pub summary: SharedString,
    /// The other version, or where it is.
    pub detail: SharedString,
    /// Whether a click opens the page: it is still there.
    pub opens: bool,
    /// Whether the page history has the version of the other device.
    pub has_version: bool,
}

/// The list of the changes that met.
#[derive(IntoElement)]
pub struct MetList {
    /// The items, the newest first.
    pub items: Rc<[MetItem]>,
    /// The scroll position of the items.
    pub scroll: UniformListScrollHandle,
    /// Opens the page of the item at this index, at its line.
    pub on_open: OnPick<usize>,
    /// Opens the other version of the page of the item at this index.
    pub on_version: OnPick<usize>,
    /// Removes the item at this index.
    pub on_remove: OnPick<usize>,
    /// Removes all the items.
    pub on_remove_all: OnClick,
}

impl RenderOnce for MetList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let count = self.items.len();
        let on_remove_all = self.on_remove_all.clone();
        let title = match count {
            1 => "1 change met".to_owned(),
            count => format!("{count} changes met"),
        };
        // The hint goes under the title and the button, and the button goes under the title when the window is
        // small, thus the title does not wrap and the button stays in the panel.
        let header = div()
            .pt(SPACE_XL)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_L)
                    .child(div().whitespace_nowrap().child(title.clone()))
                    .child(
                        Button::new("met-remove-all")
                            .outline()
                            .small()
                            .label("Remove all")
                            .on_click(move |_, window, cx| on_remove_all(window, cx)),
                    ),
            )
            .child(
                div()
                    .text_size(TEXT_SMALL)
                    .text_color(palette.content_secondary)
                    .child(
                        "Two devices changed the same thing, and Mind joined the changes. \
                         Each device that syncs lists them.",
                    ),
            );
        let scroll = self.scroll.clone();
        let rows = uniform_list("met-items", count, move |range, _, _| {
            range
                .map(|index| self.row(index).into_any_element())
                .collect()
        })
        .track_scroll(&scroll)
        .size_full();
        div()
            .id("met-list")
            .child(header)
            .child(
                div()
                    .mt(SPACE)
                    .h(PANEL_ROW_HEIGHT * count.min(SHOWN_ITEMS) as f32)
                    .relative()
                    .child(rows)
                    .child(scroll_fades(&scroll, palette.bg_elevated)),
            )
            .test_support()
            .aria_label(title)
    }
}

impl MetList {
    /// The row of the item at `index`.
    fn row(&self, index: usize) -> PanelRow {
        let item = &self.items[index];
        let button = |id: &'static str, icon, tooltip| {
            Button::new((id, index as u64))
                .small()
                .ghost()
                .icon(icon)
                .tooltip(tooltip)
        };
        let (on_version, on_remove) = (self.on_version.clone(), self.on_remove.clone());
        let buttons = div()
            .flex_none()
            .flex()
            .gap(SPACE_XS)
            .children(item.has_version.then(|| {
                button("met-version", IconName::Clock, "Open the other version").on_click(
                    move |_, window, cx| {
                        // The row under the button would open the page.
                        cx.stop_propagation();
                        on_version(index, window, cx);
                    },
                )
            }))
            .child(
                button("met-remove", IconName::X, "Remove from the list").on_click(
                    move |_, window, cx| {
                        cx.stop_propagation();
                        on_remove(index, window, cx);
                    },
                ),
            );
        let on_open = self.on_open.clone();
        let open: OnClick = Rc::new(move |window, cx| on_open(index, window, cx));
        PanelRow {
            id: ("met-item", index as u64).into(),
            icon: None,
            text: item.summary.clone(),
            detail: item.detail.clone(),
            end: Some(buttons.into_any_element()),
            select: item.opens.then_some((false, open)),
            tooltip: Some(format!("{} {}", item.summary, item.detail).into()),
        }
    }
}
