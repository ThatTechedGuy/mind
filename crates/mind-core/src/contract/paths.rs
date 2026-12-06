//! The paths of the files and the folders in a vault.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

/// The end of the file name of each page.
const PAGE_FILE_ENDING: &str = ".md";

/// The path of a file or a folder, relative to the vault folder.
///
/// The names in the path have `/` between them on each device.
/// No name is empty, `.`, or `..`. Thus the path cannot point out of the vault.
/// The empty path is the vault folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct VaultPath(String);

impl VaultPath {
    /// Makes the path of the vault folder.
    pub fn vault_folder() -> Self {
        Self(String::new())
    }

    /// Makes a path from text that has `/` between the names.
    ///
    /// # Errors
    ///
    /// Returns an error if a name is empty, `.`, or `..`.
    pub fn new(path: &str) -> Result<Self, InvalidVaultPath> {
        if path.is_empty() {
            return Ok(Self::vault_folder());
        }
        for name in path.split('/') {
            let problem = match name {
                "" => VaultPathProblem::EmptyName,
                "." | ".." => VaultPathProblem::DotName,
                _ => continue,
            };
            return Err(InvalidVaultPath::new(path, problem));
        }
        Ok(Self(path.to_owned()))
    }

    /// Returns the path as text with `/` between the names.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the path is the vault folder.
    pub fn is_vault_folder(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the last name of the path, or `None` for the vault folder.
    pub fn last_name(&self) -> Option<&str> {
        self.0.rsplit('/').next().filter(|name| !name.is_empty())
    }

    /// Returns the folder that contains this file or folder, or `None` for the vault folder.
    pub fn parent_folder(&self) -> Option<Self> {
        if self.is_vault_folder() {
            return None;
        }
        let parent = match self.0.rsplit_once('/') {
            Some((parent, _last_name)) => parent,
            None => "",
        };
        Some(Self(parent.to_owned()))
    }

    /// Returns the path of `relative_path` below this folder.
    ///
    /// # Errors
    ///
    /// Returns an error if a name in `relative_path` is empty, `.`, or `..`.
    pub fn join(&self, relative_path: &str) -> Result<Self, InvalidVaultPath> {
        let below = Self::new(relative_path)?;
        if self.is_vault_folder() {
            return Ok(below);
        }
        if below.is_vault_folder() {
            return Ok(self.clone());
        }
        Ok(Self(format!("{}/{}", self.0, below.0)))
    }

    /// Returns the path on the file system of this device.
    pub fn to_file_system_path(&self, vault_folder: &Path) -> PathBuf {
        let mut path = vault_folder.to_path_buf();
        if !self.is_vault_folder() {
            path.extend(self.0.split('/'));
        }
        path
    }
}

impl fmt::Display for VaultPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The path of the `.md` file of a page, relative to the vault folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PagePath(VaultPath);

impl PagePath {
    /// Makes a page path from text that has `/` between the names.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a vault path, or if the last name is not
    /// a title with `.md` after it.
    pub fn new(path: &str) -> Result<Self, InvalidVaultPath> {
        Self::try_from(VaultPath::new(path)?)
    }

    /// Returns the path as text with `/` between the names.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Returns the path as the path of a file in the vault.
    pub fn as_vault_path(&self) -> &VaultPath {
        &self.0
    }

    /// Returns the title of the page: the file name without `.md`.
    pub fn title(&self) -> &str {
        self.0
            .last_name()
            .and_then(|name| name.strip_suffix(PAGE_FILE_ENDING))
            .expect("the constructor makes sure that the file name ends in `.md`")
    }

    /// Returns the folder that contains the page file.
    pub fn parent_folder(&self) -> VaultPath {
        self.0
            .parent_folder()
            .expect("the constructor makes sure that the path has a file name")
    }

    /// Returns the folder of the child pages: the path of the page without `.md`.
    ///
    /// The folder is on disk only when the page has child pages.
    pub fn child_folder(&self) -> VaultPath {
        let path = self
            .as_str()
            .strip_suffix(PAGE_FILE_ENDING)
            .expect("the constructor makes sure that the file name ends in `.md`");
        VaultPath(path.to_owned())
    }
}

impl TryFrom<VaultPath> for PagePath {
    type Error = InvalidVaultPath;

    fn try_from(path: VaultPath) -> Result<Self, Self::Error> {
        let title = path
            .last_name()
            .and_then(|name| name.strip_suffix(PAGE_FILE_ENDING));
        match title {
            Some(title) if !title.is_empty() => Ok(Self(path)),
            _ => Err(InvalidVaultPath::new(
                path.as_str(),
                VaultPathProblem::NotAPageFile,
            )),
        }
    }
}

impl From<PagePath> for VaultPath {
    fn from(page: PagePath) -> Self {
        page.0
    }
}

impl fmt::Display for PagePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// The reason why text is not a path in the vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VaultPathProblem {
    /// A name in the path is empty. A path that starts or ends with `/` has an empty name.
    EmptyName,
    /// A name in the path is `.` or `..`.
    DotName,
    /// The last name is not a title with `.md` after it.
    NotAPageFile,
}

