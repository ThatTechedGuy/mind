//! What: an open note: its text, and the save of the changes to it.
//! Why: a tab, the side peek, and a second window can show the same note. They must edit one
//! text, or the last save would remove the changes of the other views. Mind must also save each
//! change within 1 s, and must not write to the disk at each key.
//! How: one GPUI entity for each open note, which the library shares with all the views of the
//! note. A view gives it an `Op`, and it tells all the views which block changed. The first
//! change after a save starts a timer of 300 ms. Then one transaction saves all the blocks that
//! changed in that time. When the last view closes, or the app quits, the changes that wait
//! go to the database at once.

use std::{collections::HashSet, time::Duration};

use gpui_kit::{Context, EventEmitter, Task};
use mind_core::{PageId, PagesService};
use mind_editor::{BlockId, Document, Op};

use crate::services::alert;

/// The time from the first change to its save. Changes in this time go in the same save.
const SAVE_DELAY: Duration = Duration::from_millis(300);

/// The event of a change of the text: the index of the block that changed.
#[derive(Debug, Clone, Copy)]
pub struct BlockChanged(pub usize);

/// An open note.
pub struct Note {
    /// The note.
    id: PageId,
    /// The text of the note.
    document: Document,
    /// The blocks that changed since the last save.
    unsaved: HashSet<BlockId>,
    /// The timer of the next save, while changes wait.
    save_timer: Option<Task<()>>,
    /// The pages service that saves the text.
    pages_service: PagesService,
}

impl Note {
    /// Makes the open note `id` with its text from the database.
    pub fn new(
        id: PageId,
        document: Document,
        pages_service: PagesService,
        cx: &mut Context<Self>,
    ) -> Self {
        // When the last view closes, the timer stops with the note. Thus the changes go now.
        cx.on_release(|note, cx| {
            if let Some(saved) = note.save() {
                Self::alert_on_error(saved, cx);
            }
        })
        .detach();
        Self {
            id,
            document,
            unsaved: HashSet::new(),
            save_timer: None,
            pages_service,
        }
    }

    /// The text of the note.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Does `op`, tells the views, and saves the block within 300 ms.
    pub fn edit(&mut self, op: Op, cx: &mut Context<Self>) {
        let index = self.document.apply(&op);
        self.unsaved.insert(op.block());
        cx.emit(BlockChanged(index));
        if self.save_timer.is_none() {
            self.save_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = this.update(cx, |note, cx| {
                    note.save_timer = None;
                    if let Some(saved) = note.save() {
                        Self::alert_on_error(saved, cx);
                    }
                });
            }));
        }
    }

    /// Sends the blocks that changed to the database thread, and returns the result of the
    /// save. The database has the job when this returns, thus the save does not need the
    /// future. `None` when no change waits.
    pub fn save(&mut self) -> Option<impl Future<Output = mind_core::Result<()>> + use<>> {
        if self.unsaved.is_empty() {
            return None;
        }
        self.save_timer = None;
        let blocks = self
            .unsaved
            .drain()
            .filter_map(|id| {
                let index = self.document.index_of(id)?;
                Some((id, self.document.blocks()[index].text().to_owned()))
            })
            .collect();
        Some(self.pages_service.save_text(self.id, blocks))
    }

    /// Shows an alert when `saved` fails. The text stays on the screen, thus the user can copy
    /// it.
    fn alert_on_error(
        saved: impl Future<Output = mind_core::Result<()>> + 'static,
        cx: &mut gpui_kit::App,
    ) {
        cx.spawn(async move |cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| alert::show("Mind could not save the note", &error, cx));
            }
        })
        .detach();
    }
}

// Lets the views listen for `BlockChanged`.
impl EventEmitter<BlockChanged> for Note {}
