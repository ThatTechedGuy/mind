//! What: This file is responsible for the sync of the notes between the devices of the user. It holds the
//! encryption and the client of the storage now, and nothing in the apps uses them yet.
//! Why: the storage is the user's own S3 bucket. The company that runs it must not read the notes, and
//! must not change them unseen.
//! How: `crypto` seals each object before it leaves the device. `remote` puts sealed objects in the bucket
//! and gets them back. An object is made one time and never changes, thus two devices cannot write over
//! each other. `error` has each failure that the user can see.

// Step 3 of Slice 11 sends the first entries. Then the compiler asks to remove this line.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "the next steps of the sync use it")
)]

mod crypto;
mod error;
mod remote;
#[cfg(test)]
mod test_server;

pub use error::SyncError;