/// The error for text that is not a path in the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidVaultPath {
    path: String,
    problem: VaultPathProblem,
}

impl InvalidVaultPath {
    fn new(path: &str, problem: VaultPathProblem) -> Self {
        Self {
            path: path.to_owned(),
            problem,
        }
    }

    /// Returns the text that is not a path in the vault.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the reason.
    pub fn problem(&self) -> VaultPathProblem {
        self.problem
    }
}

impl fmt::Display for InvalidVaultPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let problem = match self.problem {
            VaultPathProblem::EmptyName => "has an empty name",
            VaultPathProblem::DotName => "has the name `.` or `..`",
            VaultPathProblem::NotAPageFile => "is not the path of a `.md` file",
        };
        write!(formatter, "the vault path `{}` {problem}", self.path)
    }
}

impl Error for InvalidVaultPath {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_path_refuses_names_that_point_out_of_the_vault() {
        let problems = [
            ("../Secrets.md", VaultPathProblem::DotName),
            ("Notes/../../Secrets.md", VaultPathProblem::DotName),
            ("Notes/./Page.md", VaultPathProblem::DotName),
            ("/etc/passwd", VaultPathProblem::EmptyName),
            ("Notes//Page.md", VaultPathProblem::EmptyName),
            ("Notes/", VaultPathProblem::EmptyName),
        ];
        for (path, problem) in problems {
            let error = VaultPath::new(path).unwrap_err();
            assert_eq!(error.problem(), problem, "{path}");
            assert_eq!(error.path(), path);
        }
    }

    #[test]
    fn vault_path_accepts_names_that_start_with_a_dot() {
        let path = VaultPath::new(".mind/favorites.yml").unwrap();
        assert_eq!(path.last_name(), Some("favorites.yml"));
        assert!(VaultPath::new("Notes/..hidden").is_ok());
    }

    #[test]
    fn vault_folder_is_the_empty_path() {
        let vault_folder = VaultPath::new("").unwrap();
        assert!(vault_folder.is_vault_folder());
        assert_eq!(vault_folder, VaultPath::vault_folder());
        assert_eq!(vault_folder.last_name(), None);
        assert_eq!(vault_folder.parent_folder(), None);
    }

    #[test]
    fn parent_folder_removes_the_last_name() {
        let file = VaultPath::new("Projects/Mind/_order.yml").unwrap();
        let folder = file.parent_folder().unwrap();
        assert_eq!(folder.as_str(), "Projects/Mind");
        let top_level = VaultPath::new("Projects").unwrap();
        assert_eq!(top_level.parent_folder(), Some(VaultPath::vault_folder()));
    }

    #[test]
    fn join_adds_names_below_a_folder() {
        let folder = VaultPath::new("Projects").unwrap();
        assert_eq!(
            folder.join("Mind/Plan.md").unwrap().as_str(),
            "Projects/Mind/Plan.md"
        );
        assert_eq!(
            VaultPath::vault_folder().join("Plan.md").unwrap().as_str(),
            "Plan.md"
        );
        assert_eq!(folder.join("").unwrap(), folder);
        assert!(folder.join("../Plan.md").is_err());
    }

    #[test]
    fn file_system_path_starts_at_the_vault_folder() {
        let path = VaultPath::new("Projects/Plan.md").unwrap();
        assert_eq!(
            path.to_file_system_path(Path::new("/vault")),
            Path::new("/vault").join("Projects").join("Plan.md")
        );
        assert_eq!(
            VaultPath::vault_folder().to_file_system_path(Path::new("/vault")),
            Path::new("/vault")
        );
    }

    #[test]
    fn page_path_gives_the_title_and_the_two_folders() {
        let page = PagePath::new("Projects/Mind v1.0.md").unwrap();
        assert_eq!(page.title(), "Mind v1.0");
        assert_eq!(page.parent_folder().as_str(), "Projects");
        assert_eq!(page.child_folder().as_str(), "Projects/Mind v1.0");

        let top_level = PagePath::new("Journal.md").unwrap();
        assert!(top_level.parent_folder().is_vault_folder());
        assert_eq!(top_level.child_folder().as_str(), "Journal");
    }

    #[test]
    fn page_path_refuses_a_path_that_is_not_a_page_file() {
        for path in ["", "Projects", "Tasks/_db.yml", ".md", "Projects/.md"] {
            let error = PagePath::new(path).unwrap_err();
            assert_eq!(error.problem(), VaultPathProblem::NotAPageFile, "{path}");
        }
        assert_eq!(
            PagePath::new("../Page.md").unwrap_err().problem(),
            VaultPathProblem::DotName
        );
    }

    #[test]
    fn error_message_names_the_path_and_the_problem() {
        let error = VaultPath::new("a//b").unwrap_err();
        assert_eq!(error.to_string(), "the vault path `a//b` has an empty name");
    }
}
