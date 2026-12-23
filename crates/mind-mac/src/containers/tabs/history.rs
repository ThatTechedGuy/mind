//! What: This file is responsible for the history of the tabs. It goes back and forward in the active
//! tab, and takes the notes that went to the Trash out of all the tabs.
//! Why: as in a browser, the user goes back to a note with one click. An arrow must never go to a
//! note that is in the Trash.
//! How: methods of `TabsView`. `mind-core` has the rules, and each tab keeps a `TabHistory`. A step
//! changes the history at once, and drops the load of the note before it. Thus quick clicks cannot
//! mix two notes. A step loads the note again, and the note that it leaves saves its text when its
//! last view closes.
//!
//! The histories are not kept after a restart, because the tabs are not. Undo of a move to the Trash
//! brings back the notes, and not their tabs or their places in a history.

use std::collections::HashSet;

use super::*;

impl TabsView {
    /// Goes one step back or forward in the active tab. The tab stays active, also when another tab
    /// shows the same note. With no place in that direction, it does nothing.
    pub(super) fn go(&mut self, step: HistoryStep, window: &mut Window, cx: &mut Context<Self>) {
        let mut history = self.tabs[self.active].history.clone();
        if history.go(step).is_some() {
            self.show_history(history, window, cx);
        }
    }

    /// Gives the active tab `history`, and shows its place. The tab does not change when the library
    /// does not have the note, such as before the notes load.
    pub(super) fn show_history(
        &mut self,
        history: TabHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match history.now() {
            None => {}
            Some(Visit::Library) => {
                self.tabs[self.active].history = history;
                self.show_library(window, cx);
            }
            Some(Visit::Page(id)) => {
                if let Some(page) = self.library.read(cx).page(id).cloned() {
                    self.tabs[self.active].history = history;
                    self.show_page(page, window, cx);
                }
            }
        }
    }

    /// Closes the tabs and the side peek of the notes `ids`, which went to the Trash, and takes the
    /// notes out of the histories of the other tabs.
    pub(super) fn remove_trashed(&mut self, ids: &HashSet<PageId>, cx: &mut Context<Self>) {
        // The loops go over the tabs and their histories, because a branch can have thousands of
        // notes.
        let went = |tab: &Tab| {
            tab.page
                .as_ref()
                .is_some_and(|page| ids.contains(&page.id()))
        };
        while let Some(index) = self.tabs.iter().rposition(went) {
            self.close(index, cx);
        }
        if self.peek.as_ref().is_some_and(went) {
            self.close_side_peek(cx);
        }
        self.closed
            .retain(|history| !matches!(history.now(), Some(Visit::Page(id)) if ids.contains(&id)));
        let open = self.tabs.iter_mut().map(|tab| &mut tab.history);
        for history in open.chain(&mut self.closed) {
            history.remove(ids);
        }
        // An arrow of the bar can have no place to go to now.
        cx.notify();
    }
}
