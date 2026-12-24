//! What: This file is responsible for the state of the Sync tab of the settings. It has the fields of the
//! storage and of the setup code, the work on its way and its error, and the code that shows.
//! Why: the user starts sync, joins with a code, sees the state, sees the code again, and turns sync off
//! here. A failure must tell what is wrong next to the part that failed.
//! How: a view. It gives each click to `Syncing`, which owns sync for all the windows, and shows the answer.
//! The code shows after a new start and after Touch ID, and goes when the settings close. Turn off asks
//! first, because the code then leaves the Keychain.

use std::rc::Rc;

use gpui_kit::{
    Context, Entity, PromptLevel, SharedString, Subscription, Window, base::input::InputState,
    prelude::*,
};
use mind_core::Storage;

use crate::{
    components::{
        OnClick,
        sync_form::{StorageFields, SyncCallbacks, SyncForm, SyncStep},
        sync_status::sentence,
    },
    services::{
        alert,
        sync::{SyncShown, Syncing},
    },
};

/// The Sync tab.
pub(super) struct SyncTab {
    sync: Entity<Syncing>,
    storage: StorageFields,
    join_code: Entity<InputState>,
    /// Whether the user picked "Another Mac syncs already".
    join: bool,
    busy: Option<SyncStep>,
    error: Option<(SyncStep, SharedString)>,
    code: Option<SharedString>,
    /// Draws the tab again when the state of sync changes.
    _sync: Subscription,
}

impl SyncTab {
    /// Makes the tab of `sync`.
    pub(super) fn new(sync: Entity<Syncing>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &str, masked: bool| {
            let placeholder = placeholder.to_owned();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .masked(masked)
            })
        };
        let storage = StorageFields {
            address: input("https://s3.us-east-1.amazonaws.com", false),
            region: input("us-east-1", false),
            bucket: input("my-notes", false),
            key_id: input("AKIA…", false),
            secret: input("", true),
        };
        let join_code = input("mind-sync-1:…", false);
        Self {
            _sync: cx.observe(&sync, |_, _, cx| cx.notify()),
            sync,
            storage,
            join_code,
            join: false,
            busy: None,
            error: None,
            code: None,
        }
    }

    /// The storage of the fields, when the region, the bucket, and both keys are there.
    fn storage(&self, cx: &Context<Self>) -> Option<Storage> {
        let value = |input: &Entity<InputState>| input.read(cx).value().to_string();
        let fields = &self.storage;
        Storage::from_fields(
            &value(&fields.address),
            &value(&fields.region),
            &value(&fields.bucket),
            &value(&fields.key_id),
            &value(&fields.secret),
        )
    }

    /// Starts sync on this Mac with the storage of the fields.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(storage) = self.storage(cx) else {
            let text = "Fill in the region, the bucket, and both keys.";
            self.error = Some((SyncStep::Start, text.into()));
            return cx.notify();
        };
        let started = self.sync.update(cx, |sync, cx| sync.start_new(storage, cx));
        self.run(SyncStep::Start, started, window, cx);
    }

    /// Joins with the code of the field.
    fn join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.join_code.read(cx).value().to_string();
        let joined = self.sync.update(cx, |sync, cx| sync.join(&text, cx));
        self.run(SyncStep::Join, joined, window, cx);
    }

    /// Shows `step` as busy until `work` ends, and then its error, or the new code of a start.
    fn run(
        &mut self,
        step: SyncStep,
        work: gpui_kit::Task<gpui_kit::Result<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = Some(step);
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(code) => {
                        // The secret and the code are in the Keychain now, and not in a field.
                        for input in [&this.storage.secret, &this.join_code] {
                            input.update(cx, |input, cx| input.set_value("", window, cx));
                        }
                        if step == SyncStep::Start {
                            this.code = Some(code.into());
                        }
                    }
                    Err(error) => this.error = Some((step, message(&error).into())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows the code after Touch ID or the password.
    fn show_code(&mut self, cx: &mut Context<Self>) {
        self.busy = Some(SyncStep::ShowCode);
        self.error = None;
        cx.notify();
        let code = self.sync.read(cx).reveal_code(cx);
        cx.spawn(async move |this, cx| {
            let code = code.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match code {
                    Ok(code) => this.code = code.map(Into::into),
                    Err(error) => this.error = Some((SyncStep::ShowCode, message(&error).into())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks first, then turns sync off. A failure shows an alert.
    fn turn_off(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            "Turn off sync on this Mac?",
            Some(
                "The notes stay on this Mac and in the bucket. Mind removes the setup code from this \
                 Mac. Without the code in your password manager or on another Mac, nobody can read \
                 the notes in the bucket.",
            ),
            &["Turn Off", "Cancel"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            let Ok(off) = this.update(cx, |this, cx| {
                this.code = None;
                this.error = None;
                this.sync.update(cx, |sync, cx| sync.turn_off(cx))
            }) else {
                return;
            };
            if let Err(error) = off.await {
                cx.update(|cx| alert::show("Turn off sync did not finish", error.as_ref(), cx));
            }
        })
        .detach();
    }

    /// A callback that runs `work` on this tab.
    fn callback(
        &self,
        work: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> OnClick {
        let this = cx.weak_entity();
        Rc::new(move |window, cx| {
            let _ = this.update(cx, |this, cx| work(this, window, cx));
        })
    }
}

/// The text of a failure as a sentence: "The storage has no bucket with this name."
fn message(error: &impl std::fmt::Display) -> String {
    let text = format!("{error:#}");
    format!("{}.", sentence(text.trim_end_matches('.')))
}

impl Render for SyncTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sync = self.sync.read(cx);
        let state = match sync.shown() {
            SyncShown::Loading => return gpui_kit::div().into_any_element(),
            SyncShown::Off => None,
            SyncShown::On(state) => Some(state.clone()),
        };
        let place = sync
            .place()
            .map(|place| SharedString::from(place.to_owned()));
        let callbacks = SyncCallbacks {
            on_start: self.callback(Self::start, cx),
            on_join: self.callback(Self::join, cx),
            on_try_again: self.callback(
                |this, _, cx| this.sync.update(cx, |sync, cx| sync.try_again(cx)),
                cx,
            ),
            on_show_code: self.callback(|this, _, cx| this.show_code(cx), cx),
            on_hide_code: self.callback(
                |this, _, cx| {
                    this.code = None;
                    cx.notify();
                },
                cx,
            ),
            on_turn_off: self.callback(Self::turn_off, cx),
            on_pick_join: {
                let this = cx.weak_entity();
                Rc::new(move |join, _, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.join = join;
                        this.error = None;
                        cx.notify();
                    });
                })
            },
        };
        SyncForm {
            state,
            place,
            storage: self.storage.clone(),
            join_code: self.join_code.clone(),
            join: self.join,
            busy: self.busy,
            error: self.error.clone(),
            code: self.code.clone(),
            callbacks,
        }
        .into_any_element()
    }
}
