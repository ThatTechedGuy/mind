//! The index of the vault in `index.db`: full-text search, links, backlinks, and page
//! properties (PRD S6).
//!
//! [`writer::IndexWriter`] keeps `index.db` the same as the vault. [`reader::IndexReader`]
//! searches it. The two types use different connections in WAL mode. Thus a search does not
//! wait for a long write, for example a full rebuild.

mod page_rows;
pub mod reader;
#[cfg(test)]
mod test_page_readers;
mod vault_files;
pub mod writer;

use crate::contract::local_database_error::{LocalDatabase, LocalDatabaseError};

/// Returns the error of `index.db` for an error of SQLite or of the file system.
fn index_database_error(
    cause: impl Into<Box<dyn std::error::Error + Send + Sync>>,
) -> LocalDatabaseError {
    LocalDatabaseError::new(LocalDatabase::Index, cause.into())
}
