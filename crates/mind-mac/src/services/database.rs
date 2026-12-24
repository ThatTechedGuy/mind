//! What: This file is responsible for an open database. It keeps the fields, the choices, the views,
//! and the values of the database, and saves the changes to them.
//! Why: a tab, the side peek, a second window, and the page of a row can show the same database. They
//! must show one content, and ⌘Z in any of them must take back the last change.
//! How: one GPUI entity for each open database, which the library shares with all its views. A view
//! gives it `Change`s from the rules of `mind-core`. It does them in the memory, saves the same changes
//! in one transaction, and keeps the step that takes them back. The views observe it. The titles and
//! the order of the rows are in the tree of the library, because a row is a page. When a save fails, an
//! alert tells the user, and the content and the tree load again, thus the screen shows what is saved.

use gpui_kit::{App, Context, Entity};
use mind_core::{
    Change, DatabaseContent, DatabaseHistory, DatabaseStep, DatabasesService, FieldId, PageId,
    Value,
};

use crate::services::{alert, library::Library};

/// An open database.
pub struct OpenDatabase {
    /// The fields, the choices, the views, and the values.
    content: DatabaseContent,
    /// The undo history. All the views of the database share it.
    history: DatabaseHistory,
    /// The number of steps of the user until now, without Undo and Redo: see `undo`.
    steps: u64,
    /// The number of writes until now. An answer of the database that is older than a write does not
    /// have it: see `reload`.
    writes: u64,
    /// The pages of the app, with the titles of the rows.
    library: Entity<Library>,
    /// The databases service that saves the changes.
    service: DatabasesService,
}

impl OpenDatabase {
    /// Makes the open database with its content from the database file.
    pub fn new(
        content: DatabaseContent,
        library: Entity<Library>,
        service: DatabasesService,
    ) -> Self {
        Self {
            content,
            history: DatabaseHistory::default(),
            steps: 0,
            writes: 0,
            library,
            service,
        }
    }

    /// The fields, the choices, the views, and the values.
    pub fn content(&self) -> &DatabaseContent {
        &self.content
    }

    /// Does `changes`, gives the rows of `titles` their new titles, and saves all of it, in one step
    /// that Undo takes back.
    pub fn change(
        &mut self,
        changes: Vec<Change>,
        titles: Vec<(PageId, String)>,
        cx: &mut Context<Self>,
    ) {
        let step = self.write(changes, titles, cx);
        if !step.is_empty() {
            self.push(step);
        }
    }

    /// Keeps the step that takes a new change of the user back.
    fn push(&mut self, step: DatabaseStep) {
        self.steps += 1;
        self.history.push(step);
    }

    /// Checks the checkbox `field` of the row `row`, or unchecks it. An empty checkbox is not checked.
    pub fn toggle_checkbox(&mut self, row: PageId, field: FieldId, cx: &mut Context<Self>) {
        let checked = self.content.value(row, field).is_some();
        let value = (!checked).then_some(Value::Checked);
        self.change(vec![Change::Value(row, field, value)], Vec::new(), cx);
    }

    /// Adds a row with the title `title` and the values `values` at the end, in one step that Undo
    /// takes back. `then` gets the row when the views can show it. When the user takes the row back
    /// before that, it goes to the Trash, and `then` does not run.
    pub fn add_row(
        &mut self,
        title: &str,
        values: Vec<(FieldId, Value)>,
        cx: &mut Context<Self>,
        then: impl FnOnce(PageId, &mut App) + 'static,
    ) {
        self.writes += 1;
        let (row, added) = self
            .service
            .add_row(self.content.id(), title, values.clone());
        self.push(DatabaseStep {
            trash: vec![row],
            ..DatabaseStep::default()
        });
        // A strong handle: the last view can close before the answer.
        let database = cx.entity();
        self.library.update(cx, |library, cx| {
            library.add_row(added, cx, move |made, cx| {
                let shows = database.update(cx, |database, cx| {
                    if !made {
                        database.history.forget_row(row);
                        return false;
                    }
                    let changes = values
                        .into_iter()
                        .map(|(field, value)| Change::Value(row, field, Some(value)));
                    database.show_saved(changes.collect(), cx);
                    database.history.has_row(row)
                });
                if shows {
                    then(row, cx);
                }
            });
        });
    }

    /// Shows `changes` that are in the file already, such as the values of a copy of a row.
    pub fn show_saved(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) {
        self.content.apply(changes);
        cx.notify();
    }

    /// Forgets the steps that restore one of `pages`, because these pages are not in the Trash now.
    /// Returns whether the last one was a step of Redo, or `None` when there was none.
    pub fn forget_restore(&mut self, pages: &[PageId]) -> Option<bool> {
        self.history.forget_restore(pages)
    }

