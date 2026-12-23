//! What: This file is responsible for the alert that tells the user that Mind could not save a
//! change.
//! Why: Mind shows each change at once and saves it on the database thread. When the save
//! fails, such as on a full disk, the screen shows a change that the next start will not have.
//! A Mac app from Finder has no visible error output, thus only an alert reaches the user.
//! How: a native alert on the active window, with the error and its causes. While one alert
//! is open, the next failures go only to the error output, thus a failed save at each key
//! press shows one alert, not one for each key. `tell` shows an alert that is no failure, such as
//! for a link to a page in the Trash.

use std::error::Error;

use gpui_kit::{App, Global, PromptLevel};

/// Set while an alert is open.
struct AlertOpen;

impl Global for AlertOpen {}

/// Shows `message`, such as "Mind could not save the title", with `error` under it.
pub fn show(message: &str, error: &dyn Error, cx: &mut App) {
    let detail = mind_core::full_message(error);
    eprintln!("mind: {message}: {detail}");
    tell(PromptLevel::Critical, message, &detail, cx);
}

/// Shows `message` with `detail` under it, and an OK button, when no other alert is open. It shows
/// after the current update, because a click handler already updates its window.
pub fn tell(level: PromptLevel, message: &str, detail: &str, cx: &mut App) {
    let (message, detail) = (message.to_owned(), detail.to_owned());
    cx.defer(move |cx| prompt(level, &message, &detail, cx));
}

/// Shows the alert now.
fn prompt(level: PromptLevel, message: &str, detail: &str, cx: &mut App) {
    if cx.has_global::<AlertOpen>() {
        return;
    }
    let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
        return;
    };
    let Ok(answer) = window.update(cx, |_, window, cx| {
        window.prompt(level, message, Some(detail), &["OK"], cx)
    }) else {
        return;
    };
    cx.set_global(AlertOpen);
    cx.spawn(async move |cx| {
        let _ = answer.await;
        cx.update(|cx| cx.remove_global::<AlertOpen>());
    })
    .detach();
}
