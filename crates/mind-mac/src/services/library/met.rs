//! What: This file is responsible for the list of the changes that met in a merge of sync, in the app. It loads
//! the list, keeps the marks of the lines that have both versions of the same words, and removes items.
//! Why: the sync icon, the Sync tab, and each open page show the same list. A mark must go when the user
//! changes the words of its line, or restores the version of the other device, because the user then chose
//! the words. The list item goes with it.
//! How: the core keeps the list and gives its words. The library loads it at the start and after each change
//! from outside, which is also how the changes of sync come in. A removal shows at once, and an alert tells
//! when the database refuses it. The list loads again after each removal, and a load that started before a
//! removal does not show.

use std::{collections::HashSet, rc::Rc};

use gpui_kit::Context;
use mind_core::{Conflict, Met, SyncService};
use mind_editor::BlockId;
use uuid::Uuid;

use super::Library;
use crate::services::alert;

/// The changes that met, and the lines with a mark.
pub(super) struct ChangesMet {
    /// The newest first. The views share it, thus a frame costs no copy.
    list: Rc<[Conflict]>,
    /// The lines that have both versions of the same words.
    marks: HashSet<BlockId>,
    /// The number of removals until now. A load that started before a removal has the old list.
    removals: u64,
}

impl Default for ChangesMet {
    fn default() -> Self {
        Self::new(Vec::new(), 0)
    }
}

impl ChangesMet {
    fn new(list: Vec<Conflict>, removals: u64) -> Self {
        let marks = list.iter().filter_map(mark).collect();
        Self {
            list: list.into(),
            marks,
            removals,
        }
    }
}

/// The line of `conflict` that gets a mark, if any.
fn mark(conflict: &Conflict) -> Option<BlockId> {
    conflict.block.filter(|_| conflict.met == Met::Merged)
}

impl Library {
    /// The changes that met in a merge of sync, the newest first.
    pub fn changes_met(&self) -> &Rc<[Conflict]> {
        &self.met.list
    }

    /// Whether the line `block` has both versions of the same words, and the user did not change it since.
    pub fn is_met(&self, block: BlockId) -> bool {
        self.met.marks.contains(&block)
    }

    /// Whether a line has a mark.
    pub(super) fn has_met_marks(&self) -> bool {
        !self.met.marks.is_empty()
    }

    /// Loads the list again. A list that the database read before a removal does not show: the removal loads
    /// it again after its write.
    pub(super) fn load_met(&mut self, cx: &mut Context<Self>) {
        let (list, removals) = (SyncService::new(&self.db).conflicts(), self.met.removals);
        self.when_answered(cx, async move |this, cx| match list.await {
            Ok(list) => {
                let _ = this.update(cx, |library, cx| {
                    if library.met.removals == removals && *library.met.list != *list {
                        library.met = ChangesMet::new(list, removals);
                        cx.notify();
                    }
                });
            }
            // The notes are correct without the list, and the next change from outside loads it again. The
            // alert tells the user that an empty list is not "nothing met".
            Err(error) => {
                cx.update(|cx| alert::show("Mind could not load the changes that met", &error, cx));
            }
        });
    }

    /// Removes the items `ids` from the list.
    pub fn forget_met(&mut self, ids: Vec<Uuid>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        let gone: HashSet<Uuid> = ids.iter().copied().collect();
        let list = self.met.list.iter().filter(|item| !gone.contains(&item.id));
        self.met = ChangesMet::new(list.cloned().collect(), self.met.removals + 1);
        cx.notify();
        let forgot = SyncService::new(&self.db).forget_conflicts(ids);
        self.when_answered(cx, async move |this, cx| {
            if let Err(error) = forgot.await {
                cx.update(|cx| alert::show("Mind could not remove the item", &error, cx));
            }
            // The loads that started before the removal did not show.
            let _ = this.update(cx, |library, cx| library.load_met(cx));
        });
    }

    /// Removes the items of the marked lines among `blocks`, because the user changed them.
    pub(super) fn changed_met(&mut self, blocks: &HashSet<BlockId>, cx: &mut Context<Self>) {
        let ids = self
            .met
            .list
            .iter()
            .filter(|item| mark(item).is_some_and(|block| blocks.contains(&block)));
        let ids = ids.map(|item| item.id).collect();
        self.forget_met(ids, cx);
    }
}