    /// Keeps the restore of `pages` for the next Undo, or for the next Redo with `redo`, because it failed.
    pub fn keep_restore(&mut self, redo: bool, pages: Vec<PageId>) {
        self.history.keep_restore(redo, pages);
    }

    /// Moves `rows` to the Trash, in one step that Undo takes back.
    pub fn trash_rows(&mut self, rows: Vec<PageId>, cx: &mut Context<Self>) {
        if rows.is_empty() {
            return;
        }
        let restore = self.trash(rows, cx);
        self.push(DatabaseStep {
            restore,
            ..DatabaseStep::default()
        });
    }

    /// Takes the last step back, or with `redo`, does the last undone step again. While a page is on its
    /// way out of the Trash, this waits for it, because the page comes with the title of the file.
    pub fn undo(&mut self, redo: bool, cx: &mut Context<Self>) {
        if self.library.read(cx).restores > 0 {
            let (database, steps) = (cx.entity(), self.steps);
            return self.library.update(cx, |library, cx| {
                library.when_answered(cx, async move |_, cx| {
                    database.update(cx, |database, cx| {
                        // The key came before a newer step, thus it must not take that step back.
                        if database.steps == steps {
                            database.undo(redo, cx);
                        }
                    });
                });
            });
        }
        let Some(step) = self.history.take(redo) else {
            return;
        };
        let mut back = self.write(step.changes, step.titles, cx);
        if !step.trash.is_empty() {
            back.restore = self.trash(step.trash, cx);
        }
        if !step.restore.is_empty() {
            back.trash = step.restore.clone();
            let database = cx.entity();
            self.library.update(cx, |library, cx| {
                library.restore(step.restore, cx, move |restored, pages, cx| {
                    if !restored {
                        database.update(cx, |database, _| database.keep_restore(redo, pages));
                    }
                });
            });
        }
        self.history.push_back(!redo, back);
    }

    /// Moves `rows` to the Trash. Returns them with the pages inside them, which go also, thus a
    /// restore of these pages is exact.
    fn trash(&self, rows: Vec<PageId>, cx: &mut Context<Self>) -> Vec<PageId> {
        self.library.update(cx, |library, cx| {
            let gone = library.tree().with_pages_inside(&rows);
            library.trash(rows, cx);
            gone
        })
    }

    /// Does and saves `changes` and `titles`. Returns the step that takes them back.
    fn write(
        &mut self,
        changes: Vec<Change>,
        mut titles: Vec<(PageId, String)>,
        cx: &mut Context<Self>,
    ) -> DatabaseStep {
        // A row in the Trash keeps its title. Else it changes where the user does not see it, and with no
        // step to take it back.
        let library = self.library.read(cx);
        titles.retain(|(row, _)| library.page(*row).is_some());
        if changes.is_empty() && titles.is_empty() {
            return DatabaseStep::default();
        }
        self.writes += 1;
        // The library tells the views about new titles. A view sorts its rows for each of the two.
        if !changes.is_empty() {
            cx.notify();
        }
        let back = self.content.apply(changes.clone());
        let saved =
            self.service
                .save_applied(self.content.id(), changes, back.clone(), titles.clone());
        let back = DatabaseStep {
            changes: back,
            titles: self
                .library
                .update(cx, |library, cx| library.set_titles(titles, cx)),
            ..DatabaseStep::default()
        };
        // A strong handle: the last view can close before the answer.
        let database = cx.entity();
        cx.spawn(async move |_, cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| alert::show("Mind could not save the database", &error, cx));
                database.update(cx, |database, cx| {
                    database
                        .library
                        .update(cx, |library, cx| library.reload(cx));
                    // The steps of Undo start from changes that the file does not have.
                    database.history = DatabaseHistory::default();
                    database.reload(cx);
                });
            }
        })
        .detach();
        back
    }

    /// Loads the content from the database file and shows it in place of the content now, such as after a
    /// change of another program. A step of Undo sets a whole field, choice, or view. When another program
    /// changed one of them, a step would take that back, or give a field a value that its new type does not
    /// show. Then the user can undo only the later changes.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (content, writes) = (self.service.load(self.content.id()), self.writes);
        let database = cx.entity();
        cx.spawn(async move |_, cx| match content.await {
            Ok(content) => database.update(cx, |database, cx| {
                // This content does not have the writes after its read.
                if database.writes != writes {
                    return database.reload(cx);
                }
                if !database.content.has_same_parts(&content) {
                    database.history = DatabaseHistory::default();
                }
                database.content = content;
                cx.notify();
            }),
            Err(error) => cx.update(|cx| {
                alert::show("Mind could not load the database", &error, cx);
            }),
        })
        .detach();
    }
}
