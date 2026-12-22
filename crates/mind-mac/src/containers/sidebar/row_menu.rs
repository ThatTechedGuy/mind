//! What: This file is responsible for the menu of a note in the sidebar. It opens from the `…`
//! button of its row.
//! Why: as in Notion, the commands for one note are next to the note in the list.
//! How: the menu and the button are the ones that the Library also shows: see `page_menu`. The
//! sidebar keeps the open menu, and does the commands that need the row: "Add a page inside" and
//! "Duplicate" scroll to the new note, and "Rename" opens the rename popover under the row. A
//! favourite note has two rows, thus the menu also keeps the section of its row.

use std::rc::Rc;

use gpui_kit::{AnyElement, App, Context, SharedString, Window};
use mind_core::PageId;

use super::{Section, Sidebar, SidebarEvent};
use crate::containers::page_menu::{self, OnPageCommand, OpenPageMenu, PageCommand};

/// The open menu of one row: the note and the section of the row.
pub(super) type RowMenu = OpenPageMenu<(PageId, Section)>;

impl Sidebar {
    /// Opens the menu of the note `id` under the `…` button of its row in `section`.
    pub(super) fn open_menu(
        &mut self,
        id: PageId,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        // The items call back into this view. A weak handle does not keep the view alive.
        let sidebar = cx.entity().downgrade();
        let on_command: OnPageCommand = {
            let page = page.clone();
            Rc::new(move |command, window: &mut Window, cx: &mut App| {
                let page = page.clone();
                let _ = sidebar.update(cx, |this, cx| match command {
                    PageCommand::AddInside => this.create_page(Some(id), cx),
                    PageCommand::Duplicate => this.duplicate_page(id, cx),
                    PageCommand::Rename => this.open_rename_popover(id, section, window, cx),
                    PageCommand::OpenInNewTab => cx.emit(SidebarEvent::OpenInNewTab(page)),
                    PageCommand::OpenInNewWindow => cx.emit(SidebarEvent::OpenInNewWindow(page)),
                    PageCommand::OpenInSidePeek => cx.emit(SidebarEvent::OpenInSidePeek(page)),
                });
            })
        };
        self.menu = Some(OpenPageMenu::new(
            (id, section),
            &page,
            &self.library,
            on_command,
            |sidebar: &mut Self| &mut sidebar.menu,
            window,
            cx,
        ));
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
        let open = self
            .menu
            .as_ref()
            .filter(|menu| menu.key == (id, section))
            .map(|menu| (&menu.menu, menu.side));
        let (_, button_id) = section.ids();
        let sidebar = cx.entity().downgrade();
        page_menu::menu_button(
            (button_id, index as u64),
            index,
            group,
            open,
            Rc::new(move |window, cx| {
                let _ = sidebar.update(cx, |this, cx| this.open_menu(id, section, window, cx));
            }),
            cx,
        )
    }
}
