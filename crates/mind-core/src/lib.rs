//! What: the notes of Mind and their storage.
//! Why: the Mac app, and later the iPhone app and the command line, use the same notes code. It has
//! no UI code, thus each app can use it, and the compiler stops UI code from coming in.
//! How: `Store` owns the database on its own thread. `notes` and `people` are the API that the
//! apps call. Each call returns a future at once, thus a UI thread never waits for the disk.

mod error;
pub mod notes;
mod page;
pub mod people;
mod person;
mod search;
mod store;

pub use error::{Error, Result};
pub use page::{Page, PageId, PageStats};
pub use person::{Person, PersonId};
pub use search::{
    DateField, DateRange, Direction, PageBatch, PageCursor, PageOrder, PageQuery, PageRow,
};
pub use store::Store;
