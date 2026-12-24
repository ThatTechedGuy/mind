//! What: This file is responsible for the questions of the assistants. In the mode "ask", an assistant
//! asks before each change, and this shows the question.
//! Why: the user must be able to say no to a change before it happens.
//! How: after each change from outside, `ask_user` gets the requests that wait. This also tells the
//! assistant that the user can see them, thus the assistant does not wait for a closed app. The
//! questions show one after the other, as native alerts. An answer that comes too fast does not count.

use std::{
    mem,
    time::{Duration, Instant},
};

use gpui_kit::{AsyncApp, Context, PromptLevel};
use mind_core::Request;

use super::Library;
use crate::services::alert;

/// The least time to read a question. A faster answer is a key that the user typed for the page.
const READ_TIME: Duration = Duration::from_millis(700);

impl Library {
    /// Shows the questions that wait. With no window, nobody can answer: then the assistant sees that
    /// Mind is closed.
    pub(super) fn ask_user(&self, cx: &mut Context<Self>) {
        if cx.windows().is_empty() {
            return;
        }
        let service = self.assistants_service.clone();
        cx.spawn(async move |this, cx| {
            // The first question on the screen asks for the next one.
            let start = |library: &mut Self| !mem::replace(&mut library.asking, true);
            loop {
                let request = match service.waiting().await {
                    Ok(requests) => requests.into_iter().next(),
                    Err(error) => {
                        eprintln!("mind: the questions of assistants did not load: {error}");
                        return;
                    }
                };
                let Some(request) = request else { return };
                if !matches!(this.update(cx, |library, _| start(library)), Ok(true)) {
                    return;
                }
                let answer = ask(&request, cx).await;
                let _ = this.update(cx, |library, _| library.asking = false);
                let Some(yes) = answer else { return };
                if let Err(error) = service.answer(request.id, yes).await {
                    cx.update(|cx| alert::show("Mind could not keep your answer", &error, cx));
                    return;
                }
            }
        })
        .detach();
    }
}

/// Shows `request` on the active window, and waits for the answer. `None` when no window can show it.
/// Mind stays behind the program of the assistant, because the user can be typing there: the Dock icon
/// tells that Mind waits.
// shortcut: when the assistant stops waiting, its question stays until the user closes it, and the answer
// does nothing. Close it when GPUI can close an alert.
async fn ask(request: &Request, cx: &mut AsyncApp) -> Option<bool> {
    let message = format!("Let {} change your notes?", request.author);
    loop {
        let shown = Instant::now();
        let yes = show(&message, &request.summary, cx)?.await;
        // A question that comes while the user types gets the next Return or Space.
        if shown.elapsed() > READ_TIME {
            return Some(yes);
        }
    }
}

/// Shows one question. The answer is true for "Allow".
fn show(message: &str, summary: &str, cx: &mut AsyncApp) -> Option<impl Future<Output = bool>> {
    cx.update(|cx| {
        let window = cx
            .active_window()
            .or_else(|| cx.windows().first().copied())?;
        let answer = window.update(cx, |_, window, cx| {
            window.request_attention();
            let answers = ["Allow", "Don’t allow"];
            window.prompt(PromptLevel::Info, message, Some(summary), &answers, cx)
        });
        let answer = answer.ok()?;
        Some(async { answer.await == Ok(0) })
    })
}
