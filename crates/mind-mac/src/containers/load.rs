//! What: This file is responsible for one load from the database in a view. It tells the view whether
//! the load goes on for long or failed.
//! Why: an answer comes in a few milliseconds, thus a "Loading…" from the start would only flash. But
//! when another program keeps the file busy, or the read fails, the user must see it.
//! How: the view keeps a `Load` and gives it the future of the answer. After `SLOW`, the load says
//! `Loading`. When the answer comes, the view gets it in `done`. An error shows an alert, and the load
//! says `Failed`. A new load drops the old one, thus an old answer never shows.

use std::time::Duration;

use gpui_kit::{Context, Task, Window};

use crate::services::alert;

/// The time before a view says that it loads.
pub const SLOW: Duration = Duration::from_millis(300);

/// What a view shows in the place of its content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wait {
    /// Nothing: the content is there or comes soon.
    #[default]
    Nothing,
    /// That the content loads, because the file is busy.
    Loading,
    /// That the content did not load, and a button that tries again.
    Failed,
}

/// A load of a view.
#[derive(Default)]
pub struct Load {
    /// What the view shows until the content is there.
    pub wait: Wait,
    /// The load. To drop it cancels it.
    task: Option<Task<()>>,
}

impl Load {
    /// Waits for `answer` and gives it to `done`. `load` finds this load in the view. An alert shows
    /// `failed` when there is no answer.
    pub fn start<V: 'static, T: 'static>(
        &mut self,
        answer: impl Future<Output = mind_core::Result<T>> + 'static,
        failed: &'static str,
        load: fn(&mut V) -> &mut Self,
        done: impl FnOnce(&mut V, T, &mut Window, &mut Context<V>) + 'static,
        window: &Window,
        cx: &mut Context<V>,
    ) {
        self.wait = Wait::Nothing;
        let slow = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(SLOW).await;
            // It fails only when the view is gone.
            let _ = view.update(cx, |view, cx| {
                load(view).wait = Wait::Loading;
                cx.notify();
            });
        });
        self.task = Some(cx.spawn_in(window, async move |view, cx| {
            let answer = answer.await;
            // This stops the timer.
            drop(slow);
            let _ = view.update_in(cx, |view, window, cx| {
                load(view).wait = Wait::Nothing;
                match answer {
                    Ok(answer) => done(view, answer, window, cx),
                    Err(error) => {
                        load(view).wait = Wait::Failed;
                        alert::show(failed, &error, cx);
                    }
                }
                cx.notify();
            });
        }));
    }
}
