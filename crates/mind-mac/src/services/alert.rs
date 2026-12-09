//! What: the alert that tells the user that Mind could not save a change.
//! Why: Mind shows each change at once and saves it on the database thread. When the save
//! fails, such as on a full disk, the screen shows a change that the next start will not have.
//! A Mac app from Finder has no visible error output, thus only an alert reaches the user.
//! How: a native alert on the active window, with the error and its causes. While one alert
//! is open, the next failures go only to the error output, thus a failed save at each key
//! press shows one alert, not one for each key.

use std::error::Error;

use gpui_kit::{App, Global, PromptLevel};

/// Set while an alert is open.
struct AlertOpen;

impl Global for AlertOpen {}

/// Shows `message`, such as "Mind could not save the title", with `error` under it.
pub fn show(message: &str, error: &dyn Error, cx: &mut App) {
    let mut detail = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        detail += &format!(": {next}");
        cause = next.source();
    }
    eprintln!("mind: {message}: {detail}");
    if cx.has_global::<AlertOpen>() {
        return;
    }
    let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
        return;
    };
    let Ok(answer) = window.update(cx, |_, window, cx| {
        window.prompt(PromptLevel::Critical, message, Some(&detail), &["OK"], cx)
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
