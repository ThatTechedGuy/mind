//! What: the menu of a note: Add to favourites (or Remove from favourites), Duplicate, Rename,
//! Move to trash, Open in new tab, Open in new window, and Open in side peek, and at the bottom,
//! when the note was last changed and how long its text is. It also has the `…` button that
//! opens it from a row.
//! Why: as in Notion, the commands for one note are next to the note in each list. The sidebar
//! and the Library show the same menu, thus a note has the same commands in each place.
//! How: `page_menu` fills a GPUI Kit menu. It does the favourite and the Trash on the library
//! itself, and gives the other commands to the view that shows the row, because only that view
//! knows where to rename the note or where to open it. The menu asks the database for the
//! length of the text when it opens, and the bottom of the menu fills in when the database
//! answers, about a millisecond later. `OpenPageMenu` keeps an open menu in a view, and
//! `menu_button` draws the `…` button of a row. Only the row with the open menu wraps its
//! button in a popover, thus the closed rows cost no more than a button.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Context, DismissEvent, ElementId, Entity, Focusable as _, SharedString,
    Subscription, TestSupportExt as _, Window,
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
use mind_core::{Page, PageStats};

use crate::{
    app::commands::RenameNote,
    components::{
        OnClick,
        popup_side::{Align, PopupSide},
    },
    services::library::Library,
    theme::{
        ICON_SIZE, LINE_SMALL, MENU_WIDTH_WIDE, Palette, SPACE_2XS, SPACE_XS, TEXT_SMALL, Theme,
        WEIGHT_MEDIUM,
    },
};

/// A command of the menu that the view of the row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageCommand {
    /// Make a copy of the note.
    Duplicate,
    /// Open the rename popover under the row.
    Rename,
    /// Show the note in a new tab.
    OpenInNewTab,
    /// Show the note in a new window.
    OpenInNewWindow,
    /// Show the note in the side peek.
    OpenInSidePeek,
}

/// Gives a command of the menu to the view of the row.
pub type OnPageCommand = Rc<dyn Fn(PageCommand, &mut Window, &mut App)>;

/// Fills `menu` with the items of the menu of `page`.
pub fn page_menu(
    menu: PopupMenu,
    page: &Page,
    library: &Entity<Library>,
    on_command: OnPageCommand,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let palette = Theme::global(cx).palette();
    let id = page.id();
    let favourite = page.favourite().is_some();
    let stats = Rc::new(Cell::new(None));
    let loading = library.read(cx).pages_service().stats(id);
    cx.spawn({
        let stats = stats.clone();
        async move |menu, cx| match loading.await {
            Ok(loaded) => {
                stats.set(Some(loaded));
                // The menu can have closed. Then nothing draws it.
                let _ = menu.update(cx, |_, cx| cx.notify());
            }
            Err(error) => eprintln!("mind: the facts of the note did not load: {error}"),
        }
    })
    .detach();
    // The items call back into the library. A weak handle does not keep it alive.
    let library = library.downgrade();
    let item = |label: &'static str, name: IconName, command: PageCommand| {
        let on_command = on_command.clone();
        PopupMenuItem::new(label)
            .icon(icon(name, palette))
            .on_click(move |_, window, cx| on_command(command, window, cx))
    };
    // The width of a menu in the design standard.
    menu.min_w(MENU_WIDTH_WIDE)
        .item(
            // As in Notion, the first item adds the note to the favourites, or removes it when
            // it is already there.
            if favourite {
                PopupMenuItem::new("Remove from favourites").icon(icon(IconName::StarOff, palette))
            } else {
                PopupMenuItem::new("Add to favourites").icon(icon(IconName::Star, palette))
            }
            .on_click({
                let library = library.clone();
                move |_, _, cx| {
                    let _ = library.update(cx, |library, cx| {
                        library.set_favourite(id, !favourite, cx);
                    });
                }
            }),
        )
        .separator()
        .item(item("Duplicate", IconName::Copy, PageCommand::Duplicate))
        .item(
            // The action only shows its shortcut, ⌘⇧R. The click runs the handler.
            item("Rename", IconName::PenLine, PageCommand::Rename).action(Box::new(RenameNote)),
        )
        .item(
            // Red, as each command that deletes.
            PopupMenuItem::new("Move to trash")
                .icon(icon(IconName::Trash, palette))
                .danger()
                .on_click(move |_, _, cx| {
                    let _ = library.update(cx, |library, cx| library.trash(id, cx));
                }),
        )
        .separator()
        .item(item(
            "Open in new tab",
            IconName::SquareArrowOutUpRight,
            PageCommand::OpenInNewTab,
        ))
        .item(item(
            "Open in new window",
            IconName::AppWindowMac,
            PageCommand::OpenInNewWindow,
        ))
        .item(item(
            "Open in side peek",
            IconName::PanelRight,
            PageCommand::OpenInSidePeek,
        ))
        .separator()
        .item(
            // Text, not a command: a disabled item cannot be clicked or selected.
            PopupMenuItem::element(move |_, _| footer(stats.get(), palette)).disabled(true),
        )
}

