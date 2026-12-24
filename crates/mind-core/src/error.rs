//! What: This file is responsible for the one error type of `mind-core`. It also gives the full
//! text of an error to the apps.
//! Why: the apps match on one type and show one message, whatever part of the database failed.
//! How: one variant for each kind of failure that a user can see. The database error is boxed,
//! thus only the private `database` module and the repositories know the SQLite library.
//! `full_message` joins an error and its causes, thus each app shows the same text.

use std::io;

use crate::SyncError;

/// A result with the error of `mind-core`.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error of the database or of a service.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// SQLite failed: for example, the file is not a database, or the disk is full.
    #[error("the database failed")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// The folder of the database could not be made, or the database thread could not start.
    #[error("the system did not let the store start")]
    Io(#[from] io::Error),

    /// A newer version of Mind changed the database. This version must not write to it.
    #[error(
        "a newer version of Mind made this database (schema {found}; this version knows {known})"
    )]
    NewerSchema {
        /// The schema version in the file.
        found: u32,
        /// The newest schema version that this build knows.
        known: u32,
    },

    /// A file is larger than the limit of Mind.
    #[error("the file is larger than {} MB", limit / (1024 * 1024))]
    TooLarge {
        /// The size of the file, in bytes.
        size: usize,
        /// The largest size that Mind keeps, in bytes.
        limit: usize,
    },

    /// A file is not a PNG, a JPEG, a GIF, or a WebP picture, or its header is damaged.
    #[error("the file is not a PNG, JPEG, GIF, or WebP picture")]
    NotAPicture,

    /// A picture names a file that Mind does not have.
    #[error("Mind has no file with this address")]
    NoSuchFile,

    /// The icon of a page is not one emoji.
    #[error("an icon is one emoji")]
    NotAnIcon,

    /// A move would put a page inside itself.
    #[error("a page cannot go inside itself")]
    InsideItself,

    /// The user lets assistants only read.
    #[error("assistants can only read: the user can change this in Mind, in Settings → Assistants")]
    AssistantsOnlyRead,

    /// The user must say yes to each change of an assistant, and did not do so for this one.
    #[error("the user must allow this change in Mind first")]
    NotAllowedYet,

    /// The change is not inside the pages in which the user lets assistants write.
    #[error("assistants cannot write here: the user picked other pages in Settings → Assistants")]
    OutsideAllowedPages,

    /// Another program or the user changed the same thing after the caller read it.
    #[error(
        "another program changed the notes at the same time. Read them again, and then try again"
    )]
    Changed,

    /// The page changed after the change of an assistant, at the same place or in its blocks. Undo is not certain what
    /// goes, thus it changes nothing.
    #[error(
        "the page changed after this change. Nothing was taken back. The page history can have an \
         older version, and Restore there also takes back the later changes"
    )]
    PageChanged,

    /// Only the user can do this, such as to delete a page for ever.
    #[error("only the user can do this, in Mind")]
    OnlyTheUser,

    /// The app has no setting with this name.
    #[error("Mind has no setting with this name")]
    NoSuchSetting,

    /// The setting does not take this value.
    #[error("the setting takes only one of: {}", choices.lines().collect::<Vec<_>>().join(", "))]
    NotAChoice {
        /// The allowed values, each on its line.
        choices: String,
    },

    /// The sync failed. The notes on this device stay as they are.
    #[error(transparent)]
    Sync(#[from] SyncError),

    /// The database thread stopped, thus it cannot do the job.
    #[error("the store thread stopped")]
    DatabaseStopped,
}

/// The message of `error` with the messages of all its causes, each after a colon, such as
/// "the database failed: disk I/O error". The apps show it under an alert.
pub fn full_message(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        message += &format!(": {next}");
        cause = next.source();
    }
    message
}
