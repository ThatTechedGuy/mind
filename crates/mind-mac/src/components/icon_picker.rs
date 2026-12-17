//! What: This file is responsible for the icon picker. The picker has an "Emoji" tab, an "Icons"
//! tab with the line icons of the app, and a "Remove" button. A pick sets the icon of a note.
//! "Remove" removes it.
//! Why: the rename popover of a row and "Edit icon" for the selected rows of the Library pick an
//! icon in the same way. One component keeps them the same.
//! How: a component that draws the open tab, in groups, each with its name above it. A click
//! on a tab or a cell calls a callback of the container, which keeps the open tab.

use crate::theme::{BORDER, PICKER_HEIGHT, PICKER_WIDTH, TAB_UNDERLINE};
use gpui_kit::{
    AnyElement, App, Div, ScrollHandle, SharedString, TestSupportExt as _, Window, div, prelude::*,
};

use crate::{
    components::{
        OnPick,
        controls::ControlStates as _,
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
        div()
            .id("icon-picker")
            .w(PICKER_WIDTH)
            .flex()
            .flex_col()
            .gap(SPACE)
            .child(header(self.tab, &self.on_tab, &self.on_pick, palette))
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
                            .children(groups(self.tab, &self.on_pick, palette)),
                    )
                    .child(scroll_fades(&self.scroll, palette.bg_elevated)),
            )
            .test_support()
    }
}

/// The tab names on the left and the "Remove" button on the right.
fn header(
    open: PickerTab,
    on_tab: &OnPick<PickerTab>,
    on_pick: &OnPick<Option<String>>,
    palette: &'static Palette,
) -> Div {
    let on_pick = on_pick.clone();
    div()
        .flex()
        .items_center()
        .justify_between()
        .border_b(BORDER)
        .border_color(palette.divider)
        .child(
            div()
                .flex()
                .gap(SPACE_XS)
                .child(tab_name(
                    "emoji-tab",
                    "Emoji",
                    PickerTab::Emoji,
                    open,
                    on_tab,
                    palette,
                ))
                .child(tab_name(
                    "icons-tab",
                    "Icons",
                    PickerTab::Icons,
                    open,
                    on_tab,
                    palette,
                )),
        )
        .child(
            div()
                .id("remove-icon")
                .px(SPACE)
                .py(SPACE_2XS)
                .rounded(RADIUS_SMALL)
                .text_size(TEXT_SMALL)
                .text_color(palette.content_secondary)
                .control_states(palette)
                .on_click(move |_, window, cx| on_pick(None, window, cx))
                .child("Remove")
                .test_support(),
        )
}

/// A tab name. The open tab has the main text colour and a line under it, as in Notion.
fn tab_name(
    id: &'static str,
    text: &'static str,
    tab: PickerTab,
    open: PickerTab,
    on_tab: &OnPick<PickerTab>,
    palette: &'static Palette,
) -> impl IntoElement {
    let active = tab == open;
    let on_tab = on_tab.clone();
    div()
        .id(id)
        .px(SPACE)
        .py(SPACE_XS)
        .border_b(TAB_UNDERLINE)
        // A clear line keeps the height of each tab the same.
        .border_color(if active {
            palette.content_primary
        } else {
            palette.content_primary.alpha(0.)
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
}

/// The groups of the open tab.
fn groups(
    tab: PickerTab,
    on_pick: &OnPick<Option<String>>,
    palette: &'static Palette,
) -> Vec<AnyElement> {
    match tab {
        PickerTab::Emoji => tab_groups("icon-choice", EMOJI, str::to_owned, on_pick, palette),
        PickerTab::Icons => tab_groups(
            "line-icon-choice",
            LINE_ICONS,
            line_icon_value,
            on_pick,
            palette,
        ),
    }
}

/// The groups of one tab. Each cell gets the next number in its id.
fn tab_groups<T: Copy + IntoElement>(
    id: &'static str,
    tab: &[(&'static str, &[T])],
    value: fn(T) -> String,
    on_pick: &OnPick<Option<String>>,
    palette: &'static Palette,
) -> Vec<AnyElement> {
    let mut index = 0u64;
    let mut groups = Vec::with_capacity(tab.len());
    for &(name, items) in tab {
        let mut cells = Vec::with_capacity(items.len());
        for &item in items {
            cells.push(cell((id, index), value(item), item, on_pick, palette).into_any_element());
            index += 1;
        }
        groups.push(group(name, cells, palette).into_any_element());
    }
    groups
}

/// One cell of the grid. A click picks the icon `value`.
fn cell(
    id: (&'static str, u64),
    value: String,
    face: impl IntoElement,
    on_pick: &OnPick<Option<String>>,
    palette: &'static Palette,
) -> impl IntoElement {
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
        .control_states(palette)
        .test_support()
        .aria_label(value.clone())
        .on_click(move |_, window, cx| on_pick(Some(value.clone()), window, cx))
        .child(face)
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
