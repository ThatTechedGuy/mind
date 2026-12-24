//! What: This file is responsible for the sync of this Mac in the app. It starts sync with a new code or with
//! the code of another Mac, keeps the loop of sync running, and turns sync off. It has the state that the
//! icon and Settings show, and it shows the code again after Touch ID or the password.
//! Why: all the windows show one state of sync, and only one loop may run for the notes. Mind must go
//! online for sync only after the user turned it on, and a check that fails must change no notes.
//! How: one GPUI entity for the app. At the start, it asks the database whether sync is on, and reads the
//! code from the Keychain on a background thread. `SyncLoop` of the core runs the rounds on its own
//! thread, and sends each new state through a channel. The changes that a round writes come to the views
//! as the changes of another program, through `library/outside.rs`. A new setup checks the storage first,
//! then keeps the code in the Keychain, and only then turns sync on in the database.

use std::{io, path::PathBuf, sync::Arc};

use futures_channel::mpsc;
use futures_util::StreamExt as _;
use gpui_kit::{App, AppContext as _, Context, Result, Task};
use mind_core::{Database, SetupCode, Storage, SyncLoop, SyncService, SyncState};

use crate::services::keychain::Secrets;

/// The text of macOS before Touch ID: "Mind is trying to …".
const SHOW_REASON: &str = "show the setup code of sync";

/// The failure when sync is on and the Keychain has no code.
const NO_CODE: &str = "the Keychain of this Mac has no setup code. Turn sync off, and join again with \
                       the setup code";

/// What the icon and Settings show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncShown {
    /// The database did not answer yet.
    Loading,
    /// Sync is off. Mind does not go online for it.
    Off,
    /// Sync is on, in this state.
    On(SyncState),
}

/// The sync of this Mac.
pub struct Syncing {
    service: SyncService,
    /// The database file, which the loop opens with a connection of its own.
    file: PathBuf,
    secrets: Arc<dyn Secrets>,
    shown: SyncShown,
    /// The bucket and the address of the storage, for Settings.
    place: Option<String>,
    /// The loop. It stops when it goes.
    run: Option<SyncLoop>,
    /// Whether a setup checks the storage now. A second setup at the same time could join another log.
    setting_up: bool,
    /// Reads the code from the Keychain and starts the loop. Turn off drops it, thus a late answer of the
    /// Keychain cannot start sync again.
    resuming: Task<()>,
    /// Takes the states of the loop.
    _states: Task<()>,
}

