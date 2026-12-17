//! What: This file is responsible for the selected rows of the Library. It also has the commands
//! for all of them: open in tabs, add to the favourites, edit the icon, and move to the Trash.
//! Why: as in Notion, the checkbox of each row lets the user change many notes at once.
//! How: the screen keeps the ids of the selected notes. While some are selected, a bar in place
//! of the tabs shows the commands, and each command asks the library for the change.

use std::rc::Rc;

use gpui_kit::{App, Context};
use mind_core::{Page, PageId};

use super::{LibraryScreen, LibraryScreenEvent};
use crate::components::{
    icon_picker::{IconPicker, PickerTab},
    library_toolbar::SelectionBar,
};

impl LibraryScreen {
    /// Selects the row of the note `id`, or takes it out of the selection.
    pub(super) fn toggle(&mut self, id: PageId, cx: &mut Context<Self>) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
        if self.selected.is_empty() {
            self.icon_picker = None;
        }
        cx.notify();
    }

    /// The state of the checkbox of the header: `Some(true)` when all the rows are selected,
    /// `Some(false)` when none is, and `None` when some are.
    pub(super) fn select_all_state(&self) -> Option<bool> {
        if self.selected.is_empty() {
            Some(false)
        } else if self
            .list
            .rows
            .iter()
            .all(|row| self.selected.contains(&row.page().id()))
        {
            Some(true)
        } else {
            None
        }
    }

    /// Selects all the rows that loaded, or none when all of them are selected.
    pub(super) fn toggle_all(&mut self, cx: &mut Context<Self>) {
        if self.select_all_state() == Some(true) {
            self.selected.clear();
            self.icon_picker = None;
        } else {
            self.selected
                .extend(self.list.rows.iter().map(|row| row.page().id()));
        }
        cx.notify();
    }

    /// The selected notes, in the order of the table, as the library has them now.
    pub(super) fn selected_pages(&self, cx: &App) -> Vec<Page> {
        let library = self.library.read(cx);
        self.list
            .rows
            .iter()
            .map(|row| row.page().id())
            .filter(|id| self.selected.contains(id))
            .filter_map(|id| library.page(id).cloned())
            .collect()
    }

    /// Adds the selected notes to the favourites, or removes them when all are favourites.
    pub(super) fn favourite_selected(&mut self, cx: &mut Context<Self>) {
        let pages = self.selected_pages(cx);
        let favourite = !pages.iter().all(|page| page.favourite().is_some());
        self.library.update(cx, |library, cx| {
            for page in &pages {
                library.set_favourite(page.id(), favourite, cx);
            }
        });
    }

    /// Gives the selected notes the icon `icon`, or removes their icons with `None`, and closes
    /// the picker.
    pub(super) fn set_selected_icon(&mut self, icon: Option<String>, cx: &mut Context<Self>) {
        let ids: Vec<PageId> = self.selected.iter().copied().collect();
        self.library.update(cx, |library, cx| {
            for id in ids {
                library.set_icon(id, icon.clone(), cx);
            }
        });
        self.icon_picker = None;
        cx.notify();
    }

    /// Moves the selected notes to the Trash, and clears the selection.
    pub(super) fn trash_selected(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<PageId> = self.selected.drain().collect();
        self.icon_picker = None;
        self.library
            .update(cx, |library, cx| library.trash(ids, cx));
        cx.notify();
    }

    /// The bar of the selected rows.
    pub(super) fn selection_bar(&self, cx: &mut Context<Self>) -> SelectionBar {
        let favourites = self
            .selected_pages(cx)
            .iter()
            .all(|page| page.favourite().is_some());
        let view = cx.entity().downgrade();
        let icon_picker = self.icon_picker.map(|tab| {
            let (tab_view, pick_view) = (view.clone(), view);
            IconPicker {
                tab,
                scroll: self.icon_picker_scroll.clone(),
                on_tab: Rc::new(move |tab, _, cx| {
                    let _ = tab_view.update(cx, |this, cx| {
                        this.icon_picker = Some(tab);
                        cx.notify();
                    });
                }),
                on_pick: Rc::new(move |icon, _, cx| {
                    let _ = pick_view.update(cx, |this, cx| this.set_selected_icon(icon, cx));
                }),
            }
        });
        SelectionBar {
            count: self.selected.len(),
            favourites,
            icon_picker,
            on_open_in_tabs: Self::callback(cx, |this, _, cx| {
                cx.emit(LibraryScreenEvent::OpenInTabs(this.selected_pages(cx)));
            }),
            on_favourite: Self::callback(cx, |this, _, cx| this.favourite_selected(cx)),
            on_edit_icon: Self::callback(cx, |this, _, cx| {
                this.icon_picker = Some(PickerTab::default());
                cx.notify();
            }),
            on_close_icon_picker: Self::callback(cx, |this, _, cx| {
                this.icon_picker = None;
                cx.notify();
            }),
            on_trash: Self::callback(cx, |this, _, cx| this.trash_selected(cx)),
        }
    }
}
