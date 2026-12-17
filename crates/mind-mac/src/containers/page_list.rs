//! What: This file is responsible for the rows of a list of notes that loads in batches. It keeps
//! the rows that came, the cursor of the next batch, and the batch that the database is doing.
//! Why: the search window and the Library screen load their rows in the same way. One copy
//! keeps the rules the same: a new query drops the answer of the old one, a next batch skips
//! the rows that the list already shows, and a failed batch lets the next scroll ask again.
//! How: the view keeps a `PageList` and gives it each batch future. When the batch comes, the
//! list takes the rows and calls the view back, such as to draw again. When a batch fails, an
//! alert tells the user, and the list says so in place of "No results".

/// The text of a list whose rows did not load.
pub const LOAD_FAILED: &str = "Your notes did not load.";

use gpui_kit::{Context, Task};
use mind_core::{PageBatch, PageCursor, PageRow};

use crate::services::alert;

/// The function that finds the list in its view.
pub type ListOf<V> = fn(&mut V) -> &mut PageList;

/// The rows of a list that loads in batches.
#[derive(Default)]
pub struct PageList {
    /// The rows that the database returned, in the order of the query.
    pub rows: Vec<PageRow>,
    /// The cursor of the next batch, while more rows match.
    next: Option<PageCursor>,
    /// The batch that the database is doing. To drop it cancels it, thus an answer for an old
    /// query never shows.
    loading: Option<Task<()>>,
    /// Whether the last batch failed.
    failed: bool,
}

impl PageList {
    /// Whether a batch is on the way.
    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Whether the last batch failed. The view shows `LOAD_FAILED` when it has no rows.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// The cursor of the next batch, when more rows match and no batch is on the way.
    pub fn next(&self) -> Option<PageCursor> {
        self.next.filter(|_| self.loading.is_none())
    }

    /// Waits for `batch` and puts its rows in the list: in place of the old rows for a first
    /// batch, or after them for a next batch. Then it calls `done` on the view. The old rows
    /// stay until the new rows come, thus the list does not flash while the user types.
    pub fn load<V: 'static>(
        &mut self,
        batch: impl Future<Output = mind_core::Result<PageBatch>> + 'static,
        first: bool,
        list: ListOf<V>,
        done: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) {
        self.loading = Some(cx.spawn(async move |view, cx| {
            let batch = batch.await;
            let _ = view.update(cx, |view, cx| {
                let this = list(view);
                this.loading = None;
                this.failed = batch.is_err();
                match batch {
                    Ok(batch) => {
                        this.next = batch.next;
                        if first {
                            this.rows = batch.rows;
                        } else {
                            batch.append_to(&mut this.rows);
                        }
                        done(view, cx);
                    }
                    // The next scroll or change of the query asks again.
                    Err(error) => {
                        alert::show("Mind could not load your notes", &error, cx);
                        cx.notify();
                    }
                }
            });
        }));
    }
}
