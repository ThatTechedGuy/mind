//! What: This file is responsible for sync between the devices of the user. It marks the rows that this
//! device did not send yet, and gives the rows to send and the rows to write.
//! Why: each device keeps all of its notes and works offline. Sync must know which rows changed since the
//! devices last agreed, whatever program changed them, and their agreed versions for a merge.
//! How: `tables` lists what syncs. `marks` keeps triggers in the file while sync is on. `rows` reads and
//! writes the marked rows for the send and the receive. `service` turns sync on and off for the apps.

mod marks;
#[cfg(test)]
mod random_tests;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "step 3 of sync sends and gets the rows")
)]
mod rows;
mod service;
mod tables;
#[cfg(test)]
mod tests;

pub(crate) use marks::refresh;
pub use service::SyncService;
