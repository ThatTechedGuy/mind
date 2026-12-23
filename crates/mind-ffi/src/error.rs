//! What: This file is responsible for the error that Swift throws.
//! Why: the app shows a failed call to the user, and it stops at a database of a newer version.
//! How: `MindError` is a Swift enum. All the errors of `mind-core` other than the newer version have
//! only a message, because the app does the same with each of them: it shows the message.

use boltffi::*;

/// An error of the store. Swift throws it.
#[error]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MindError {
    /// The call failed, such as on a full disk. The message tells why.
    Database {
        /// The error and its causes.
        message: String,
    },
    /// A newer version of Mind made this database. This version must not write to it.
    NewerSchema {
        /// The schema version in the file.
        found: u32,
        /// The newest schema version that this build knows.
        known: u32,
    },
}

impl From<mind_core::Error> for MindError {
    fn from(error: mind_core::Error) -> Self {
        match error {
            mind_core::Error::NewerSchema { found, known } => Self::NewerSchema { found, known },
            error => Self::Database {
                message: mind_core::full_message(&error),
            },
        }
    }
}
