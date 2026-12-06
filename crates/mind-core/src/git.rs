//! The Git auto-commit of the vault with the `git` command (PRD S9).

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Output};

use crate::contract::git_history::{GitCommitResult, GitHistoryError, VaultGitHistory};

/// The folder of the repository in the vault folder.
const GIT_FOLDER_NAME: &str = ".git";

/// The program that the history runs. A Mac app finds it in `/usr/bin`.
const GIT_PROGRAM: &str = "git";

/// The Git settings of each command.
///
/// - The author is Mind. Thus a commit never fails on a Mac with no Git identity, and the log
///   shows which commits are automatic.
/// - Signing is off. A key prompt on a background thread can stop the history.
const GIT_SETTINGS: [&str; 6] = [
    "-c",
    "user.name=Mind",
    "-c",
    "user.email=mind@localhost",
    "-c",
    "commit.gpgsign=false",
];

/// The text of the macOS `git` placeholder when the Command Line Tools are not installed.
const MISSING_DEVELOPER_TOOLS_TEXT: &str = "xcrun: error: invalid active developer path";

/// The exit code of `git diff --quiet` when the files have changes.
const DIFF_HAS_CHANGES_CODE: i32 = 1;

/// Commits the vault folder with the `git` command.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CommandVaultGitHistory {
    vault_folder: PathBuf,
    git_program: PathBuf,
}

impl CommandVaultGitHistory {
    /// Makes the history of the vault in `vault_folder`.
    pub fn new(vault_folder: PathBuf) -> Self {
        Self {
            vault_folder,
            git_program: PathBuf::from(GIT_PROGRAM),
        }
    }

    /// Makes a repository in the vault folder if the folder has no repository.
    ///
    /// The vault folder can be in a different repository. Thus the check looks for the `.git`
    /// folder of the vault, not for a repository above it.
    fn make_repository_if_missing(&self) -> Result<(), GitHistoryError> {
        if self.vault_folder.join(GIT_FOLDER_NAME).exists() {
            return Ok(());
        }
        self.run_git(&["init", "--quiet"])?;
        Ok(())
    }

    /// Returns `true` if the staged files are different from the last commit.
    fn has_staged_changes(&self) -> Result<bool, GitHistoryError> {
        let output = self.start_git(&["diff", "--cached", "--quiet"])?;
        if output.status.success() {
            return Ok(false);
        }
        if output.status.code() == Some(DIFF_HAS_CHANGES_CODE) {
            return Ok(true);
        }
        Err(command_failed(&output))
    }

    /// Runs `git` in the vault folder and returns its output if it succeeds.
    fn run_git(&self, arguments: &[&str]) -> Result<Output, GitHistoryError> {
        let output = self.start_git(arguments)?;
        if !output.status.success() {
            return Err(command_failed(&output));
        }
        Ok(output)
    }

    /// Runs `git` in the vault folder and returns its output, also if it fails.
    fn start_git<Argument: AsRef<OsStr>>(
        &self,
        arguments: &[Argument],
    ) -> Result<Output, GitHistoryError> {
        let output = Command::new(&self.git_program)
            .arg("-C")
            .arg(&self.vault_folder)
            .args(GIT_SETTINGS)
            .args(arguments)
            .output();
        match output {
            Ok(output) => Ok(output),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(GitHistoryError::GitNotInstalled)
            }
            Err(error) => Err(GitHistoryError::CommandFailed {
                command_output: error.to_string(),
            }),
        }
    }
}

impl VaultGitHistory for CommandVaultGitHistory {
    fn commit_vault_changes(
        &mut self,
        commit_message: &str,
    ) -> Result<GitCommitResult, GitHistoryError> {
        self.make_repository_if_missing()?;
        self.run_git(&["add", "--all"])?;
        if !self.has_staged_changes()? {
            return Ok(GitCommitResult::NoChanges);
        }
        // `-m` takes the next argument as the message, also when it starts with `-`.
        // `--no-verify` stops the hooks of the user, because a hook can refuse the commit.
        self.run_git(&["commit", "--quiet", "--no-verify", "-m", commit_message])?;
        Ok(GitCommitResult::Committed)
    }
}

