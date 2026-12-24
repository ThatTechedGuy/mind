//! What: This file is responsible for the undo history of a database. It keeps the steps that take the
//! last changes back, and the steps that do them again.
//! Why: each change of a field, a row, or a view has Undo. One step can change values, titles, and
//! rows together, such as a paste, and one ⌘Z must take back all of it.
//! How: a `DatabaseStep` is what an app must do for one Undo. The app does it, and gives back the step
//! that takes it back again, which goes to the other list. The values are changes to the content. The
//! titles and the rows belong to the pages, thus the app does them with the pages service. A new row has
//! its id before the database makes it. Thus its step goes in at once, and an early Undo needs no wait:
//! the database does its jobs in order.

use std::{collections::HashSet, mem};

use crate::{DatabaseContent, FieldId, PageId, databases::Change};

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

    /// Forgets the steps that restore one of `pages`, because these pages are not in the Trash now.
    /// Returns whether the last one was a step of Redo, or `None` when there was none.
    pub fn forget_restore(&mut self, pages: &[PageId]) -> Option<bool> {
        let pages: HashSet<&PageId> = pages.iter().collect();
        let keeps = |step: &DatabaseStep| !step.restore.iter().any(|page| pages.contains(page));
        let redo = [false, true]
            .into_iter()
            .rfind(|&redo| !self.list(redo).iter().all(keeps));
        self.undo.retain(keeps);
        self.redo.retain(keeps);
        redo
    }

    /// Keeps the restore of `pages`, which are still in the Trash because of an error. The next key then
    /// tries it again, and the steps under it, such as the title of one of these rows, stay. `redo` is
    /// true when the restore was a step of Redo.
    pub fn keep_restore(&mut self, redo: bool, pages: Vec<PageId>) {
        // The step that takes the restore back is in the other list, and has nothing to take back now.
        let other = self.list(!redo);
        if let Some(index) = other.iter().rposition(|step| step.trash == pages) {
            other.remove(index);
        }
        self.push_back(
            redo,
            DatabaseStep {
                restore: pages,
                ..DatabaseStep::default()
            },
        );
    }

    /// Forgets the steps of the new row `row`, which the database did not make.
    pub fn forget_row(&mut self, row: PageId) {
        self.undo.retain(|step| step.trash != [row]);
        self.redo.retain(|step| step.restore != [row]);
    }

    /// Forgets the steps that write to a field that another program removed: `old` has it, and `new` does
    /// not. When the user removed a field, the step that makes it again lets the steps before it work.
    pub fn forget_gone(&mut self, old: &DatabaseContent, new: &DatabaseContent) {
        let ids = |content: &DatabaseContent| -> HashSet<FieldId> {
            content.fields().iter().map(|field| field.id).collect()
        };
        let gone = &ids(old) - &ids(new);
        for list in [&mut self.undo, &mut self.redo] {
            let mut fields = ids(new);
            let mut keeps = |step: &DatabaseStep| {
                let mut after = fields.clone();
                let works = step.changes.iter().all(|change| match change {
                    Change::Field(id, Some(_)) => {
                        !gone.contains(id) && {
                            after.insert(*id);
                            true
                        }
                    }
                    Change::Field(id, None) => {
                        after.remove(id);
                        true
                    }
                    Change::Choice(_, Some(choice)) => after.contains(&choice.field),
                    Change::Value(_, field, Some(_)) => after.contains(field),
                    Change::Choice(_, None) | Change::Value(_, _, None) | Change::View(..) => true,
                });
                if works {
                    fields = after;
                }
                works
            };
            // The last step is the first one that Undo does.
            let mut kept: Vec<DatabaseStep> = mem::take(list)
                .into_iter()
                .rev()
                .filter(|step| keeps(step))
                .collect();
            kept.reverse();
            *list = kept;
        }
    }

    /// Whether an Undo can still move the new row `row` to the Trash.
    pub fn has_row(&self, row: PageId) -> bool {
        self.undo.iter().any(|step| step.trash == [row])
    }

    /// Takes the step to do for Undo, or for Redo when `redo` is true. `None` when there is none. Give
    /// the step that takes it back to `push_back` with the opposite `redo`.
    pub fn take(&mut self, redo: bool) -> Option<DatabaseStep> {
        self.list(redo).pop()
    }

    /// Puts `step` at the end of the steps of Undo, or of Redo when `redo` is true. A step that does
    /// nothing does not go in, such as the title of a row that is in the Trash now.
    pub fn push_back(&mut self, redo: bool, step: DatabaseStep) {
        if step.is_empty() {
            return;
        }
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

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::databases::{FieldKind, Value, fixtures::Sample};

    /// What the user did: a new title of the page, a new row, or a move of a row to the Trash.
    #[derive(Debug, Clone, PartialEq)]
    enum Act {
        Title(String),
        Row(PageId),
        Trash(PageId),
    }

    /// The part of an app that the steps change: the title of one page, and the rows on the screen.
    struct App {
        page: PageId,
        title: String,
        rows: HashSet<PageId>,
        history: DatabaseHistory,
    }

    impl App {
        /// Does one step of Undo or Redo. With `fails`, no row comes back from the Trash. Returns
        /// whether the step is done.
        fn undo(&mut self, redo: bool, fails: bool) -> bool {
            let Some(step) = self.history.take(redo) else {
                return true;
            };
            if fails && !step.restore.is_empty() {
                let back = DatabaseStep {
                    trash: step.restore.clone(),
                    ..DatabaseStep::default()
                };
                self.history.push_back(!redo, back);
                self.history.keep_restore(redo, step.restore);
                return false;
            }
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
            true
        }
    }

    /// 300 users change a title, add rows, move rows to the Trash, and press Undo and Redo, in a random
    /// order. The database can fail to bring a row back, or to make a row at a random later time. The screen
    /// always shows what the user did and did not take back.
    #[test]
    fn undo_and_redo_follow_the_user_also_when_a_row_fails() {
        for seed in 0..300 {
            let mut random = Sample::new(0, seed);
            let mut app = App {
                page: PageId(Uuid::now_v7()),
                title: String::new(),
                rows: HashSet::new(),
                history: DatabaseHistory::default(),
            };
            let (mut done, mut undone): (Vec<Act>, Vec<Act>) = (Vec::new(), Vec::new());
            // The rows that can still fail.
            let mut new: Vec<PageId> = Vec::new();
            for act in 0..120 {
                match random.below(8) {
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
                        let row = PageId(Uuid::now_v7());
                        app.history.push(DatabaseStep {
                            trash: vec![row],
                            ..DatabaseStep::default()
                        });
                        app.rows.insert(row);
                        new.push(row);
                        done.push(Act::Row(row));
                        undone.clear();
                    }
                    3 if !new.is_empty() => {
                        let row = new.remove(random.below(new.len()));
                        if random.below(2) == 0 {
                            app.history.forget_row(row);
                            app.rows.remove(&row);
                            done.retain(|act| *act != Act::Row(row));
                            undone.retain(|act| *act != Act::Row(row));
                        }
                    }
                    3..=5 => {
                        if app.undo(false, random.below(3) == 0) {
                            undone.extend(done.pop());
                        }
                    }
                    6 => {
                        if app.undo(true, random.below(3) == 0) {
                            done.extend(undone.pop());
                        }
                    }
                    _ => {
                        // The user sees a row only after the database made it.
                        let made = |row: &&PageId| !new.contains(row);
                        if let Some(row) = app.rows.iter().filter(made).min().copied() {
                            app.rows.remove(&row);
                            app.history.push(DatabaseStep {
                                restore: vec![row],
                                ..DatabaseStep::default()
                            });
                            done.push(Act::Trash(row));
                            undone.clear();
                        }
                    }
                }
                let title = done.iter().rev().find_map(|act| match act {
                    Act::Title(title) => Some(title.clone()),
                    Act::Row(_) | Act::Trash(_) => None,
                });
                let mut rows = HashSet::new();
                for act in &done {
                    match act {
                        Act::Title(_) => {}
                        Act::Row(row) => assert!(rows.insert(*row)),
                        Act::Trash(row) => assert!(rows.remove(row)),
                    }
                }
                assert_eq!(app.title, title.unwrap_or_default(), "seed {seed}: {act}");
                assert_eq!(app.rows, rows, "seed {seed}: {act}");
            }
        }
    }

    /// An assistant removes a field. The steps for its values go, because the file refuses them, and the step
    /// for its name, which would make the field again with no values. The other steps stay. The user can still take the removal of a field back, and then its values.
    #[test]
    fn a_step_for_a_field_that_is_gone_goes() {
        let mut sample = Sample::new(2, 3);
        sample.fill();
        let content = &mut sample.content;
        let row = PageId(Uuid::now_v7());
        let mut history = DatabaseHistory::default();
        let mut steps = Vec::new();
        for (name, removed) in [("theirs", false), ("mine", true), ("stays", false)] {
            let (field, changes) = content.add_field(FieldKind::Text);
            content.apply(changes);
            let value = |text: &str| Some(Value::Text(text.into()));
            content.apply(vec![Change::Value(row, field, value(name))]);
            let undo = content.apply(vec![Change::Value(row, field, value("new"))]);
            steps.push((field, undo));
            steps.push((field, content.apply(content.rename_field(field, name))));
            if removed {
                steps.push((field, content.apply(content.remove_field(field))));
            }
        }
        for (_, changes) in &steps {
            history.push(DatabaseStep {
                changes: changes.clone(),
                ..DatabaseStep::default()
            });
        }
        let old = content.clone();
        content.apply(content.remove_field(steps[0].0));
        history.forget_gone(&old, content);
        for (_, changes) in steps[2..].iter().rev() {
            assert_eq!(&history.take(false).unwrap().changes, changes);
        }
        assert_eq!(history.take(false), None);
    }

    #[test]
    fn a_step_that_does_nothing_is_not_a_step() {
        let mut history = DatabaseHistory::default();
        history.push_back(true, DatabaseStep::default());
        assert_eq!(history.take(true), None);
    }
}
