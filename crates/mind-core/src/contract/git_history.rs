//! The signatures of the Git module: the auto-commit of the vault on the Mac (PRD S9).

use std::error::Error;
use std::fmt;

/// The result of an auto-commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GitCommitResult {
    /// The vault has one new commit.
    Committed,
    /// The vault has no change after the last commit. Thus there is no new commit.
    NoChanges,
}

/// The error for an auto-commit that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHistoryError {
    /// The Mac has no `git` command.
    GitNotInstalled,
    /// The `git` command failed.
    CommandFailed {
        /// The text that the command wrote.
        command_output: String,
    },
}

impl fmt::Display for GitHistoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GitNotInstalled => formatter.write_str("the `git` command is not installed"),
            Self::CommandFailed { command_output } => {
                write!(formatter, "the `git` command failed: {command_output}")
            }
        }
    }
}

impl Error for GitHistoryError {}

/// Commits the changes of the vault with the `git` command.
///
/// Each implementation must keep this behaviour:
/// - One call gives a maximum of one commit.
/// - If the vault folder has no repository, the first call makes one.
pub trait VaultGitHistory {
    /// Commits each change of the vault folder. Call it off the UI thread, after a save
    /// operation.
    ///
    /// # Errors
    ///
    /// Returns an error if the Mac has no `git` command, or if the command fails.
    fn commit_vault_changes(
        &mut self,
        commit_message: &str,
    ) -> Result<GitCommitResult, GitHistoryError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_message_gives_the_output_of_the_command() {
        let error = GitHistoryError::CommandFailed {
            command_output: String::from("fatal: unable to write the index"),
        };
        assert_eq!(
            error.to_string(),
            "the `git` command failed: fatal: unable to write the index"
        );
    }
}
