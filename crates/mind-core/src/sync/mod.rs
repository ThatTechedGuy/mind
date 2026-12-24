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
//! other. `log` keeps the changes of all the devices as a numbered list of such objects, runs the send and
//! the receive, and merges the changes that two devices made to the same data. Each picture goes as
//! objects of its own, before the entry that has its row, and a full copy of the notes lets a new device join
//! with no read of the whole log. `order` puts each page after its parent. `conflicts` keeps the list of
//! the changes that met. `error` has each failure that the user can see.
//!
//! `code` is the setup code, the one text that a second device needs. `setup` checks the storage and the
//! code before sync goes on, and `run` keeps the rounds going on a thread of their own, with the state for
//! the icon.

mod code;
mod conflicts;
mod crypto;
mod error;
mod log;
mod marks;
mod order;
#[cfg(test)]
mod random_tests;
mod remote;
mod rows;
mod run;
mod service;
mod setup;
mod tables;
#[cfg(any(test, feature = "test-server"))]
pub mod test_server;
#[cfg(test)]
mod tests;

pub use code::SetupCode;
pub use conflicts::{Conflict, Met};
pub use crypto::Key;
pub use error::SyncError;
pub use log::{Round, Syncer};
pub(crate) use marks::refresh;
pub use remote::Storage;
pub use run::{SyncLoop, SyncState};
pub use service::SyncService;
