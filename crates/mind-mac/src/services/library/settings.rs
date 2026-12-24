//! What: This file is responsible for the settings that the app shares with the assistants. It gives the
//! database the settings of the app, and applies the settings that an assistant changed.
//! Why: an assistant uses the `mind` command, which does not know the themes of the app. A change must show
//! at once, or at the next start when Mind is closed.
//! How: at the start and after each change from outside, `take_settings` gets the values that an
//! assistant set. Then, and after each change of the theme, `share_settings` publishes the settings.

use gpui_kit::Context;
use mind_core::SettingsService;

use super::Library;
use crate::services::preferences::Preferences;

impl Library {
    /// Applies the settings that an assistant changed, and then publishes all the settings.
    pub(super) fn take_settings(&self, cx: &mut Context<Self>) {
        let asked = SettingsService::new(&self.db).asked();
        cx.spawn(async move |this, cx| {
            let asked = match asked.await {
                Ok(asked) => asked,
                Err(error) => {
                    eprintln!("mind: the settings of an assistant did not load: {error}");
                    return;
                }
            };
            let _ = this.update(cx, |library, cx| {
                if !asked.is_empty() {
                    Preferences::set(&asked, cx);
                    // An equal value must also lose its mark.
                    library.shared_settings.clear();
                }
                library.share_settings(cx);
            });
        })
        .detach();
    }

    /// Publishes the settings when they are not the ones of the last call.
    pub(super) fn share_settings(&mut self, cx: &mut Context<Self>) {
        let settings = Preferences::settings(cx);
        if self.shared_settings == settings {
            return;
        }
        self.shared_settings.clone_from(&settings);
        let published = SettingsService::new(&self.db).publish(settings);
        cx.spawn(async move |_, _| {
            if let Err(error) = published.await {
                eprintln!("mind: the settings were not shared: {error}");
            }
        })
        .detach();
    }
}
