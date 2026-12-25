//! What: This file is responsible for the state of the Sync tab of the settings. It has the fields of the
//! storage and of the setup code, the work on its way and its error, and the code that shows.
//! Why: the user starts sync, joins with a code, sees the state, sees the code again, and turns sync off
//! here. A failure must tell what is wrong next to the part that failed.
//! How: a view. It gives each click to `Syncing`, which owns sync for all the windows, and shows the answer.
//! The code shows after a new start and after Touch ID, and goes when the settings close. Turn off asks
//! first, because the code then leaves the Keychain. Under the form, it shows the changes that met, which
//! the library keeps, also while sync is off. A click on an item opens its page, its line, the Trash, or
//! the other version, through the commands of the window.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, PromptLevel, SharedString, Subscription,
    UniformListScrollHandle, Window, base::input::InputState, prelude::*,
};
use mind_core::{Conflict, Storage};

use crate::{
    app::commands::{OpenPageAt, OpenPageHistory, OpenTrash},
    components::{
        OnClick, OnPick,
        met_list::{MetItem, MetList},
        sync_form::{StorageFields, StorageKind, SyncCallbacks, SyncForm, SyncStep},
        sync_status::sentence,
    },
    services::{
        alert,
        library::Library,
        sync::{SyncShown, Syncing},
    },
};

/// The Sync tab.
pub(super) struct SyncTab {
    sync: Entity<Syncing>,
    /// The notes, which keep the changes that met.
    library: Entity<Library>,
    /// The scroll position of the changes that met.
    met_scroll: UniformListScrollHandle,
    kind: StorageKind,
    storage: StorageFields,
    join_code: Entity<InputState>,
    /// Whether the user picked "Another Mac syncs already".
    join: bool,
    busy: Option<SyncStep>,
    error: Option<(SyncStep, SharedString)>,
    code: Option<SharedString>,
    /// Draws the tab again when the state of sync or the changes that met change.
    _sync: [Subscription; 2],
}

impl SyncTab {
    /// Makes the tab of `sync`, with the changes that met of `library`.
    pub(super) fn new(
        sync: Entity<Syncing>,
        library: Entity<Library>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut input = |placeholder: &str, masked: bool| {
            let placeholder = placeholder.to_owned();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .masked(masked)
            })
        };
        let storage = StorageFields {
            address: input("https://s3.example.com", false),
            r2_address: input(
                "https://<account id>.r2.cloudflarestorage.com/my-notes",
                false,
            ),
            region: input("us-east-1", false),
            bucket: input("my-notes", false),
            key_id: input("AKIA…", false),
            secret: input("", true),
        };
        let join_code = input("mind-sync-1:…", false);
        Self {
            _sync: [
                cx.observe(&sync, |_, _, cx| cx.notify()),
                cx.observe(&library, |_, _, cx| cx.notify()),
            ],
            sync,
            library,
            met_scroll: UniformListScrollHandle::new(),
            kind: StorageKind::AmazonS3,
            storage,
            join_code,
            join: false,
            busy: None,
            error: None,
            code: None,
        }
    }

    /// The storage of the fields of the kind that the user picked, when all of them are there.
    fn storage(&self, cx: &Context<Self>) -> Option<Storage> {
        let value = |input: &Entity<InputState>| input.read(cx).value().to_string();
        let fields = &self.storage;
        let (region, bucket) = (value(&fields.region), value(&fields.bucket));
        let (key_id, secret) = (value(&fields.key_id), value(&fields.secret));
        match self.kind {
            StorageKind::AmazonS3 => Storage::amazon_s3(&region, &bucket, &key_id, &secret),
            StorageKind::CloudflareR2 => Storage::r2(&value(&fields.r2_address), &key_id, &secret),
            StorageKind::Other => {
                Storage::from_fields(&value(&fields.address), &region, &bucket, &key_id, &secret)
            }
        }
    }

    /// Starts sync on this Mac with the storage of the fields.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(storage) = self.storage(cx) else {
            let text = match self.kind {
                StorageKind::AmazonS3 => "Fill in the region, the bucket, and both keys.",
                StorageKind::CloudflareR2 => {
                    "Fill in the S3 API address with the bucket at its end, and both keys."
                }
                StorageKind::Other => "Fill in the address, the region, the bucket, and both keys.",
            };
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

    /// The list of the changes that met, when it has items.
    fn met_list(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let list = self.library.read(cx).changes_met().clone();
        if list.is_empty() {
            return None;
        }
        let items = list.iter().map(|item| MetItem {
            summary: item.summary.clone().into(),
            detail: item.detail.clone().into(),
            opens: item.title.is_some(),
            has_version: item.version.is_some() && !item.trashed,
        });
        // The callbacks use the list of this frame, thus a list that loads again cannot change the item.
        let pick = |work: fn(&Conflict, &mut Window, &mut App)| -> OnPick<usize> {
            let list = list.clone();
            Rc::new(move |index, window, cx| work(&list[index], window, cx))
        };
        let library = self.library.downgrade();
        let forget = move |ids: Vec<uuid::Uuid>, cx: &mut App| {
            let _ = library.update(cx, |library, cx| library.forget_met(ids, cx));
        };
        let on_remove: OnPick<usize> = {
            let (list, forget) = (list.clone(), forget.clone());
            Rc::new(move |index, _, cx| forget(vec![list[index].id], cx))
        };
        let all: Vec<_> = list.iter().map(|item| item.id).collect();
        let remove_all: OnClick = Rc::new(move |_, cx| forget(all.clone(), cx));
        Some(
            MetList {
                items: items.collect(),
                scroll: self.met_scroll.clone(),
                on_open: pick(open_item),
                on_version: pick(|item, window, cx| {
                    if let Some(page) = item.page {
                        window.dispatch_action(Box::new(OpenPageHistory(page, item.version)), cx);
                    }
                }),
                on_remove,
                on_remove_all: Rc::new(move |window, cx| {
                    ask_remove_all(remove_all.clone(), window, cx)
                }),
            }
            .into_any_element(),
        )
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

/// Opens the place of `item`: its page at its line, or the Trash when the page is there.
fn open_item(item: &Conflict, window: &mut Window, cx: &mut App) {
    match (item.page, item.trashed) {
        (Some(_), true) => window.dispatch_action(Box::new(OpenTrash), cx),
        (Some(page), false) => {
            let line = item.block.filter(|_| item.line_here);
            window.dispatch_action(Box::new(OpenPageAt(page, line)), cx);
        }
        (None, _) => {}
    }
}

/// Asks first, then removes all the changes that met with `remove_all`.
fn ask_remove_all(remove_all: OnClick, window: &mut Window, cx: &mut App) {
    let answer = window.prompt(
        PromptLevel::Info,
        "Remove all the changes from the list?",
        Some("Your notes do not change. The changes also go from the list on your other devices."),
        &["Remove All", "Cancel"],
        cx,
    );
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        if answer.await == Ok(0) {
            let _ = handle.update(cx, |_, window, cx| remove_all(window, cx));
        }
    })
    .detach();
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
            on_pick_kind: {
                let this = cx.weak_entity();
                Rc::new(move |kind, _, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.kind = kind;
                        this.error = None;
                        cx.notify();
                    });
                })
            },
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
            kind: self.kind,
            storage: self.storage.clone(),
            join_code: self.join_code.clone(),
            join: self.join,
            busy: self.busy,
            error: self.error.clone(),
            code: self.code.clone(),
            callbacks,
            met: self.met_list(cx),
        }
        .into_any_element()
    }
}
