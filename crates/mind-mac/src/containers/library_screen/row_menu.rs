//! What: This file is responsible for the menu of a row of the Library. It opens from the `…`
//! button of the row, or at the pointer on a right-click.
//! Why: as in the sidebar, the commands for one note are next to the note in the list.
//! How: the menu is the one that the sidebar also shows: see `page_menu`. The screen keeps the
//! open menu and does the commands that need the row: "Rename" opens the rename popover under
//! the row, and the commands that open the note ask the tabs.

use std::rc::Rc;

use gpui_kit::{
    App, Context, Focusable as _, Window, anchored, base::POPUP_PRIORITY, deferred, div, prelude::*,
};
use mind_core::PageId;

use super::{LibraryScreen, LibraryScreenEvent};
use crate::{
    containers::{
        page_menu::{OnPageCommand, OpenPageMenu, PageCommand},
        rename_popover::OpenRenamePopover,
    },
    services::library::Section,
    theme::{SPACE, Theme},
};

impl LibraryScreen {
    /// The commands of the menu of the note `id`, which this view does.
    pub(super) fn on_command(id: PageId, cx: &mut Context<Self>) -> OnPageCommand {
        let view = cx.entity().downgrade();
        Rc::new(move |command, window, cx| {
            let _ = view.update(cx, |this, cx| this.run(command, id, window, cx));
        })
    }

    /// Does `command` of the menu of the note `id`.
    pub(super) fn run(
        &mut self,
        command: PageCommand,
        id: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        let event = match command {
            PageCommand::AddInside => {
                self.create_page(Some(id), cx);
                return;
            }
            // The copy shows in the table when the library has it.
            PageCommand::Duplicate => {
                self.library.update(cx, |library, cx| {
                    library.duplicate(id, Section::Private, cx, |_, _| {});
                });
                return;
            }
            PageCommand::Rename => {
                self.popover = OpenRenamePopover::new(
                    id,
                    id,
                    &self.library,
                    |this: &mut Self| &mut this.popover,
                    window,
                    cx,
                );
                cx.notify();
                return;
            }
            PageCommand::OpenInNewTab => LibraryScreenEvent::OpenInNewTab(page),
            PageCommand::OpenInNewWindow => LibraryScreenEvent::OpenInNewWindow(page),
            PageCommand::OpenInSidePeek => LibraryScreenEvent::OpenInSidePeek(page),
        };
        cx.emit(event);
    }

    /// Opens the menu of the note `id` under the `…` button of its row.
    pub(super) fn open_menu(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        let on_command = Self::on_command(id, cx);
        self.menu = Some(OpenPageMenu::new(
            id,
            &page,
            &self.library,
            on_command,
            |this: &mut Self| &mut this.menu,
            window,
            cx,
        ));
        cx.notify();
    }

    /// Opens the menu of the note `id` at the pointer, after a right-click on its row. The menu
    /// opens below the pointer, or above it when the space below is too small.
    pub(super) fn open_pointer_menu(
        &mut self,
        id: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        let on_command = Self::on_command(id, cx);
        let menu = OpenPageMenu::new(
            id,
            &page,
            &self.library,
            on_command,
            |this: &mut Self| &mut this.pointer_menu,
            window,
            cx,
        );
        // The focused menu takes the arrow keys and Esc.
        menu.menu.focus_handle(cx).focus(window, cx);
        self.menu = None;
        self.pointer_menu = Some(menu);
        self.pointer_menu_at = window.mouse_position();
        cx.notify();
    }

    /// The menu that a right-click opened, at the pointer, over the rest of the window.
    pub(super) fn pointer_menu(&self, cx: &App) -> Option<impl IntoElement> {
        let open = self.pointer_menu.as_ref()?;
        Some(
            div().absolute().child(
                deferred(
                    anchored()
                        .position(self.pointer_menu_at)
                        .anchor(open.side.anchor)
                        .snap_to_window_with_margin(Theme::global(cx).to_px(SPACE))
                        .child(open.menu.clone()),
                )
                .with_priority(POPUP_PRIORITY),
            ),
        )
    }
}
