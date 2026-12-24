//! What: This file is responsible for the threads that send the requests of the pictures and of the full
//! copies. It runs a job on the next free thread, and gives its result back to the thread that leads.
//! Why: one request waits for the network most of its time. Many requests at the same time make the
//! pictures and the copies go up and come down much faster. Only the thread that leads uses the database.
//! How: `PARALLEL` threads in a scope take the jobs from one channel, and send their results on a second
//! channel. The lead runs on the thread of the caller: it sends jobs and reads results, and thus decides
//! how many bytes are in memory. When the lead returns, the threads drop the jobs that wait, and a job that
//! runs can see it.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use crate::sync::remote::PARALLEL;

/// The panic of a lead that gives a job after the threads ended, which `run` does not let happen.
pub(super) const RUNNING: &str = "the threads run until the lead returns";

/// Runs `work` for each job that `lead` sends, on `PARALLEL` threads, and returns what `lead` returns. The
/// lead reads one result for each job that it sent, in the order in which the jobs end. `work` also gets a
/// flag that is true when the lead returned, thus a long job can stop early.
pub(super) fn run<J: Send, R: Send, T>(
    work: impl Fn(J, &AtomicBool) -> R + Sync,
    lead: impl FnOnce(&Sender<J>, &Receiver<R>) -> T,
) -> T {
    let (jobs, queue) = mpsc::channel::<J>();
    let (results, answers) = mpsc::channel::<R>();
    let queue = Mutex::new(queue);
    let stop = AtomicBool::new(false);
    let (queue, stop, work) = (&queue, &stop, &work);
    thread::scope(|scope| {
        for _ in 0..PARALLEL {
            let results = results.clone();
            scope.spawn(move || {
                loop {
                    // The lock goes at the end of the statement, thus the work runs with no lock.
                    let next = queue.lock().expect("no thread panics").recv();
                    // The lead ended.
                    let Ok(job) = next else { return };
                    if stop.load(Ordering::Relaxed) {
                        continue;
                    }
                    let result = work(job, stop);
                    results
                        .send(result)
                        .expect("the results live until the threads end");
                }
            });
        }
        drop(results);
        let result = lead(&jobs, &answers);
        stop.store(true, Ordering::Relaxed);
        drop(jobs);
        result
    })
}
