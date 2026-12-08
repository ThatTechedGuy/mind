//! What: the menu of a note in the sidebar: Add to favourites (or Remove from favourites),
//! Duplicate, Rename, Move to trash, Open in new tab, Open in new window, and Open in side peek,
//! and at the bottom, when the note was last changed and how long its text is. It opens from the
//! `…` button of the row.
//! Why: as in Notion, the commands for one note are next to the note in the list.
//! How: the `…` button shows while the pointer is on the row, and while the menu is open. Only
//! the row with the open menu wraps its button in a GPUI Kit popover, thus the closed rows cost
//! no more than a button. The sidebar keeps the menu, and drops it when the menu closes. A
//! favourite note has two rows, thus the menu also keeps the section of its row. The database
//! counts the words on its own thread, and the bottom of the menu fills in when it answers,
//! about a millisecond later.

use gpui_kit::{
    Anchor, AnyElement, App, Context, DismissEvent, Entity, Focusable as _, SharedString,
    Subscription, TestSupportExt as _, WeakEntity, Window,
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        menu::{PopupMenu, PopupMenuItem},
        popover::Popover,
    },
    div,
    prelude::*,
};
use jiff::{Timestamp, tz::TimeZone};
use mind_core::{Page, PageId, PageStats};

use super::{Section, Sidebar, SidebarEvent};
use crate::{
    app::commands::RenameNote,
    theme::{
        ICON_SIZE, LINE_SMALL, MENU_WIDTH_WIDE, Palette, SPACE_2XS, SPACE_XS, TEXT_SMALL, Theme,
        WEIGHT_MEDIUM,
    },
};

/// The open menu of one row.
pub(super) struct RowMenu {
    /// The note of the row.
    pub(super) id: PageId,
    /// The section of the row. Only this row shows the menu.
    pub(super) section: Section,
    /// The menu. The sidebar keeps it while it is open, thus it keeps its keyboard selection
    /// from one frame to the next.
    menu: Entity<PopupMenu>,
    /// The time of the last change and the length of the text, when the database has answered.
    stats: Option<PageStats>,
    /// The listener that drops the menu when it closes.
    _dismiss: Subscription,
}

