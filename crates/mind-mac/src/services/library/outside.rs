//! What: This file is responsible for the changes that another program makes to the database, such as the
//! `mind` command of an assistant. It shows them in the open app.
//! Why: the user must see a change at once, and must not lose the text or the place of the caret. The
//! last change of an assistant must be one click away from Undo.
//! How: `watch` asks the database for its number of outside changes some times each second, which reads no
//! table. When it is new, `reload_all` loads the tree, the open notes, and the open databases again. An
//! open note merges the new text with the text of the user. The sync will call `reload_all` also. The
//! changes of the assistants then go to the Undo bar.

use std::time::Duration;

use gpui_kit::{Context, WeakEntity};
use mind_core::{AssistantChange, AssistantsService, ChangeId};

use super::{Library, LibraryEvent, undo::UndoStep};
use crate::{services::alert, theme::Theme};

/// The time between two questions to the database.
const LOOK_EACH: Duration = Duration::from_millis(250);

impl Library {
    /// The assistants service, for the settings.
    pub fn assistants_service(&self) -> &AssistantsService {
        &self.assistants_service
    }

    /// Looks for changes of other programs as long as the library lives.
    pub(super) fn watch(&self, cx: &mut Context<Self>) {
        let (db, assistants) = (self.db.clone(), self.assistants_service.clone());
        self.take_settings(cx);
        self.ask_user(cx);
        cx.observe_global::<Theme>(Self::share_settings).detach();
        // The database does its jobs in order, thus these two come before the load of the tree ends.
        let (first, last) = (db.outside_changes(), assistants.last_change());
        cx.spawn(async move |this, cx| {
            let (Ok(mut known), Ok(mut last)) = (first.await, last.await) else {
                // The load of the tree shows the alert for a database that does not answer.
                return;
            };
            loop {
                cx.background_executor().timer(LOOK_EACH).await;
                // It fails only when the library is gone.
                if this.upgrade().is_none() {
                    return;
                }
                let Ok(now) = db.outside_changes().await else {
                    continue;
                };
                if now == known {
                    continue;
                }
                known = now;
                let _ = this.update(cx, |library, cx| {
                    library.ask_user(cx);
                    library.take_settings(cx);
                    library.reload_all(cx);
                });
                match assistants.changes_after(last).await {
                    Ok(changes) => {
                        last = changes.last().map(|change| change.id).or(last);
                        let _ = this.update(cx, |library, cx| library.show_changes(changes, cx));
                    }
                    Err(error) => {
                        eprintln!("mind: the changes of assistants did not load: {error}")
                    }
                }
            }
        })
        .detach();
    }

    /// Loads the tree, the open notes, and the open databases again, after a change that did not go
    /// through the library.
    pub(super) fn reload_all(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
        for note in self.open_notes.values().filter_map(WeakEntity::upgrade) {
            let id = note.read(cx).id();
            let text = self.history_service.open(id, None);
            self.load_marks(id, cx);
            // A weak handle: a note that closes has nothing to show.
            let note = note.downgrade();
            cx.spawn(async move |this, cx| match text.await {
                Ok((_, text)) => {
                    let _ = note.update(cx, |note, cx| note.meet(text, cx));
                    // The links in the note can be new.
                    let _ = this.update(cx, |_, cx| cx.emit(LibraryEvent::NoteSaved));
                }
                // The page is deleted for ever, and its tab closes with the new tree.
                Err(error) => eprintln!("mind: the note did not load again: {error}"),
            })
            .detach();
        }
        for database in self.open_databases.values().filter_map(WeakEntity::upgrade) {
            database.update(cx, |database, cx| database.reload(cx));
        }
    }

    /// Shows the last of `changes` in the Undo bar, when the tree has it.
    fn show_changes(&mut self, changes: Vec<AssistantChange>, cx: &mut Context<Self>) {
        let Some(change) = changes.into_iter().next_back() else {
            return;
        };
        self.when_answered(cx, async move |this, cx| {
            let _ = this.update(cx, |library, cx| {
                library.last_step = Some(UndoStep::Assistant(change.id));
                cx.emit(LibraryEvent::AssistantChanged(change));
            });
        });
    }

    /// Takes the change `id` of an assistant back, and shows the pages without it.
    pub(super) fn undo_assistant(&mut self, id: ChangeId, cx: &mut Context<Self>) {
        // The text that waits must be in the database, thus Undo can keep it.
        for note in self.open_notes.values().filter_map(WeakEntity::upgrade) {
            note.update(cx, |note, cx| note.save_now(cx));
        }
        self.writes += 1;
        let undone = self.assistants_service.undo(id);
        self.when_answered(cx, async move |this, cx| {
            if let Err(error) = undone.await {
                cx.update(|cx| alert::show("Mind could not undo the change", &error, cx));
                return;
            }
            let _ = this.update(cx, |library, cx| {
                // The change can have a new title, and the links have the old one again.
                library.update_links(cx);
                library.take_settings(cx);
                library.reload_all(cx);
            });
        });
    }
}