/// Makes the error for a `git` command that failed, with the text that it wrote.
fn command_failed(output: &Output) -> GitHistoryError {
    let mut command_output = String::from_utf8_lossy(&output.stderr).into_owned();
    command_output.push_str(&String::from_utf8_lossy(&output.stdout));
    if command_output.contains(MISSING_DEVELOPER_TOOLS_TEXT) {
        return GitHistoryError::GitNotInstalled;
    }
    GitHistoryError::CommandFailed {
        command_output: command_output.trim().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    /// A vault folder in the system temp folder. The value deletes the folder when it drops.
    struct TestVault {
        folder: PathBuf,
    }

    impl TestVault {
        fn new(test_name: &str) -> Self {
            let folder = std::env::temp_dir()
                .join(format!("mind-core-git-{test_name}-{}", std::process::id()));
            if folder.exists() {
                fs::remove_dir_all(&folder).unwrap();
            }
            fs::create_dir_all(&folder).unwrap();
            Self { folder }
        }

        fn write_page(&self, path: &str, text: &str) {
            let file = self.folder.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
    }

    impl Drop for TestVault {
        fn drop(&mut self) {
            // A folder that stays in the temp folder causes no problem.
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    /// Runs `git` in `folder` and returns its standard output.
    fn read_git(folder: &Path, arguments: &[&str]) -> String {
        let output = Command::new(GIT_PROGRAM)
            .arg("-C")
            .arg(folder)
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn commit_count(folder: &Path) -> usize {
        read_git(folder, &["rev-list", "--count", "HEAD"])
            .trim()
            .parse()
            .unwrap()
    }

    #[test]
    fn first_commit_makes_the_repository() {
        let vault = TestVault::new("first-commit");
        vault.write_page("Plan.md", "# Plan\n");
        let mut history = CommandVaultGitHistory::new(vault.folder.clone());
        assert_eq!(
            history.commit_vault_changes("Save Plan").unwrap(),
            GitCommitResult::Committed
        );
        assert!(vault.folder.join(".git").is_dir());
        assert_eq!(commit_count(&vault.folder), 1);
        assert_eq!(
            read_git(&vault.folder, &["log", "-1", "--format=%an <%ae>%n%s"]),
            "Mind <mind@localhost>\nSave Plan\n"
        );
    }

    #[test]
    fn one_save_operation_gives_one_commit() {
        let vault = TestVault::new("one-save");
        vault.write_page("Plan.md", "# Plan\n");
        let mut history = CommandVaultGitHistory::new(vault.folder.clone());
        history.commit_vault_changes("First save").unwrap();

        // One save operation can change, add, and delete files in different folders.
        vault.write_page("Plan.md", "# Plan\n\nNew text.\n");
        vault.write_page("Plan/Step one.md", "# Step one\n");
        vault.write_page("Plan/_order.yml", "- Step one.md\n");
        vault.write_page("Old.md", "old\n");
        history.commit_vault_changes("Add Old").unwrap();
        fs::remove_file(vault.folder.join("Old.md")).unwrap();
        vault.write_page("Plan.md", "# Plan\n\nOther text.\n");
        assert_eq!(
            history.commit_vault_changes("Second save").unwrap(),
            GitCommitResult::Committed
        );

        assert_eq!(commit_count(&vault.folder), 3);
        assert_eq!(
            read_git(
                &vault.folder,
                &["show", "--name-status", "--format=%s", "HEAD"]
            ),
            "Second save\n\nD\tOld.md\nM\tPlan.md\n"
        );
        assert_eq!(read_git(&vault.folder, &["status", "--porcelain"]), "");
    }

    #[test]
    fn call_with_no_changes_gives_no_commit() {
        let vault = TestVault::new("no-changes");
        vault.write_page("Plan.md", "# Plan\n");
        let mut history = CommandVaultGitHistory::new(vault.folder.clone());
        history.commit_vault_changes("Save").unwrap();
        assert_eq!(
            history.commit_vault_changes("Save again").unwrap(),
            GitCommitResult::NoChanges
        );
        assert_eq!(commit_count(&vault.folder), 1);
    }

    #[test]
    fn empty_vault_gives_no_commit() {
        let vault = TestVault::new("empty-vault");
        let mut history = CommandVaultGitHistory::new(vault.folder.clone());
        assert_eq!(
            history.commit_vault_changes("Save").unwrap(),
            GitCommitResult::NoChanges
        );
    }

    #[test]
    fn message_that_starts_with_a_dash_is_the_commit_message() {
        let vault = TestVault::new("dash-message");
        vault.write_page("Plan.md", "# Plan\n");
        let mut history = CommandVaultGitHistory::new(vault.folder.clone());
        history.commit_vault_changes("--amend").unwrap();
        assert_eq!(
            read_git(&vault.folder, &["log", "-1", "--format=%s"]),
            "--amend\n"
        );
    }

    #[test]
    fn missing_git_program_gives_git_not_installed() {
        let vault = TestVault::new("missing-git");
        let mut history = CommandVaultGitHistory {
            vault_folder: vault.folder.clone(),
            git_program: vault.folder.join("no-git-here"),
        };
        assert_eq!(
            history.commit_vault_changes("Save"),
            Err(GitHistoryError::GitNotInstalled)
        );
    }

    #[test]
    fn failed_command_gives_its_output() {
        let vault = TestVault::new("failed-command");
        let mut history = CommandVaultGitHistory::new(vault.folder.join("not-a-folder"));
        let error = history.commit_vault_changes("Save").unwrap_err();
        let GitHistoryError::CommandFailed { command_output } = error else {
            panic!("expected a failed command, got {error:?}");
        };
        assert!(!command_output.is_empty());
    }
}
