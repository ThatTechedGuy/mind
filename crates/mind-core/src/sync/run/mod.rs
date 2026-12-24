//! What: This file is responsible for the loop that keeps sync running on a device. It runs the rounds,
//! and tells the app the state of sync.
//! Why: a change must reach the other devices in some seconds, and the app must never wait for the network
//! or the disk. A lost connection must pass with no work of the user. Another failure, such as a wrong key,
//! must stop until the user can repair it.
//! How: one thread of its own with its own `Syncer`. Four times each second, it asks the file whether another
//! connection changed it, which reads no table. A round runs about 1 s after such a change, and every 2 s to
//! get the entries of the other devices. After a failure that passes, the next try waits two times longer,
//! up to 5 minutes. After another failure, the loop waits for "Try again". When the `SyncLoop` goes, a flag
//! tells the round to stop after the entry or the part of a copy that it takes, thus "Turn off" does not
//! wait for a long join.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use super::{SetupCode, Syncer};
use crate::{Error, full_message};

/// The time between two looks at the file.
const TICK: Duration = Duration::from_millis(250);

/// The time from a change on this device to its round. More changes in this time go in the same round.
const AFTER_CHANGE: Duration = Duration::from_secs(1);

/// The time between two rounds that look for the entries of the other devices.
const LOOK_EACH: Duration = Duration::from_secs(2);

/// The wait after the first failure that passes, and the longest wait.
const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(5 * 60);

/// The state of sync, for the icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncState {
    /// A round sends the changes of this device, or gets the notes for the first time.
    Syncing,
    /// The last round worked.
    Synced,
    /// The storage cannot be reached now. Sync tries again after `retry_in`.
    Offline {
        /// The text of the failure.
        reason: String,
        /// The time until the next try.
        retry_in: Duration,
    },
    /// Sync stopped until the user repairs the failure and clicks "Try again".
    Failed {
        /// The text of the failure.
        reason: String,
    },
}

/// The handle of the loop. The loop stops when it goes.
#[derive(Debug)]
pub struct SyncLoop {
    try_again: Sender<()>,
    stop: Arc<AtomicBool>,
}

impl Drop for SyncLoop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl SyncLoop {
    /// Starts the sync of the database file `file` with the log of `code`. Sync must be on for the file.
    /// The thread of the loop calls `on_state` with each new state.
    pub fn start(
        file: PathBuf,
        code: SetupCode,
        on_state: impl Fn(SyncState) + Send + Sync + 'static,
    ) -> Self {
        let (try_again, asked) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let on_state = Arc::new(on_state);
        let (for_thread, stop_thread) = (on_state.clone(), stop.clone());
        let started = thread::Builder::new()
            .name("mind-sync".into())
            .spawn(move || run(&file, &code, &asked, stop_thread, &*for_thread));
        if let Err(error) = started {
            let reason = full_message(&Error::Io(error));
            on_state(SyncState::Failed { reason });
        }
        Self { try_again, stop }
    }

    /// Runs a round now, also after a failure that stopped the loop.
    pub fn try_again(&self) {
        // The thread stops only when this handle goes.
        let _ = self.try_again.send(());
    }
}

/// The loop of the thread.
fn run(
    file: &Path,
    code: &SetupCode,
    asked: &Receiver<()>,
    stop: Arc<AtomicBool>,
    on_state: &dyn Fn(SyncState),
) {
    let mut timing = Timing::new(Instant::now());
    let mut syncer = None;
    let mut seen = None;
    let mut shown = None;
    let mut show = |state: SyncState| {
        if shown.as_ref() != Some(&state) {
            on_state(state.clone());
            shown = Some(state);
        }
    };
    loop {
        match asked.recv_timeout(timing.wait(Instant::now())) {
            Ok(()) => timing.try_again(Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let syncer = match &mut syncer {
            Some(syncer) => syncer,
            // A failed open waits for "Try again", as a round does.
            None if !timing.due(Instant::now()) => continue,
            None => match Syncer::open(file, code.storage(), code.key.clone(), &code.folder) {
                Ok(mut new) => {
                    new.stop_with(stop.clone());
                    syncer.insert(new)
                }
                Err(error) => {
                    show(timing.after(Err(error), Instant::now()));
                    continue;
                }
            },
        };
        // The changes of this device. The rounds of this connection do not count.
        match syncer.outside_changes() {
            Ok(now) if seen.is_some_and(|seen| seen != now) => {
                timing.changed(Instant::now());
                seen = Some(now);
            }
            Ok(now) => seen = Some(now),
            Err(error) => show(timing.after(Err(error), Instant::now())),
        }
        if !timing.due(Instant::now()) {
            continue;
        }
        if timing.shows_work() {
            show(SyncState::Syncing);
        }
        let round = syncer.round().map(drop);
        // The app stopped the loop, thus it shows nothing more.
        if stop.load(Ordering::Relaxed) {
            return;
        }
        show(timing.after(round, Instant::now()));
    }
}

/// When the next round runs. It has no clock of its own, thus a test gives it the times.
#[derive(Debug)]
struct Timing {
    /// The time of the next round, or `None` until "Try again".
    next: Option<Instant>,
    /// The failures that passed, one after the other.
    failures: u32,
    /// Whether the next round has work that the icon shows.
    work: bool,
}

impl Timing {
    /// The first round runs at once, and shows its work.
    fn new(now: Instant) -> Self {
        Self {
            next: Some(now),
            failures: 0,
            work: true,
        }
    }

    /// The time to wait for the next round, at most one tick.
    fn wait(&self, now: Instant) -> Duration {
        let next = self.next.map(|next| next.saturating_duration_since(now));
        next.unwrap_or(TICK).min(TICK)
    }

    fn due(&self, now: Instant) -> bool {
        self.next.is_some_and(|next| next <= now)
    }

    /// Whether the icon shows the round. A look that finds nothing does not make the icon move, and a try
    /// after a failure keeps the failure on the icon until it works.
    fn shows_work(&self) -> bool {
        self.work && self.failures == 0
    }

    /// Another connection changed the file. The wait after a failure stays.
    fn changed(&mut self, now: Instant) {
        if self.failures > 0 {
            return;
        }
        if let Some(next) = &mut self.next {
            *next = (*next).min(now + AFTER_CHANGE);
            self.work = true;
        }
    }

    /// "Try again" runs a round now.
    fn try_again(&mut self, now: Instant) {
        *self = Self::new(now);
    }

    /// Plans the next round after the result of a round, and returns the state that it shows.
    fn after(&mut self, result: crate::Result<()>, now: Instant) -> SyncState {
        match result {
            Ok(()) => {
                *self = Self {
                    next: Some(now + LOOK_EACH),
                    failures: 0,
                    work: false,
                };
                SyncState::Synced
            }
            Err(Error::Sync(error)) if error.passes() => {
                self.failures += 1;
                let retry_in = wait_after(self.failures);
                self.next = Some(now + retry_in);
                let reason = full_message(&error);
                SyncState::Offline { reason, retry_in }
            }
            Err(error) => {
                self.next = None;
                SyncState::Failed {
                    reason: full_message(&error),
                }
            }
        }
    }
}

/// The wait after `failures` failures that passed: two times longer each time, up to `LONGEST_WAIT`.
fn wait_after(failures: u32) -> Duration {
    let doubles = failures.saturating_sub(1).min(16);
    (FIRST_WAIT * 2u32.pow(doubles)).min(LONGEST_WAIT)
}

#[cfg(test)]
mod tests;
