//! What: the rename popover of a note in the sidebar: in one line, a button with the icon of the
//! note and a text input with its title. The icon button opens the icon picker: an "Emoji" tab
//! and an "Icons" tab with the line icons of the app, which set the icon of the note, and a
//! "Remove" button, which removes it.
//! Why: as in Notion, "Rename" in the menu of a note changes its title and its icon in one
//! place. The title changes at once in each place that shows it. The icon shows only in the
//! sidebar.
//! How: only the row with the open popover is wrapped in a GPUI Kit popover, thus the closed
//! rows cost no more than before. Each change of the title text, and each pick of an icon, goes
//! to the library at once. Enter or a click outside closes the popover. Esc closes it and puts
//! back the title from before. Each tab is a fixed list in groups, and the picker draws only
//! the open tab, and only while it is open.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, Focusable as _, Pixels, ScrollHandle,
    StyleRefinement, Subscription, TestSupportExt as _, Window,
    base::{
        Selectable,
        input::{Escape, InputEvent, InputState},
    },
    canvas,
    component::popover::Popover,
    div,
    prelude::*,
    px,
};
use mind_core::PageId;

use super::{Section, Sidebar};
use crate::{
    components::{
        note_icon::{LINE_ICONS, line_icon_value},
        page_row::page_icon,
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

/// The count of emoji in one line of the picker. The popover is as wide as one line.
const COLUMNS: f32 = 10.;

/// The most that the groups of the icon picker take in height: 12 lines of icons with their
/// group names. A longer tab scrolls.
const PICKER_HEIGHT: Pixels = px(360.);

/// A tab of the icon picker.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PickerTab {
    Emoji,
    Icons,
}

/// The open rename popover of one row.
pub(super) struct RenamePopover {
    /// The note of the row.
    pub(super) id: PageId,
    /// The section of the row. A favourite note has two rows, and only this one shows the
    /// popover.
    pub(super) section: Section,
    /// The title from before the popover opened, which Esc puts back.
    original: String,
    /// The input of the title.
    pub(super) input: Entity<InputState>,
    /// `true` while the icon picker shows.
    picker: bool,
    /// The open tab of the icon picker. It stays when the picker closes and opens again.
    tab: PickerTab,
    /// The scroll position of the groups of the icon picker.
    groups_scroll: ScrollHandle,
    /// `true` until the input gets the focus. The popover draws its content only from the
    /// frame after it opens, and a focus on an input that is not on the screen is lost.
    needs_focus: Rc<Cell<bool>>,
    /// The listener for the input.
    _events: Subscription,
}

/// The row under the popover. A popover needs a trigger that it can mark as open. The row
/// shows that its popover is open with its own colour, thus the mark does nothing.
#[derive(IntoElement)]
struct Trigger(AnyElement);

impl RenderOnce for Trigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

impl Selectable for Trigger {
    fn selected(self, _: bool) -> Self {
        self
    }

    fn is_selected(&self) -> bool {
        false
    }
}

impl Sidebar {
    /// Opens the rename popover under the row of the note `id` in `section`, with all the title
    /// selected.
    pub(super) fn open_rename_popover(
        &mut self,
        id: PageId,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let library = self.library.read(cx);
        let Some(page) = library.pages().iter().find(|page| page.id() == id) else {
            return;
        };
        let title = page.title().to_owned();
        self.rename = None;
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Untitled")
                .default_value(title.clone())
        });
        let events = cx.subscribe(&input, move |sidebar, input, event, cx| match event {
            InputEvent::Change => {
                let title = input.read(cx).value().to_string();
                sidebar
                    .library
                    .update(cx, |library, cx| library.rename(id, &title, cx));
            }
            // Enter ends the rename. The title is already saved.
            InputEvent::PressEnter { .. } => {
                sidebar.popover = None;
                cx.notify();
            }
            _ => {}
        });
        self.popover = Some(RenamePopover {
            id,
            section,
            original: title,
            input,
            picker: false,
            tab: PickerTab::Emoji,
            groups_scroll: ScrollHandle::new(),
            needs_focus: Rc::new(Cell::new(true)),
            _events: events,
        });
        cx.notify();
    }

    /// Closes the popover and puts back the title from before it, in each view and in the
    /// database. An icon that the user picked stays.
    fn cancel_popover(&mut self, cx: &mut Context<Self>) {
        let Some(popover) = self.popover.take() else {
            return;
        };
        if popover.input.read(cx).value() != popover.original {
            self.library.update(cx, |library, cx| {
                library.rename(popover.id, &popover.original, cx)
            });
        }
        cx.notify();
    }

    /// Shows or hides the icon picker. The title input keeps the focus, thus the user can
    /// still type.
    fn toggle_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(popover) = &mut self.popover {
            popover.picker = !popover.picker;
            popover
                .input
                .update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
        }
    }

    /// Gives the note of the popover the icon `icon`, or removes its icon with `None`, and
    /// hides the picker.
    fn pick_icon(&mut self, icon: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(popover) = &mut self.popover else {
            return;
        };
        popover.picker = false;
        popover
            .input
            .update(cx, |input, cx| input.focus(window, cx));
        let id = popover.id;
        self.library
            .update(cx, |library, cx| library.set_icon(id, icon, cx));
        cx.notify();
    }

    /// Returns `row`, the row at `index` in `section` of the note `id`. When the popover of
    /// this row is open, the row comes wrapped in the popover, which shows under it.
    pub(super) fn with_rename_popover(
        &self,
        row: AnyElement,
        index: usize,
        id: PageId,
        section: Section,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(open) = self
            .popover
            .as_ref()
            .filter(|popover| popover.id == id && popover.section == section)
        else {
            return row;
        };
        let Some(page) = self
            .library
            .read(cx)
            .pages()
            .iter()
            .find(|page| page.id() == id)
            .cloned()
        else {
            return row;
        };
        let palette = Theme::global(cx).palette();
        let title = open.input.read(cx).value().to_string();
        let line = div()
            .flex()
            .items_center()
            .gap(SPACE)
            .child(
                div()
                    .id("rename-icon")
                    .flex_none()
                    .size(ROW_HEIGHT)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(RADIUS_SMALL)
                    .border_1()
                    .border_color(palette.border_primary)
                    .cursor_pointer()
                    .hover(|style| style.bg(palette.bg_hover))
                    .active(|style| style.bg(palette.bg_pressed))
                    .when(open.picker, |this| this.bg(palette.bg_hover))
                    .on_click(cx.listener(|sidebar, _, window, cx| {
                        sidebar.toggle_picker(window, cx);
                    }))
                    .child(page_icon(&page, "rename-icon-image"))
                    .test_support(),
            )
            .child(
                div()
                    .id("rename-title")
                    .flex_1()
                    .min_w_0()
                    .h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .rounded(RADIUS_SMALL)
                    .border_1()
                    .border_color(palette.border_primary)
                    .bg(palette.bg_base)
                    .child(open.input.clone())
                    .test_support()
                    // The tests read the title in the input from the label.
                    .aria_label(title),
            );
        let content = div()
            .id("rename-popover-content")
            // As wide as one line of the grid of emoji.
            .w(ROW_HEIGHT * COLUMNS)
            .flex()
            .flex_col()
            .gap(SPACE)
            // The input does not use Esc, and sends it up to this element.
            .on_action(cx.listener(|sidebar, _: &Escape, _, cx| sidebar.cancel_popover(cx)))
            .child(line)
            .when(open.picker, |this| {
                this.child(self.icon_picker(open.tab, &open.groups_scroll, palette, cx))
            })
            .child(focus_once(&open.input, &open.needs_focus));
        let sidebar = cx.entity().downgrade();
        Popover::new(("rename-popover", index as u64))
            // The input gets the focus when the popover opens, thus the user can type at once.
            .track_focus(&open.input.focus_handle(cx))
            .anchor(Anchor::TopLeft)
            .open(true)
            // A click outside closes the popover. The title is already saved.
            .on_open_change(move |open, _, cx| {
                if !open {
                    let _ = sidebar.update(cx, |this, cx| {
                        this.popover = None;
                        cx.notify();
                    });
                }
            })
            // The row keeps the full width of the list.
            .trigger_style(StyleRefinement::default().w_full())
            .trigger(Trigger(row))
            .child(content)
            .into_any_element()
    }

    /// Shows the tab `tab` of the icon picker. The title input keeps the focus.
    fn show_picker_tab(&mut self, tab: PickerTab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(popover) = &mut self.popover {
            popover.tab = tab;
            popover
                .input
                .update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
        }
    }

    /// The icon picker: the "Emoji" and "Icons" tabs and the "Remove" button, then the groups
    /// of the open tab, each with its name above it.
    fn icon_picker(
        &self,
        open: PickerTab,
        scroll: &ScrollHandle,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = |text: &'static str| {
            div()
                .text_size(TEXT_SMALL)
                .font_weight(WEIGHT_MEDIUM)
                .text_color(palette.content_secondary)
                .child(text)
        };
        // One cell of the grid. A click gives the note the icon `value`.
        let cell = |id: (&'static str, u64), value: String, cx: &mut Context<Self>| {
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
                .on_click(cx.listener(move |sidebar, _, window, cx| {
                    sidebar.pick_icon(Some(value.clone()), window, cx);
                }))
        };
        let group = |name: &'static str, cells: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap(SPACE_XS)
                .child(label(name))
                .child(div().flex().flex_wrap().children(cells))
        };
        let mut groups = Vec::new();
        let mut index = 0u64;
        match open {
            PickerTab::Emoji => {
                for (name, emoji) in EMOJI {
                    let mut cells = Vec::new();
                    for &emoji in *emoji {
                        cells.push(
                            cell(("icon-choice", index), emoji.to_owned(), cx)
                                .child(emoji)
                                .into_any_element(),
                        );
                        index += 1;
                    }
                    groups.push(group(name, cells));
                }
            }
            PickerTab::Icons => {
                for (name, icons) in LINE_ICONS {
                    let mut cells = Vec::new();
                    for &icon in *icons {
                        cells.push(
                            cell(("line-icon-choice", index), line_icon_value(icon), cx)
                                .child(icon)
                                .into_any_element(),
                        );
                        index += 1;
                    }
                    groups.push(group(name, cells));
                }
            }
        }
        // A tab name. The open tab has the main text colour and a line under it, as in Notion.
        let tab = |id: &'static str, text: &'static str, tab: PickerTab, cx: &mut Context<Self>| {
            let active = tab == open;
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
                .on_click(cx.listener(move |sidebar, _, window, cx| {
                    sidebar.show_picker_tab(tab, window, cx);
                }))
                .child(text)
                .test_support()
        };
        div()
            .id("icon-picker")
            .flex()
            .flex_col()
            .gap(SPACE)
            .pt(SPACE_XS)
            .border_t_1()
            .border_color(palette.divider)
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
                            .child(tab("emoji-tab", "Emoji", PickerTab::Emoji, cx))
                            .child(tab("icons-tab", "Icons", PickerTab::Icons, cx)),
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
                            .on_click(cx.listener(|sidebar, _, window, cx| {
                                sidebar.pick_icon(None, window, cx);
                            }))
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
                            .track_scroll(scroll)
                            .flex()
                            .flex_col()
                            .gap(SPACE)
                            // Space after the last group, thus it does not touch the bottom.
                            .pb(SPACE)
                            .children(groups),
                    )
                    .child(scroll_fades(scroll, palette.bg_elevated)),
            )
            .test_support()
    }
}

/// An empty element that gives the focus to `input` after the first frame that draws it, when
/// `needs_focus` is `true`. As in Notion, all the title is then selected, thus typing replaces
/// it.
fn focus_once(input: &Entity<InputState>, needs_focus: &Rc<Cell<bool>>) -> impl IntoElement {
    let input = input.clone();
    let needs_focus = needs_focus.clone();
    canvas(
        move |_, window, cx| {
            if needs_focus.replace(false) {
                // After the frame, the input is on the screen and can keep the focus.
                window.defer(cx, move |window, cx| {
                    input.update(cx, |input, cx| {
                        input.focus(window, cx);
                        input.select_all(window, cx);
                    });
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}
