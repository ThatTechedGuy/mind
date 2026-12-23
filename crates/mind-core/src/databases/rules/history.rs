//! What: This file is responsible for the undo history of a database. It keeps the steps that take the
//! last changes back, and the steps that do them again.
//! Why: each change of a field, a row, or a view has Undo. One step can change values, titles, and
//! rows together, such as a paste, and one ⌘Z must take back all of it.
//! How: a `DatabaseStep` is what an app must do for one Undo. The app does it, and gives back the step
//! that takes it back again, which goes to the other list. The values are changes to the content. The
//! titles and the rows belong to the pages, thus the app does them with the pages service.

use crate::{PageId, databases::Change};

/// The most steps that the history keeps.
const LIMIT: usize = 200;

/// What one Undo or Redo does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DatabaseStep {
    /// The changes to the content, in their order.
    pub changes: Vec<Change>,
    /// The titles to give to rows.
    pub titles: Vec<(PageId, String)>,
    /// The rows to move to the Trash: the new rows of the step.
    pub trash: Vec<PageId>,
    /// The pages to take out of the Trash.
    pub restore: Vec<PageId>,
}

impl DatabaseStep {
    /// Whether the step does nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The undo history of a database.
#[derive(Debug, Default)]
pub struct DatabaseHistory {
    undo: Vec<DatabaseStep>,
    redo: Vec<DatabaseStep>,
}

impl DatabaseHistory {
    /// Keeps the step that takes a new change back. The undone steps go away, as in each app.
    pub fn push(&mut self, step: DatabaseStep) {
        self.redo.clear();
        self.push_back(false, step);
    }

    /// Takes the step to do for Undo, or for Redo when `redo` is true. `None` when there is none. Give
    /// the step that takes it back to `push_back` with the opposite `redo`.
    pub fn take(&mut self, redo: bool) -> Option<DatabaseStep> {
        self.list(redo).pop()
    }

    /// Puts `step` at the end of the steps of Undo, or of Redo when `redo` is true.
    pub fn push_back(&mut self, redo: bool, step: DatabaseStep) {
        let list = self.list(redo);
        if list.len() == LIMIT {
            list.remove(0);
        }
        list.push(step);
    }

    fn list(&mut self, redo: bool) -> &mut Vec<DatabaseStep> {
        match redo {
            true => &mut self.redo,
            false => &mut self.undo,
        }
    }
}
