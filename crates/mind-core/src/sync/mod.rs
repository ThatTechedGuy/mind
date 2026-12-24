//! What: This file is responsible for sync between the devices of the user. It marks the rows that this
//! device did not send yet, gives the rows to send and the rows to write, and keeps encrypted objects in
//! the storage of the user.
//! Why: each device keeps all of its notes and works offline. Sync must know which rows changed since the
//! devices last agreed, whatever program changed them, and their agreed versions for a merge. The storage
//! is the user's own S3 bucket. The company that runs it must not read the notes, or change them unseen.
//! How: `tables` lists what syncs. `marks` keeps triggers in the file while sync is on. `rows` reads and
//! writes the marked rows for the send and the receive. `service` turns sync on and off for the apps.
//! `crypto` seals each object before it leaves the device. `remote` puts sealed objects in the bucket and
//! gets them back. An object is made one time and never changes, thus two devices cannot write over each
//! other. `error` has each failure that the user can see.

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "step 3 of sync seals the entries")
)]
mod crypto;
mod error;
mod marks;
#[cfg(test)]
mod random_tests;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "step 3 of sync sends and gets the entries")
)]
mod remote;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "step 3 of sync sends and gets the rows")
)]
mod rows;
mod service;
mod tables;
#[cfg(test)]
mod test_server;
#[cfg(test)]
mod tests;

pub use error::SyncError;
pub(crate) use marks::refresh;
pub use service::SyncService;
