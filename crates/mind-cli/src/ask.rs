//! What: This file is responsible for one question to the user in the mode "ask", from the question to its
//! end.
//! Why: the open app shows a question until somebody takes it back. When the assistant stops, the user must
//! not see a question that no longer does anything.
//! How: `Question` takes its question back when it goes away, also after an error. A signal, such as the one
//! that Terminal sends for ⌃C, would end the program with no such step. Thus a thread waits for the signals
//! from the first question on: it takes the open question back and then ends the program. A signal right
//! after the yes can come too late: then the change is there, and the user can undo it.

use std::{
    future::poll_fn,
    io, process,
    sync::{Mutex, Once, PoisonError, mpsc},
    task::Poll,
    thread,
    time::{Duration, Instant},
};

use futures_executor::block_on;
use mind_core::{AssistantsService, Database, RequestId, RequestState};
use tokio::{
    runtime::Builder,
    signal::unix::{SignalKind, signal},
};

use crate::mind::{Failure, Result};

/// The time that an open app has to show a question. It looks for one each 250 ms.
const APP_TIME: Duration = Duration::from_secs(5);

/// The time between two looks for the answer of the user.
const LOOK: Duration = Duration::from_millis(100);

/// The question that is open now, for a signal. The program never has two at one time.
static OPEN: Mutex<Option<(AssistantsService, RequestId)>> = Mutex::new(None);

/// Takes the open question back.
fn take_back() {
    let open = OPEN.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some((assistants, id)) = open {
        // When it fails, the question goes away after some minutes.
        let _ = block_on(assistants.take_back(id));
    }
}

/// A question to which the user said yes.
pub struct Question {
    /// The request, which lets one change through.
    pub id: RequestId,
}

impl Drop for Question {
    fn drop(&mut self) {
        take_back();
    }
}

impl Question {
    /// Asks the user for the change that `summary` tells, and waits for the yes. `stopped` tells whether the
    /// assistant no longer waits.
    pub fn ask(db: &Database, summary: &str, stopped: &dyn Fn() -> bool) -> Result<Self> {
        static WATCH: Once = Once::new();
        WATCH.call_once(|| {
            // With no thread for the signals, a question of a stopped program goes away after some minutes.
            let _ = watch_signals();
        });
        let assistants = AssistantsService::new(db);
        let id = {
            // A signal waits for the lock, thus it finds the question.
            let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
            let id = block_on(assistants.ask(summary))?;
            *open = Some((assistants.clone(), id));
            id
        };
        let question = Self { id };
        let asked = Instant::now();
        let error = loop {
            match block_on(assistants.request_state(id))? {
                RequestState::Allowed => return Ok(question),
                RequestState::Refused => break "the user did not allow this change",
                RequestState::Sent if asked.elapsed() > APP_TIME => {
                    break "Mind must be open, because the user wants to allow each change";
                }
                RequestState::Sent | RequestState::Seen if stopped() => {
                    break "the assistant stopped before the user allowed this change";
                }
                RequestState::Sent | RequestState::Seen => thread::sleep(LOOK),
            }
        };
        Err(Failure::new(error))
    }
}

/// Starts the thread that ends the program after a signal.
fn watch_signals() -> io::Result<()> {
    let runtime = Builder::new_current_thread().enable_io().build()?;
    let mut signals = {
        let _inside = runtime.enter();
        let kinds = [
            SignalKind::interrupt(),
            SignalKind::terminate(),
            SignalKind::hangup(),
        ];
        kinds
            .map(signal)
            .into_iter()
            .collect::<io::Result<Vec<_>>>()?
    };
    thread::spawn(move || {
        runtime.block_on(poll_fn(|cx| {
            let came = signals.iter_mut().any(|one| one.poll_recv(cx).is_ready());
            if came { Poll::Ready(()) } else { Poll::Pending }
        }));
        // Another program can keep the file busy, and the user wants the program to end now.
        let (sender, done) = mpsc::channel();
        thread::spawn(move || {
            take_back();
            let _ = sender.send(());
        });
        let _ = done.recv_timeout(Duration::from_secs(1));
        process::exit(1);
    });
    Ok(())
}
