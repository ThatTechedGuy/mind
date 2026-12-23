//! What: This file is responsible for the API of `mind-core` and `mind-editor` for the iPhone
//! app. The API has the notes, their tree, their search, and the editor of an open note.
//! Why: the iPhone app draws its own UI in SwiftUI, and gets the same notes, rules, and
//! database as the Mac app. BoltFFI makes the Swift code from this crate.
//! How: one file for each job. `store` opens the database and has the calls on one note,
//! `library` has the sidebar and the Trash, `search` finds notes, `visits` goes back and forward,
//! and `editor` holds the text of an open note. The records copy the values of the core into types
//! with public fields, because a Swift struct needs them. The futures of `mind-core` need no async
//! runtime, thus the methods only await them. Each time is a `Date` in Swift, and each id a `UUID`.

mod editor;
mod error;
mod library;
mod note;
mod search;
mod store;
mod visits;

use std::sync::{Mutex, MutexGuard};

pub use editor::*;
pub use error::MindError;
pub use library::SidebarRow;
pub use note::{Note, NoteStats, Picture};
pub use search::{DateFilter, NoteRow, RecencyGroup, Search, SearchOrder, SearchQuery, TextRange};
pub use store::Store;
pub use visits::{Place, Visits};

boltffi::scaffolding!();

/// The value in `mutex`. A panic in another call does not make the notes unusable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}