impl Syncing {
    /// The sync of the notes in `db`, which is the file `file`, with the code in `secrets`. When sync is on,
    /// the loop starts.
    pub fn new(
        db: &Database,
        file: PathBuf,
        secrets: Arc<dyn Secrets>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            service: SyncService::new(db),
            file,
            secrets,
            shown: SyncShown::Loading,
            place: None,
            run: None,
            setting_up: false,
            resuming: Task::ready(()),
            _states: Task::ready(()),
        };
        this.resume(cx);
        this
    }

    /// What the icon and Settings show.
    pub fn shown(&self) -> &SyncShown {
        &self.shown
    }

    /// The bucket and the address of the storage, while sync is on.
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }

    /// Starts the loop when sync is on, with the code in the Keychain.
    fn resume(&mut self, cx: &mut Context<Self>) {
        let (is_on, secrets) = (self.service.is_on(), self.secrets.clone());
        self.resuming = cx.spawn(async move |this, cx| {
            let shown = match is_on.await {
                Ok(false) => SyncShown::Off,
                Ok(true) => match cx.background_spawn(async move { secrets.code() }).await {
                    Ok(Some(text)) => match SetupCode::parse(&text) {
                        Ok(code) => {
                            let _ = this.update(cx, |this, cx| this.start_loop(code, cx));
                            return;
                        }
                        Err(error) => failed(&error),
                    },
                    Ok(None) => failed(&NO_CODE),
                    Err(error) => failed(&format!(
                        "the Keychain did not give the setup code: {error}"
                    )),
                },
                Err(error) => failed(&mind_core::full_message(&error)),
            };
            let _ = this.update(cx, |this, cx| this.show(shown, cx));
        });
    }

    /// Checks the storage, starts a new log, and turns sync on. The task gives the new code.
    pub fn start_new(&mut self, storage: Storage, cx: &mut Context<Self>) -> Task<Result<String>> {
        self.begin(SetupCode::new(storage), true, cx)
    }

    /// Checks the code of another Mac, and turns sync on with it.
    pub fn join(&mut self, text: &str, cx: &mut Context<Self>) -> Task<Result<String>> {
        match SetupCode::parse(text) {
            Ok(code) => self.begin(code, false, cx),
            Err(error) => Task::ready(Err(error.into())),
        }
    }

    // shortcut: the order check, keep, turn on, undo, and the guard live in the Mac app. Move them to mind-core
    // with the setup of the iPhone app.
    /// Checks `code`, keeps it in the Keychain, turns sync on, and starts the loop. A failure leaves the notes
    /// and the Keychain as they were.
    fn begin(
        &mut self,
        code: SetupCode,
        first: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<String>> {
        if self.setting_up || self.shown != SyncShown::Off {
            let busy = io::Error::other("a setup of sync runs already, or sync is on");
            return Task::ready(Err(busy.into()));
        }
        self.setting_up = true;
        let (service, secrets) = (self.service.clone(), self.secrets.clone());
        let checked = service.check(&code, first);
        cx.spawn(async move |this, cx| {
            let done: Result<String> = async {
                checked.await?;
                let text = code.text();
                let (saved, keep) = (text.clone(), secrets.clone());
                cx.background_spawn(async move { keep.save_code(&saved) })
                    .await?;
                if let Err(error) = service.turn_on().await {
                    let _ = cx
                        .background_spawn(async move { secrets.remove_code() })
                        .await;
                    return Err(error.into());
                }
                this.update(cx, |this, cx| this.start_loop(code, cx))?;
                Ok(text)
            }
            .await;
            let _ = this.update(cx, |this, _| this.setting_up = false);
            done
        })
    }

    /// Turns sync off: the loop stops, the database forgets the marks of sync, and the Keychain forgets the
    /// code. The notes stay on this Mac and in the bucket.
    pub fn turn_off(&mut self, cx: &mut Context<Self>) -> Task<Result<()>> {
        self.run = None;
        self.resuming = Task::ready(());
        self._states = Task::ready(());
        let (off, secrets) = (self.service.turn_off(), self.secrets.clone());
        cx.spawn(async move |this, cx| {
            if let Err(error) = off.await {
                let reason = mind_core::full_message(&error);
                this.update(cx, |this, cx| this.show(failed(&reason), cx))?;
                return Err(error.into());
            }
            this.update(cx, |this, cx| {
                this.place = None;
                this.show(SyncShown::Off, cx);
            })?;
            let removed = cx.background_spawn(async move { secrets.remove_code() });
            removed.await.map_err(|error| {
                io::Error::other(format!(
                    "sync is off, but the Keychain kept the setup code: {error}"
                ))
            })?;
            Ok(())
        })
    }

    /// Runs a round now. When the loop could not start, it reads the code again.
    pub fn try_again(&mut self, cx: &mut Context<Self>) {
        match &self.run {
            Some(run) => run.try_again(),
            None => self.resume(cx),
        }
    }

    /// Asks for Touch ID or the password, and then gives the code. `None` when the owner said no.
    pub fn reveal_code(&self, cx: &App) -> Task<Result<Option<String>>> {
        let secrets = self.secrets.clone();
        cx.background_spawn(async move {
            if !secrets.confirm_owner(SHOW_REASON)? {
                return Ok(None);
            }
            match secrets.code()? {
                Some(code) => Ok(Some(code)),
                None => Err(io::Error::other(NO_CODE).into()),
            }
        })
    }

    /// Starts the loop with `code`, and shows each state that it sends.
    fn start_loop(&mut self, code: SetupCode, cx: &mut Context<Self>) {
        let storage = code.storage();
        self.place = Some(format!("{} at {}", storage.bucket, storage.address));
        let (tell, mut states) = mpsc::unbounded();
        self.run = Some(SyncLoop::start(self.file.clone(), code, move |state| {
            let _ = tell.unbounded_send(state);
        }));
        self.show(SyncShown::On(SyncState::Syncing), cx);
        self._states = cx.spawn(async move |this, cx| {
            while let Some(state) = states.next().await {
                if this
                    .update(cx, |this, cx| this.show(SyncShown::On(state), cx))
                    .is_err()
                {
                    return;
                }
            }
        });
    }

    fn show(&mut self, shown: SyncShown, cx: &mut Context<Self>) {
        self.shown = shown;
        cx.notify();
    }
}

/// The state of a failure with the text `reason`.
fn failed(reason: &dyn std::fmt::Display) -> SyncShown {
    SyncShown::On(SyncState::Failed {
        reason: reason.to_string(),
    })
}
