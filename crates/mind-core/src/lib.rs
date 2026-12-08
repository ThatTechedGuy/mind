//! What: the notes of Mind and their storage.
//! Why: the Mac app, and later the iPhone app and the command line, use the same notes code. It has
//! no UI code, thus each app can use it, and the compiler stops UI code from coming in.
//! How: `Store` owns the database on its own thread. `notes` is the API that the apps call. Each
//! call returns a future at once, thus a UI thread never waits for the disk.

mod error;
pub mod notes;
mod page;
mod store;

pub use error::{Error, Result};
pub use page::{Page, PageId, PageStats};
pub use store::Store;
