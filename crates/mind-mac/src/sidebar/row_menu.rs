//! What: the menu of a note in the sidebar: Rename, Move to trash, Open in new tab, and Open
//! in new window. It opens from the `…` button of the row, or from a double-click on the row.
//! Why: as in Notion, the commands for one note are next to the note in the list.
//! How: the `…` button shows while the pointer is on the row, and while the menu is open. Only
//! the row with the open menu wraps its button in a GPUI Kit popover, thus the closed rows cost
//! no more than a button. The sidebar keeps the menu, and drops it when the menu closes.

use gpui_kit::{
    Anchor, AnyElement, App, Context, DismissEvent, Entity, Focusable as _, SharedString,
    Subscription, WeakEntity, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        menu::{PopupMenu, PopupMenuItem},
        popover::Popover,
    },
    div,
    prelude::*,
    px,
};
use mind_core::{Page, PageId};

use super::{Sidebar, SidebarEvent};
use crate::app::actions::RenameNote;

/// The open menu of one row.
pub(super) struct RowMenu {
    /// The note of the row.
    pub(super) id: PageId,
    /// The menu. The sidebar keeps it while it is open, thus it keeps its keyboard selection
    /// from one frame to the next.
    menu: Entity<PopupMenu>,
    /// The listener that drops the menu when it closes.
    _dismiss: Subscription,
}

impl Sidebar {
    /// Opens the menu of the note `id` under the `…` button of its row.
    pub(super) fn open_menu(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) {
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
        // The items call back into this view. A weak handle does not keep the view alive.
        let sidebar = cx.entity().downgrade();
        let menu = PopupMenu::build(window, cx, move |menu, _, _| {
            let rename = sidebar.clone();
            let trash = sidebar.clone();
            let new_tab = (sidebar.clone(), page.clone());
            let new_window = (sidebar.clone(), page.clone());
            // The width of a menu in the design standard.
            menu.min_w(px(220.))
                .item(
                    PopupMenuItem::new("Rename")
                        .icon(IconName::PenLine)
                        // The action only shows its shortcut, ⌘⇧R. The click runs the handler.
                        .action(Box::new(RenameNote))
                        .on_click(move |_, window, cx| {
                            let _ = rename.update(cx, |this, cx| this.start_rename(id, window, cx));
                        }),
                )
                .item(
                    // Red, as each command that deletes.
                    PopupMenuItem::new("Move to trash")
                        .icon(IconName::Trash)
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
                        .icon(IconName::ArrowUpRight)
                        .on_click(move |_, _, cx| emit(&new_tab, SidebarEvent::OpenInNewTab, cx)),
                )
                .item(
                    PopupMenuItem::new("Open in new window")
                        .icon(IconName::AppWindowMac)
                        .on_click(move |_, _, cx| {
                            emit(&new_window, SidebarEvent::OpenInNewWindow, cx);
                        }),
                )
        });
        let dismiss = cx.subscribe(&menu, |sidebar, _, _: &DismissEvent, cx| {
            sidebar.menu = None;
            cx.notify();
        });
        self.menu = Some(RowMenu {
            id,
            menu,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// The `…` button of the row at `index`. It shows while the pointer is on the row `group`,
    /// and while its menu is open.
    pub(super) fn menu_button(
        &self,
        index: usize,
        page: &Page,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = page.id();
        let open_menu = self.menu.as_ref().filter(|menu| menu.id == id);
        let button = Button::new(("row-menu", index as u64))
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
                    sidebar.open_menu(id, window, cx);
                }
            }))
            .child(button)
            .into_any_element()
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
