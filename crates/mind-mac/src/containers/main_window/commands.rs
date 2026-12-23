//! What: This file is responsible for the commands of the main window. They open and close the
//! settings and the search window, make a new page, hide the sidebar and change its width, and
//! rename the open note.
//! Why: each command joins two or more parts of the window, such as the sidebar and the tabs. Only
//! the main window knows all its parts.
//! How: methods of `MainWindow`. `render` connects them to the actions and to the drag of the edge
//! of the sidebar, and the listeners in `mod.rs` call them for the events of the parts.

use gpui_kit::{Axis, DragMoveEvent, Window, component::resizable::HandleEdge, prelude::*, rems};

use super::{MainWindow, ResizeSidebar};
use crate::{
    app::commands::{
        CloseSettings, CloseSidePeek, FindInPage, FindPage, NewTab, OpenSettings, RenameNote,
        ReopenClosedTab,
    },
    components::resize_edge::dragged_size,
    containers::{
        search_window::{SearchEvent, SearchWindow},
        settings::Settings,
    },
    services::library::Section,
    theme::{SIDEBAR_MAX_WIDTH, SIDEBAR_WIDTH, Theme},
};

impl MainWindow {
    /// Opens the search window with `hint` in its empty field. The page that the user picks
    /// shows in the active tab: the new tab after `+`, or the current tab after "Search" in
    /// the sidebar.
    pub(super) fn open_search(
        &mut self,
        hint: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let library = self.library.clone();
        // After Esc, the user types on where the caret was. When that text does not show, such as
        // after `+`, the window takes the focus back: see `_focus_lost`.
        let focus = window.focused(cx);
        let search = cx.new(|cx| SearchWindow::new(library, hint, window, cx));
        let events = cx.subscribe_in(&search, window, move |this, _, event, window, cx| {
            let mut closed = None;
            match event.clone() {
                SearchEvent::Open(page) => {
                    this.tabs.update(cx, |view, cx| view.open(page, window, cx));
                }
                SearchEvent::CreatePage => this.create_page_in_tab(window, cx),
                SearchEvent::Close => closed = focus.clone(),
            }
            this.search = None;
            window.focus(closed.as_ref().unwrap_or(&this.focus), cx);
            cx.notify();
        });
        self.search = Some((search, events));
        cx.notify();
    }

    /// Makes a new note, adds it to the sidebar, and shows it in the active tab.
    fn create_page_in_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (handle, tabs) = (window.window_handle(), self.tabs.downgrade());
        self.library.update(cx, |library, cx| {
            library.create(None, Section::Private, cx, move |page, cx| {
                // The title input of the page needs the window.
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = tabs.update(cx, |view, cx| view.open(page, window, cx));
                });
            });
        });
    }

    /// Hides the sidebar, or shows it again.
    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        self.sidebar_changed(cx);
    }

    /// Gives the sidebar the width at the pointer, during a drag of its edge, from 240 px to
    /// 480 px. `event` comes from the root, which starts at the left edge of the sidebar.
    pub(super) fn resize_sidebar(
        &mut self,
        event: &DragMoveEvent<ResizeSidebar>,
        cx: &mut Context<Self>,
    ) {
        let theme = Theme::global(cx);
        let width = dragged_size(Axis::Horizontal, HandleEdge::Trailing, event)
            .round()
            .clamp(theme.to_px(SIDEBAR_WIDTH), theme.to_px(SIDEBAR_MAX_WIDTH));
        // The width is kept in rems, thus the sidebar keeps its share of the app at each zoom.
        let width = rems(width / theme.rem_size());
        if width != self.sidebar_width {
            self.sidebar_width = width;
            self.sidebar_changed(cx);
        }
    }

    /// Tells the tabs area where it starts now, and draws again.
    fn sidebar_changed(&mut self, cx: &mut Context<Self>) {
        let left = if self.sidebar_open {
            self.sidebar_width
        } else {
            rems(0.)
        };
        self.tabs.update(cx, |tabs, cx| tabs.set_left(left, cx));
        cx.notify();
    }

    pub(super) fn rename_note(
        &mut self,
        _: &RenameNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // When a page above the note is closed in the tree, or when the sidebar is hidden, the
        // rename is in the title on the page.
        let in_row = self.sidebar_open
            && self
                .sidebar
                .update(cx, |sidebar, cx| sidebar.rename_open_note(window, cx));
        if !in_row {
            self.tabs
                .update(cx, |view, cx| view.rename_active(window, cx));
        }
    }

    pub(super) fn open_settings(
        &mut self,
        _: &OpenSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let people = self.library.read(cx).people_service().clone();
        self.settings = Some(cx.new(|cx| Settings::new(people, window, cx)));
        // The settings draw over the note, thus the keys must not go to the note. The full view
        // of an artifact closes when the editor loses the focus, because it would draw over them.
        window.focus(&self.focus, cx);
        // `notify` tells GPUI that this view changed and must draw again.
        cx.notify();
    }

    pub(super) fn close_settings(
        &mut self,
        _: &CloseSettings,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings = None;
        cx.notify();
    }

    pub(super) fn new_tab(&mut self, _: &NewTab, _: &mut Window, cx: &mut Context<Self>) {
        self.tabs.update(cx, |tabs, cx| tabs.new_tab(cx));
    }

    pub(super) fn reopen_closed_tab(
        &mut self,
        _: &ReopenClosedTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs
            .update(cx, |tabs, cx| tabs.reopen_closed_tab(window, cx));
    }

    pub(super) fn find_page(&mut self, _: &FindPage, window: &mut Window, cx: &mut Context<Self>) {
        // The settings draw over the search window. A second ⌘P keeps the typed text.
        self.settings = None;
        if self.search.is_none() {
            self.open_search("Search…", window, cx);
        }
    }

    pub(super) fn find_in_page(
        &mut self,
        _: &FindInPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The page is behind the settings and the search window.
        if self.settings.is_none() && self.search.is_none() {
            self.tabs
                .update(cx, |tabs, cx| tabs.find_in_page(window, cx));
        }
    }

    pub(super) fn close_side_peek(
        &mut self,
        _: &CloseSidePeek,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let closed = self
            .tabs
            .update(cx, |tabs, cx| tabs.close_side_peek_on_escape(cx));
        // With no side peek, another view can use Esc.
        if !closed {
            cx.propagate();
        }
    }
}
