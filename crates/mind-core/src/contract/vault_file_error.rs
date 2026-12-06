//! The error for a file or a folder of the vault that Mind cannot read or change.

use std::error::Error;
use std::fmt;

use crate::contract::paths::VaultPath;

/// The reason why Mind cannot read or change a file or a folder of the vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VaultFileProblem {
    /// The vault has no file and no folder at the path.
    NotFound,
    /// The vault already has a file or a folder at the path.
    NameInUse,
    /// A different writer changed the file after the caller read it.
    ChangedByOtherWriter,
    /// The file system gave an error.
    FileSystemFailed,
}

/// The error for a file or a folder of the vault that Mind cannot read or change.
#[derive(Debug)]
pub struct VaultFileError {
    path: VaultPath,
    problem: VaultFileProblem,
    cause: Option<Box<dyn Error + Send + Sync>>,
}

impl VaultFileError {
    /// Makes an error with no cause from the file system.
    pub fn new(path: VaultPath, problem: VaultFileProblem) -> Self {
        Self {
            path,
            problem,
            cause: None,
        }
    }

    /// Makes an error from an error of the file system.
    pub fn from_file_system_error(path: VaultPath, cause: Box<dyn Error + Send + Sync>) -> Self {
        Self {
            path,
            problem: VaultFileProblem::FileSystemFailed,
            cause: Some(cause),
        }
    }

    /// Returns the path of the file or the folder.
    pub fn path(&self) -> &VaultPath {
        &self.path
    }

    /// Returns the reason.
    pub fn problem(&self) -> VaultFileProblem {
        self.problem
    }
}

impl fmt::Display for VaultFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let problem = match self.problem {
            VaultFileProblem::NotFound => "is not in the vault",
            VaultFileProblem::NameInUse => "is already in the vault",
            VaultFileProblem::ChangedByOtherWriter => "has a change from a different writer",
            VaultFileProblem::FileSystemFailed => "gave a file system error",
        };
        write!(formatter, "the vault path `{}` {problem}", self.path)
    }
}

impl Error for VaultFileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let cause = self.cause.as_deref()?;
        Some(cause)
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn error_names_the_path_and_the_problem() {
        let path = VaultPath::new("Projects/Plan.md").unwrap();
        let error = VaultFileError::new(path.clone(), VaultFileProblem::NameInUse);
        assert_eq!(error.path(), &path);
        assert_eq!(error.problem(), VaultFileProblem::NameInUse);
        assert_eq!(
            error.to_string(),
            "the vault path `Projects/Plan.md` is already in the vault"
        );
        assert!(error.source().is_none());
    }

    #[test]
    fn file_system_error_is_the_source() {
        let cause = io::Error::other("permission denied");
        let error =
            VaultFileError::from_file_system_error(VaultPath::vault_folder(), Box::new(cause));
        assert_eq!(error.problem(), VaultFileProblem::FileSystemFailed);
        assert_eq!(error.source().unwrap().to_string(), "permission denied");
    }
}
