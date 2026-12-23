//! What: This file is responsible for the undo history of a database. It keeps the steps that take the
//! last changes back, and the steps that do them again.
//! Why: each change of a field, a row, or a view has Undo. One step can change values, titles, and
//! rows together, such as a paste, and one ⌘Z must take back all of it.
//! How: a `DatabaseStep` is what an app must do for one Undo. The app does it, and gives back the step
//! that takes it back again, which goes to the other list. The values are changes to the content. The
//! titles and the rows belong to the pages, thus the app does them with the pages service. The database
//! makes a new row a little later. `reserve` keeps the place of its step until `fill`, thus the steps
//! stay in the order of the work of the user. An Undo of that place needs no wait: `fill` then tells
//! the app to move the row to the Trash.

use std::collections::HashSet;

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

/// A new row that the database makes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NewRow(u64);

/// A step of the history.
#[derive(Debug)]
enum Entry {
    /// A step that the app can do now.
    Ready(DatabaseStep),
    /// The place of a new row that the database did not make yet.
    Waits(NewRow),
}

/// The undo history of a database.
#[derive(Debug, Default)]
pub struct DatabaseHistory {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    /// The number of new rows until now, for the next `NewRow`.
    new_rows: u64,
    /// The new rows that the user took back before the database made them.
    undone: HashSet<NewRow>,
}

impl DatabaseHistory {
    /// Keeps the step that takes a new change back. The undone steps go away, as in each app.
    pub fn push(&mut self, step: DatabaseStep) {
        self.redo.clear();
        self.push_back(false, step);
    }

    /// Keeps the place of the step of a new row, which the database makes now. Give the row to `fill`.
    pub fn reserve(&mut self) -> NewRow {
        let new = NewRow(self.new_rows);
        self.new_rows += 1;
        self.redo.clear();
        self.add(false, Entry::Waits(new));
        new
    }

    /// Puts the step of the row `row` in the place of `new`. `None` gives the place up, because the
    /// database made no row. Returns whether the user took the row back before. The app must then move
    /// it to the Trash.
    #[must_use]
    pub fn fill(&mut self, new: NewRow, row: Option<PageId>) -> bool {
        let undone = self.undone.remove(&new);
        for redo in [false, true] {
            let list = self.list(redo);
            let waits = |entry: &Entry| matches!(entry, Entry::Waits(place) if *place == new);
            let Some(place) = list.iter().position(waits) else {
                continue;
            };
            let Some(row) = row else {
                list.remove(place);
                continue;
            };
            let mut step = DatabaseStep::default();
            match redo {
                true => step.restore = vec![row],
                false => step.trash = vec![row],
            }
            list[place] = Entry::Ready(step);
        }
        undone && row.is_some()
    }

    /// Forgets the steps that restore one of `pages`, because these pages are not in the Trash now.
    pub fn forget_restore(&mut self, pages: &[PageId]) {
        let pages: HashSet<&PageId> = pages.iter().collect();
        let keeps = |entry: &Entry| match entry {
            Entry::Ready(step) => !step.restore.iter().any(|page| pages.contains(page)),
            Entry::Waits(_) => true,
        };
        self.undo.retain(keeps);
        self.redo.retain(keeps);
    }

    /// Forgets all the steps. A new row that the user took back still goes to the Trash.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Takes the step to do for Undo, or for Redo when `redo` is true. `None` when there is nothing to
    /// do now. Give the step that takes it back to `push_back` with the opposite `redo`.
    pub fn take(&mut self, redo: bool) -> Option<DatabaseStep> {
        match self.list(redo).pop()? {
            Entry::Ready(step) => Some(step),
            Entry::Waits(new) => {
                match redo {
                    true => self.undone.remove(&new),
                    false => self.undone.insert(new),
                };
                self.add(!redo, Entry::Waits(new));
                None
            }
        }
    }

    /// Puts `step` at the end of the steps of Undo, or of Redo when `redo` is true. A step that does
    /// nothing does not go in, such as the title of a row that is in the Trash now.
    pub fn push_back(&mut self, redo: bool, step: DatabaseStep) {
        if !step.is_empty() {
            self.add(redo, Entry::Ready(step));
        }
    }

    fn add(&mut self, redo: bool, entry: Entry) {
        let list = self.list(redo);
        if list.len() == LIMIT {
            list.remove(0);
        }
        list.push(entry);
    }

