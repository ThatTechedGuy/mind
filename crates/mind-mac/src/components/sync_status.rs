//! What: This file is responsible for the look of the state of sync: its icon, its words, and its reason. It
//! also draws the sync icon of the sidebar, with a dot when changes met.
//! Why: the sidebar and Settings must show the same icon and the same words for each state. The user must
//! see that two devices changed the same thing, also when the window shows no page of it.
//! How: `sync_look` gives the look of a state. `SyncIcon` is a small icon button with the look in its
//! tooltip, and a purple dot with the count of the changes that met. A click opens the Sync tab, which has
//! the reason, "Try again", and the list of the changes that met.

use std::time::Duration;

use gpui_kit::{
    App, SharedString, TestSupportExt as _, Window, assets::IconName, component::tooltip::Tooltip,
    div, prelude::*,
};
use mind_core::SyncState;

use crate::{
    components::{OnClick, controls::icon_button},
    theme::{ICON_BUTTON, MET_DOT, PURPLE, RADIUS_FULL, RED, Theme},
};

/// How a state of sync looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncLook {
    /// The cloud of the state.
    pub icon: IconName,
    /// The state in a few words, such as "Offline".
    pub title: &'static str,
    /// Why, and what Mind does next, as a sentence. A state that works has none.
    pub reason: Option<String>,
    /// Whether sync waits for the user: the icon is red.
    pub stopped: bool,
}

/// The look of `state`.
pub fn sync_look(state: &SyncState) -> SyncLook {
    match state {
        SyncState::Syncing => SyncLook {
            icon: IconName::CloudSync,
            title: "Syncing…",
            reason: None,
            stopped: false,
        },
        SyncState::Synced => SyncLook {
            icon: IconName::CloudCheck,
            title: "Synced",
            reason: None,
            stopped: false,
        },
        SyncState::Offline { reason, retry_in } => SyncLook {
            icon: IconName::CloudOff,
            title: "Offline",
            reason: Some(format!(
                "{}. Mind tries again in {}, and keeps your changes until then.",
                sentence(reason),
                wait(*retry_in)
            )),
            stopped: false,
        },
        SyncState::Failed { reason } => SyncLook {
            icon: IconName::CloudAlert,
            title: "Sync stopped",
            reason: Some(format!(
                "{}. Your changes stay on this Mac.",
                sentence(reason)
            )),
            stopped: true,
        },
    }
}

/// `text` with a capital first letter, as the first words of a sentence.
pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A wait in words, such as "8 seconds" or "4 minutes".
fn wait(time: Duration) -> String {
    match time.as_secs() {
        ..=1 => "1 second".to_owned(),
        seconds @ ..=90 => format!("{seconds} seconds"),
        seconds => format!("{} minutes", seconds.div_ceil(60)),
    }
}

/// The sync icon of the sidebar.
#[derive(IntoElement)]
pub struct SyncIcon {
    /// The state that the icon shows.
    pub state: SyncState,
    /// The number of the changes that met.
    pub met: usize,
    /// Opens the Sync tab.
    pub on_click: OnClick,
}

impl RenderOnce for SyncIcon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let look = sync_look(&self.state);
        let tip = match &look.reason {
            Some(reason) => format!("{}: {reason}", look.title),
            None => look.title.to_owned(),
        };
        let tip: SharedString = match self.met {
            0 => tip.into(),
            1 => format!("{tip}. 1 change met: click to see it.").into(),
            count => format!("{tip}. {count} changes met: click to see them.").into(),
        };
        let on_click = self.on_click;
        icon_button("sync-icon", look.icon, ICON_BUTTON, palette)
            .when(look.stopped, |this| this.text_color(RED))
            .relative()
            .when(self.met > 0, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(MET_DOT)
                        .rounded(RADIUS_FULL)
                        .bg(PURPLE),
                )
            })
            .on_click(move |_, window, cx| {
                // The "Settings" row under the icon would open the first tab.
                cx.stop_propagation();
                on_click(window, cx);
            })
            .tooltip({
                let tip = tip.clone();
                move |window, cx| Tooltip::new(tip.clone()).build(window, cx)
            })
            .test_support()
            .aria_label(tip)
    }
}
