//! The error for a failure of `state.db` or of `index.db`.

use std::error::Error;
use std::fmt;

/// One of the two database files in the app support folder of a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocalDatabase {
    /// `state.db`.
    State,
    /// `index.db`.
    Index,
}

impl LocalDatabase {
    /// Returns the name of the database file.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::State => "state.db",
            Self::Index => "index.db",
        }
    }
}

/// The error for a read operation or a write operation that failed in a local database.
#[derive(Debug)]
pub struct LocalDatabaseError {
    database: LocalDatabase,
    cause: Box<dyn Error + Send + Sync>,
}

impl LocalDatabaseError {
    /// Makes an error from the error of the database library.
    pub fn new(database: LocalDatabase, cause: Box<dyn Error + Send + Sync>) -> Self {
        Self { database, cause }
    }

    /// Returns the database that failed.
    pub fn database(&self) -> LocalDatabase {
        self.database
    }
}

impl fmt::Display for LocalDatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a read or write operation failed in {}",
            self.database.file_name()
        )
    }
}

impl Error for LocalDatabaseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn error_names_the_database_and_gives_its_cause_one_time() {
        let cause = io::Error::other("the disk is full");
        let error = LocalDatabaseError::new(LocalDatabase::Index, Box::new(cause));
        assert_eq!(error.database(), LocalDatabase::Index);
        assert_eq!(
            error.to_string(),
            "a read or write operation failed in index.db"
        );
        assert_eq!(error.source().unwrap().to_string(), "the disk is full");
    }
}
