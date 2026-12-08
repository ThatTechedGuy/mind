//! What: the icon picker: an "Emoji" tab and an "Icons" tab with the line icons of the app, and a
//! "Remove" button. A pick sets the icon of a note, and "Remove" removes it.
//! Why: the rename popover of a row and "Edit icon" for the selected rows of the Library pick an
//! icon in the same way. One component keeps them the same.
//! How: a component that draws the open tab, in groups, each with its name above it. A click
//! on a tab or a cell calls a callback of the container, which keeps the open tab.

use gpui_kit::{
    AnyElement, App, Pixels, ScrollHandle, SharedString, TestSupportExt as _, Window, div,
    prelude::*, px,
};

use crate::{
    components::{
        OnPick,
        note_icon::{LINE_ICONS, line_icon_value},
        scroll_fades::scroll_fades,
    },
    theme::{
        Palette, RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_2XS, SPACE_XS, TEXT_BODY, TEXT_SMALL,
        Theme, WEIGHT_MEDIUM,
    },
};

/// The emoji of the icon picker, in groups, ten in each line.
const EMOJI: &[(&str, &[&str])] = &[
    (
        "People",
        &[
            "😀", "😃", "😄", "😁", "😆", "😅", "😂", "🙂", "😉", "😊", "😍", "🤔", "😎", "🥳",
            "😴", "🤯", "👍", "👏", "🙌", "💪",
        ],
    ),
    (
        "Nature",
        &[
            "🌱", "🌿", "🍀", "🌸", "🌻", "🌲", "🌵", "🌊", "🔥", "⭐", "🌙", "🌞", "🌈", "🐶",
            "🐱", "🦊", "🐻", "🐼", "🐝", "🦋",
        ],
    ),
    (
        "Food",
        &["🍎", "🍋", "🍓", "🍕", "🍔", "🍜", "🍣", "🍩", "🍪", "☕"],
    ),
    (
        "Objects",
        &[
            "📝", "📌", "📎", "📚", "📖", "📅", "📊", "💡", "🔑", "🔒", "🎯", "🎨", "🎵", "🎮",
            "💻", "📱", "🏠", "🚀", "🎁", "💼",
        ],
    ),
    (
        "Symbols",
        &["✅", "❌", "⚡", "💯", "❗", "❓", "💬", "🔔", "🏁", "🚩"],
    ),
];

/// The width of the picker: one line of ten cells of `ROW_HEIGHT`.
pub const PICKER_WIDTH: Pixels = px(30. * 10.);

/// The most that the groups take in height: 12 lines of icons with their group names. A longer
/// tab scrolls.
const PICKER_HEIGHT: Pixels = px(360.);

/// The height of a popover with the whole picker: the groups, the tabs, and the padding.
pub const PICKER_POPOVER_HEIGHT: Pixels = px(460.);

/// A tab of the icon picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerTab {
    /// The emoji, in groups.
    #[default]
    Emoji,
    /// The line icons of the app, in groups.
    Icons,
}

/// The icon picker.
#[derive(IntoElement)]
pub struct IconPicker {
    /// The open tab.
    pub tab: PickerTab,
    /// The scroll position of the groups. The container keeps it, thus the fades read it.
    pub scroll: ScrollHandle,
    /// Opens a tab.
    pub on_tab: OnPick<PickerTab>,
    /// Gives the icon that the user picked, or `None` after "Remove".
    pub on_pick: OnPick<Option<String>>,
}

impl RenderOnce for IconPicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let on_pick = self.on_pick;
        // One cell of the grid. A click picks the icon `value`.
        let cell = |id: (&'static str, u64), value: String| {
            let on_pick = on_pick.clone();
            div()
                .id(id)
                .size(ROW_HEIGHT)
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
                .test_support()
                .aria_label(value.clone())
                .on_click(move |_, window, cx| on_pick(Some(value.clone()), window, cx))
        };
        let mut groups = Vec::new();
        let mut index = 0u64;
        match self.tab {
            PickerTab::Emoji => {
                for (name, emoji) in EMOJI {
                    let mut cells = Vec::new();
                    for &emoji in *emoji {
                        cells.push(
                            cell(("icon-choice", index), emoji.to_owned())
                                .child(emoji)
                                .into_any_element(),
                        );
                        index += 1;
                    }
                    groups.push(group(name, cells, palette));
                }
            }
            PickerTab::Icons => {
                for (name, icons) in LINE_ICONS {
                    let mut cells = Vec::new();
                    for &icon in *icons {
                        cells.push(
                            cell(("line-icon-choice", index), line_icon_value(icon))
                                .child(icon)
                                .into_any_element(),
                        );
                        index += 1;
                    }
                    groups.push(group(name, cells, palette));
                }
            }
        }
        // A tab name. The open tab has the main text colour and a line under it, as in Notion.
        let tab = |id: &'static str, text: &'static str, tab: PickerTab| {
            let active = tab == self.tab;
            let on_tab = self.on_tab.clone();
            div()
                .id(id)
                .px(SPACE)
                .py(SPACE_XS)
                .border_b_2()
                .border_color(if active {
                    palette.content_primary
                } else {
                    gpui_kit::transparent_black().into()
                })
                .text_size(TEXT_SMALL)
                .font_weight(WEIGHT_MEDIUM)
                .text_color(if active {
                    palette.content_primary
                } else {
                    palette.content_secondary
                })
                .cursor_pointer()
                .hover(|style| style.text_color(palette.content_primary))
                .on_click(move |_, window, cx| on_tab(tab, window, cx))
                .child(text)
                .test_support()
        };
        div()
            .id("icon-picker")
            .w(PICKER_WIDTH)
            .flex()
            .flex_col()
            .gap(SPACE)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(palette.divider)
                    .child(
                        div()
                            .flex()
                            .gap(SPACE_XS)
                            .child(tab("emoji-tab", "Emoji", PickerTab::Emoji))
                            .child(tab("icons-tab", "Icons", PickerTab::Icons)),
                    )
                    .child(
                        div()
                            .id("remove-icon")
                            .px(SPACE)
                            .py(SPACE_2XS)
                            .rounded(RADIUS_SMALL)
                            .text_size(TEXT_SMALL)
                            .text_color(palette.content_secondary)
                            .cursor_pointer()
                            .hover(|style| {
                                style
                                    .bg(palette.bg_hover)
                                    .text_color(palette.content_primary)
                            })
                            .active(|style| style.bg(palette.bg_pressed))
                            .on_click(move |_, window, cx| on_pick(None, window, cx))
                            .child("Remove")
                            .test_support(),
                    ),
            )
            .child(
                div()
                    .relative()
                    .child(
                        // The groups scroll inside the popover, thus a long tab does not go out
                        // of the window.
                        div()
                            .id("icon-groups")
                            .max_h(PICKER_HEIGHT)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .flex()
                            .flex_col()
                            .gap(SPACE)
                            // Space after the last group, thus it does not touch the bottom.
                            .pb(SPACE)
                            .children(groups),
                    )
                    .child(scroll_fades(&self.scroll, palette.bg_elevated)),
            )
            .test_support()
    }
}

/// A group of cells with its name above it.
fn group(name: &'static str, cells: Vec<AnyElement>, palette: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(SPACE_XS)
        .child(
            div()
                .text_size(TEXT_SMALL)
                .font_weight(WEIGHT_MEDIUM)
                .text_color(palette.content_secondary)
                .child(SharedString::new_static(name)),
        )
        .child(div().flex().flex_wrap().children(cells))
}