    fn list(&mut self, redo: bool) -> &mut Vec<Entry> {
        match redo {
            true => &mut self.redo,
            false => &mut self.undo,
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::databases::fixtures::Sample;

    /// What the user did: a new title of the page, or new row number `usize`.
    #[derive(Debug, Clone, PartialEq)]
    enum Act {
        Title(String),
        Row(usize),
    }

    /// The part of an app that the steps change: the title of one page, and the rows on the screen.
    struct App {
        page: PageId,
        title: String,
        rows: HashSet<PageId>,
        history: DatabaseHistory,
    }

    impl App {
        fn undo(&mut self, redo: bool) {
            let Some(step) = self.history.take(redo) else {
                return;
            };
            let mut back = DatabaseStep::default();
            for (page, title) in step.titles {
                back.titles
                    .push((page, std::mem::replace(&mut self.title, title)));
            }
            for row in step.trash {
                assert!(self.rows.remove(&row));
                back.restore.push(row);
            }
            for row in step.restore {
                assert!(self.rows.insert(row));
                back.trash.push(row);
            }
            self.history.push_back(!redo, back);
        }
    }

    /// 300 users change a title, add rows, and press Undo and Redo, in a random order. The database
    /// makes each row, or fails, at a random later time. The screen always shows what the user did and
    /// did not take back.
    #[test]
    fn undo_and_redo_follow_the_user_while_new_rows_are_on_their_way() {
        for seed in 0..300 {
            let mut random = Sample::new(0, seed);
            let mut app = App {
                page: PageId(Uuid::now_v7()),
                title: String::new(),
                rows: HashSet::new(),
                history: DatabaseHistory::default(),
            };
            let (mut done, mut undone): (Vec<Act>, Vec<Act>) = (Vec::new(), Vec::new());
            // The row of each `Act::Row`, after its answer. `waiting` has the rows with no answer.
            let mut made: Vec<Option<PageId>> = Vec::new();
            let mut waiting: Vec<(usize, NewRow)> = Vec::new();
            for act in 0..120 {
                match random.below(7) {
                    0 | 1 => {
                        let title = act.to_string();
                        let old = std::mem::replace(&mut app.title, title.clone());
                        app.history.push(DatabaseStep {
                            titles: vec![(app.page, old)],
                            ..DatabaseStep::default()
                        });
                        done.push(Act::Title(title));
                        undone.clear();
                    }
                    2 => {
                        waiting.push((made.len(), app.history.reserve()));
                        done.push(Act::Row(made.len()));
                        made.push(None);
                        undone.clear();
                    }
                    3 if !waiting.is_empty() => {
                        let (index, new) = waiting.remove(random.below(waiting.len()));
                        if random.below(4) == 0 {
                            assert!(!app.history.fill(new, None));
                            done.retain(|act| *act != Act::Row(index));
                            undone.retain(|act| *act != Act::Row(index));
                        } else {
                            let row = PageId(Uuid::now_v7());
                            made[index] = Some(row);
                            if !app.history.fill(new, Some(row)) {
                                app.rows.insert(row);
                            }
                        }
                    }
                    3..=5 => {
                        app.undo(false);
                        undone.extend(done.pop());
                    }
                    _ => {
                        app.undo(true);
                        done.extend(undone.pop());
                    }
                }
                let title = done.iter().rev().find_map(|act| match act {
                    Act::Title(title) => Some(title.clone()),
                    Act::Row(_) => None,
                });
                let rows = done.iter().filter_map(|act| match act {
                    Act::Title(_) => None,
                    Act::Row(index) => made[*index],
                });
                assert_eq!(app.title, title.unwrap_or_default(), "seed {seed}: {act}");
                assert_eq!(app.rows, rows.collect(), "seed {seed}: {act}");
            }
        }
    }

    #[test]
    fn a_step_that_does_nothing_and_a_clear_leave_no_step() {
        let mut history = DatabaseHistory::default();
        history.push_back(true, DatabaseStep::default());
        assert_eq!(history.take(true), None);

        // The user took the row back, and then a failed save cleared the steps.
        let (row, new) = (PageId(Uuid::now_v7()), history.reserve());
        assert_eq!(history.take(false), None);
        history.clear();
        assert!(history.fill(new, Some(row)));
        assert_eq!(history.take(true), None);
    }
}