impl Sidebar {
    /// Opens the menu of the note `id` under the `…` button of its row in `section`.
    pub(super) fn open_menu(
        &mut self,
        id: PageId,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self
            .library
            .read(cx)
            .pages()
            .iter()
            .find(|page| page.id() == id)
            .cloned()
        else {
            return;
        };
        let palette = Theme::global(cx).palette();
        let favourite = page.favourite().is_some();
        // The items call back into this view. A weak handle does not keep the view alive.
        let sidebar = cx.entity().downgrade();
        let menu = PopupMenu::build(window, cx, move |menu, _, _| {
            let favourites = sidebar.clone();
            let duplicate = sidebar.clone();
            let rename = sidebar.clone();
            let trash = sidebar.clone();
            let new_tab = (sidebar.clone(), page.clone());
            let new_window = (sidebar.clone(), page.clone());
            let side_peek = (sidebar.clone(), page.clone());
            let stats = sidebar.clone();
            // The width of a menu in the design standard.
            menu.min_w(MENU_WIDTH_WIDE)
                .item(
                    // As in Notion, the first item adds the note to the favourites, or removes
                    // it when it is already there.
                    if favourite {
                        PopupMenuItem::new("Remove from favourites")
                            .icon(icon(IconName::StarOff, palette))
                    } else {
                        PopupMenuItem::new("Add to favourites").icon(icon(IconName::Star, palette))
                    }
                    .on_click(move |_, _, cx| {
                        let _ = favourites.update(cx, |this, cx| {
                            this.library.update(cx, |library, cx| {
                                library.set_favourite(id, !favourite, cx);
                            });
                        });
                    }),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Duplicate")
                        .icon(icon(IconName::Copy, palette))
                        .on_click(move |_, _, cx| {
                            let _ = duplicate.update(cx, |this, cx| this.duplicate_page(id, cx));
                        }),
                )
                .item(
                    PopupMenuItem::new("Rename")
                        .icon(icon(IconName::PenLine, palette))
                        // The action only shows its shortcut, ⌘⇧R. The click runs the handler,
                        // which opens the rename popover under the row.
                        .action(Box::new(RenameNote))
                        .on_click(move |_, window, cx| {
                            let _ = rename.update(cx, |this, cx| {
                                this.open_rename_popover(id, section, window, cx)
                            });
                        }),
                )
                .item(
                    // Red, as each command that deletes.
                    PopupMenuItem::new("Move to trash")
                        .icon(icon(IconName::Trash, palette))
                        .danger()
                        .on_click(move |_, _, cx| {
                            let _ = trash.update(cx, |this, cx| {
                                this.library.update(cx, |library, cx| library.trash(id, cx));
                            });
                        }),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Open in new tab")
                        .icon(icon(IconName::SquareArrowOutUpRight, palette))
                        .on_click(move |_, _, cx| emit(&new_tab, SidebarEvent::OpenInNewTab, cx)),
                )
                .item(
                    PopupMenuItem::new("Open in new window")
                        .icon(icon(IconName::AppWindowMac, palette))
                        .on_click(move |_, _, cx| {
                            emit(&new_window, SidebarEvent::OpenInNewWindow, cx);
                        }),
                )
                .item(
                    PopupMenuItem::new("Open in side peek")
                        .icon(icon(IconName::PanelRight, palette))
                        .on_click(move |_, _, cx| {
                            emit(&side_peek, SidebarEvent::OpenInSidePeek, cx);
                        }),
                )
                .separator()
                .item(
                    // Text, not a command: a disabled item cannot be clicked or selected.
                    PopupMenuItem::element(move |_, cx| {
                        let stats = stats
                            .upgrade()
                            .and_then(|sidebar| sidebar.read(cx).menu.as_ref()?.stats);
                        footer(stats, palette)
                    })
                    .disabled(true),
                )
        });
        let stats = self.library.read(cx).pages_service().stats(id);
        cx.spawn(async move |this, cx| match stats.await {
            Ok(stats) => {
                let _ = this.update(cx, |sidebar, cx| {
                    // The menu can have closed, or can be the menu of another note now.
                    if let Some(open) = sidebar.menu.as_mut().filter(|menu| menu.id == id) {
                        open.stats = Some(stats);
                        open.menu.update(cx, |_, cx| cx.notify());
                    }
                });
            }
            Err(error) => eprintln!("mind: the facts of the note did not load: {error}"),
        })
        .detach();
        let dismiss = cx.subscribe(&menu, |sidebar, _, _: &DismissEvent, cx| {
            sidebar.menu = None;
            cx.notify();
        });
        self.menu = Some(RowMenu {
            id,
            section,
            menu,
            stats: None,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// The `…` button of the row of the note `id` at `index` in `section`. It shows while the
    /// pointer is on the row `group`, and while its menu is open.
    pub(super) fn menu_button(
        &self,
        index: usize,
        id: PageId,
        section: Section,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open_menu = self
            .menu
            .as_ref()
            .filter(|menu| menu.id == id && menu.section == section);
        let (_, button_id) = section.ids();
        let button = Button::new((button_id, index as u64))
            .ghost()
            .xsmall()
            .icon(IconName::Ellipsis);
        let button = match open_menu {
            Some(open) => {
                let menu = open.menu.clone();
                let sidebar = cx.entity().downgrade();
                let focus = menu.focus_handle(cx);
                Popover::new(("row-menu-popover", index as u64))
                    // The popover focuses the menu when it opens, thus the arrow keys move in it.
                    .track_focus(&focus)
                    // The menu draws its own panel, and closes itself on a click outside.
                    .appearance(false)
                    .overlay_closable(false)
                    .anchor(Anchor::TopLeft)
                    .open(true)
                    .on_open_change(move |open, _, cx| {
                        if !open {
                            let _ = sidebar.update(cx, |this, cx| {
                                this.menu = None;
                                cx.notify();
                            });
                        }
                    })
                    .trigger(button)
                    .content(move |_, _, _| menu.clone())
                    .into_any_element()
            }
            None => button.into_any_element(),
        };
        let menu_is_open = open_menu.is_some();
        div()
            .id(("row-menu-box", index as u64))
            .flex_none()
            // A clear button, not a hidden one, keeps its place, thus the title does not move.
            .when(!menu_is_open, |this| {
                this.opacity(0.)
                    .group_hover(group.clone(), |style| style.opacity(1.))
            })
            .on_click(cx.listener(move |sidebar, _, window, cx| {
                // The click must not also reach the row, which would open the note.
                cx.stop_propagation();
                // A click on the button of the open menu closes it: the popover does that.
                if !menu_is_open {
                    sidebar.open_menu(id, section, window, cx);
                }
            }))
            .child(button)
            .into_any_element()
    }
}

/// An icon of a menu item: all of the same size, in the grey of the icons, as in Notion.
fn icon(name: IconName, palette: &Palette) -> Icon {
    Icon::new(name)
        .size(ICON_SIZE)
        .text_color(palette.content_secondary)
}

/// The bottom of the menu: who changed the note last, when, and the length of its text. The
/// lines keep their height while the database has not answered, thus the menu does not jump.
fn footer(stats: Option<PageStats>, palette: &Palette) -> AnyElement {
    let (edited, length) = match stats {
        Some(stats) => (
            edited_time(stats.edited()),
            format!(
                "{}, {}",
                count(stats.words(), "word"),
                count(stats.characters(), "character")
            ),
        ),
        None => (String::new(), String::new()),
    };
    let line = || div().min_h(LINE_SMALL);
    div()
        // The menu keeps a place for an icon in front of each item: 16 px of icon and 4 px of
        // space. The text goes into that place, thus it lines up with the left edge of the
        // icon lines, which start about 2 px inside their place.
        .ml(-(ICON_SIZE + SPACE_2XS))
        .py(SPACE_XS)
        .flex()
        .flex_col()
        .gap(SPACE_2XS)
        .text_size(TEXT_SMALL)
        .text_color(palette.content_tertiary)
        .child(
            line()
                .font_weight(WEIGHT_MEDIUM)
                .text_color(palette.content_secondary)
                .child("Last edited"),
        )
        // Mind has one user, thus each change is the user's.
        .child(line().child("You"))
        .child(
            line()
                .id("menu-edited")
                .child(edited.clone())
                .test_support()
                .aria_label(edited),
        )
        .child(
            line()
                .id("menu-length")
                .child(length.clone())
                .test_support()
                .aria_label(length),
        )
        .into_any_element()
}

/// The time of the last change, in the time zone of the Mac: "Dec 5, 2026, 7:43 PM".
fn edited_time(time: std::time::SystemTime) -> String {
    Timestamp::try_from(time).map_or(String::new(), |time| {
        time.to_zoned_datetime(TimeZone::system())
            .strftime("%b %-d, %Y, %-I:%M %p")
            .to_string()
    })
}

/// "1 word", "2 words".
fn count(number: usize, noun: &str) -> String {
    match number {
        1 => format!("1 {noun}"),
        _ => format!("{number} {noun}s"),
    }
}

/// Sends `event` with the page from the sidebar.
fn emit(
    (sidebar, page): &(WeakEntity<Sidebar>, Page),
    event: fn(Page) -> SidebarEvent,
    cx: &mut App,
) {
    let _ = sidebar.update(cx, |_, cx| cx.emit(event(page.clone())));
}