/// The open menu of one row of a view. `K` tells which row: a view can show a note in more
/// than one row.
pub struct OpenPageMenu<K> {
    /// The row of the menu.
    pub key: K,
    /// The menu. The view keeps it while it is open, thus it keeps its keyboard selection from
    /// one frame to the next.
    pub menu: Entity<PopupMenu>,
    /// The side of the `…` button where the menu opens.
    pub side: PopupSide,
    /// The listener that drops the menu when it closes.
    _dismiss: Subscription,
}

impl<K: 'static> OpenPageMenu<K> {
    /// Makes the menu of `page` for the row `key` of a view. `slot` gives the place in the view
    /// that keeps the menu; it is emptied when the menu closes.
    pub fn new<V: 'static>(
        key: K,
        page: &Page,
        library: &Entity<Library>,
        on_command: OnPageCommand,
        slot: fn(&mut V) -> &mut Option<Self>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let (page, library) = (page.clone(), library.clone());
        // A click on the `…` button opens the menu, thus the pointer is on the button.
        let side = PopupSide::at_pointer(Align::Left, window);
        let menu = PopupMenu::build(window, cx, move |menu, _, cx| {
            side.fit(page_menu(menu, &page, &library, on_command, cx))
        });
        let dismiss = cx.subscribe(&menu, move |view, _, _: &DismissEvent, cx| {
            *slot(view) = None;
            cx.notify();
        });
        Self {
            key,
            menu,
            side,
            _dismiss: dismiss,
        }
    }
}

/// The `…` button of a row, with the id `id`. It shows while the pointer is on the row `group`,
/// and while `open` has the open menu of the row and its side. A click on it calls `on_open`, or closes the
/// open menu.
pub fn menu_button(
    id: impl Into<ElementId>,
    index: usize,
    group: &SharedString,
    open: Option<(&Entity<PopupMenu>, PopupSide)>,
    on_open: OnClick,
    cx: &App,
) -> AnyElement {
    let button = Button::new(id).ghost().xsmall().icon(IconName::Ellipsis);
    let button = match open {
        Some((menu, side)) => {
            let (menu, focus) = (menu.clone(), menu.focus_handle(cx));
            let dismiss = menu.downgrade();
            Popover::new(("row-menu-popover", index as u64))
                // The popover focuses the menu when it opens, thus the arrow keys move in it.
                .track_focus(&focus)
                // The menu draws its own panel, and closes itself on a click outside.
                .appearance(false)
                .overlay_closable(false)
                .anchor(side.anchor)
                .open(true)
                .on_open_change(move |open, _, cx| {
                    if !open {
                        let _ = dismiss.update(cx, |_, cx| cx.emit(DismissEvent));
                    }
                })
                .trigger(button)
                .content(move |_, _, _| menu.clone())
                .into_any_element()
        }
        None => button.into_any_element(),
    };
    let menu_is_open = open.is_some();
    div()
        .id(("row-menu-box", index as u64))
        .flex_none()
        // A clear button, not a hidden one, keeps its place, thus the title does not move.
        .when(!menu_is_open, |this| {
            this.opacity(0.)
                .group_hover(group.clone(), |style| style.opacity(1.))
        })
        .on_click(move |_, window, cx| {
            // The click must not also reach the row, which would open the note.
            cx.stop_propagation();
            // A click on the button of the open menu closes it: the popover does that.
            if !menu_is_open {
                on_open(window, cx);
            }
        })
        .child(button)
        .into_any_element()
}

/// An icon of a menu item: all of the same size, in the grey of the icons, as in Notion.
pub fn icon(name: IconName, palette: &Palette) -> Icon {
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
