//! What: This file is responsible for closing tabs and the menu of a tab. It also handles ⌘⇧T,
//! which opens the tab that closed last.
//! Why: as in a browser, a tab closes from its ×, from its menu in groups, or when its note
//! goes to the Trash, and the last closed tab can come back.
//! How: methods of `TabsView`. Each closed tab with a note or the Library goes on a list.

use super::*;

impl TabsView {
    /// Closes tab `index`, and returns it. As in a browser, the tab on its right takes its
    /// place, or the tab on its left when it was the last. When no tab is left, an empty tab
    /// opens.
    pub(super) fn close(&mut self, index: usize, cx: &mut Context<Self>) -> Tab {
        let tab = self.tabs.remove(index);
        self.remember(&tab);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::default());
        }
        if index < self.active || self.active == self.tabs.len() {
            self.active -= 1;
        }
        self.selected(cx);
        tab
    }

    /// Does a command from the menu of tab `index`.
    pub(super) fn command(
        &mut self,
        index: usize,
        command: TabCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            TabCommand::MoveToSidePeek => self.move_to_side_peek(index, window, cx),
            TabCommand::CloseOthers => self.keep(index..index + 1, index, cx),
            TabCommand::CloseLeft => self.keep(index..self.tabs.len(), index, cx),
            TabCommand::CloseRight => self.keep(0..index + 1, index, cx),
            TabCommand::CloseAll => self.keep(0..0, 0, cx),
        }
    }

    /// Opens the menu of tab `index` under the tab, and focuses it, thus the arrow keys and Esc
    /// work in it.
    pub(super) fn open_tab_menu(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (count, note) = (self.tabs.len(), self.tabs[index].page.is_some());
        // A weak handle does not keep this view alive.
        let view = cx.entity().downgrade();
        let on_command: OnTabCommand = Rc::new(move |index, command, window, cx| {
            let _ = view.update(cx, |this, cx| this.command(index, command, window, cx));
        });
        // The menu opens under the tab bar, and is never taller than the space there.
        let height = TAB_BAR_HEIGHT.to_pixels(window.rem_size());
        let tab_bar = Bounds::new(point(px(0.), px(0.)), size(px(0.), height));
        let side = PopupSide::of(tab_bar, Align::Left, MENU_HEIGHT, window);
        let menu = PopupMenu::build(window, cx, move |menu, _, cx| {
            side.fit(tab_menu(menu, index, count, note, &on_command, cx))
        });
        menu.focus_handle(cx).focus(window, cx);
        let dismiss = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.tab_menu = None;
            cx.notify();
        });
        self.tab_menu = Some(TabMenu {
            index,
            menu,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// Keeps the tabs in `kept`, and closes the others. When the active tab closes, tab `index`
    /// becomes active. When no tab is left, an empty tab opens.
    pub(super) fn keep(&mut self, kept: Range<usize>, index: usize, cx: &mut Context<Self>) {
        let active = if kept.contains(&self.active) {
            self.active
        } else {
            index
        };
        for tab in self.tabs.drain(kept.end..).collect::<Vec<_>>() {
            self.remember(&tab);
        }
        for tab in self.tabs.drain(..kept.start).collect::<Vec<_>>() {
            self.remember(&tab);
        }
        self.active = active.saturating_sub(kept.start);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::default());
        }
        self.selected(cx);
    }

    /// Keeps what the closed `tab` showed, for ⌘⇧T. An empty tab is not kept.
    pub(super) fn remember(&mut self, tab: &Tab) {
        match (&tab.page, &tab.library_screen) {
            (Some(page), _) => self.closed.push(ClosedTab::Page(page.clone())),
            (None, Some(_)) => self.closed.push(ClosedTab::Library),
            (None, None) => {}
        }
    }

    /// Opens the tab that closed last again, on the right of the active tab, as in a browser.
    /// When no tab closed, it does nothing. When the tab is open again already, it becomes
    /// active.
    pub fn reopen_closed_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.closed.pop() else {
            return;
        };
        match tab {
            ClosedTab::Page(page) => self.open_in_new_tab(page, window, cx),
            ClosedTab::Library => {
                if !self.tabs.iter().any(|tab| tab.library_screen.is_some()) {
                    self.active += 1;
                    self.tabs.insert(self.active, Tab::default());
                }
                self.open_library(window, cx);
            }
        }
    }
}
