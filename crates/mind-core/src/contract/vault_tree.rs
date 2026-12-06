//! The signatures of the vault module: the page tree, the favorites, the theme setting, and
//! the attachments (PRD S1, S4, N1, N3, P1).

use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::vault_file_error::VaultFileError;

/// One entry of the page tree: a page or a database.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PageTreeEntry {
    /// A page file.
    Page {
        /// The path of the page file.
        page: PagePath,
        /// `true` if the folder of the child pages has one entry or more.
        has_child_pages: bool,
    },
    /// A database: a folder with a `_db.yml` file. Each page in the folder is one row.
    Database {
        /// The path of the database folder.
        folder: VaultPath,
    },
}

impl PageTreeEntry {
    /// Returns the path of the entry: the page file, or the database folder.
    pub fn vault_path(&self) -> &VaultPath {
        match self {
            Self::Page { page, .. } => page.as_vault_path(),
            Self::Database { folder } => folder,
        }
    }

    /// Returns the name that the sidebar shows: the page title, or the name of the folder.
    pub fn title(&self) -> &str {
        match self {
            Self::Page { page, .. } => page.title(),
            Self::Database { folder } => folder.last_name().unwrap_or_default(),
        }
    }
}

/// The theme that the user selects (PRD P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemeSetting {
    /// The light theme.
    Light,
    /// The dark theme.
    Dark,
    /// The theme of the operating system.
    #[default]
    System,
}

/// Reads the page tree of the vault.
pub trait PageTreeReader {
    /// Returns the entries of one folder, in the order of the sidebar.
    ///
    /// The names of `_order.yml` come first, in their order. Each other name comes after them,
    /// in A–Z order. The list has no `_assets` folder, no `.mind` folder, and no file that is
    /// not a page.
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot read the folder.
    fn list_page_tree_entries(
        &self,
        folder: &VaultPath,
    ) -> Result<Vec<PageTreeEntry>, VaultFileError>;
}

/// Changes the page tree of the vault.
///
/// An entry is the path that [`PageTreeEntry::vault_path`] returns. A page moves together with
/// the folder of its child pages. A database moves as one folder.
///
/// Each implementation must keep this behaviour:
/// - It changes `_order.yml` through the write path ([`VaultWriter`]).
/// - It does not change the links to a page. The links module does that.
///
/// [`VaultWriter`]: crate::contract::vault_writes::VaultWriter
pub trait PageTreeEditor {
    /// Moves an entry into a folder, to a position among the entries of that folder.
    ///
    /// The first position is 0. Use the folder of the entry to change only its position.
    /// Returns the new path of the entry.
    ///
    /// # Errors
    ///
    /// Returns an error if the entry is not in the vault, if the folder already has its name,
    /// or if the folder is in the entry.
    fn move_page_tree_entry(
        &mut self,
        entry: &VaultPath,
        new_parent_folder: &VaultPath,
        new_position: usize,
    ) -> Result<VaultPath, VaultFileError>;

    /// Gives a new title to an entry. Returns the new path of the entry.
    ///
    /// # Errors
    ///
    /// Returns an error if the entry is not in the vault, or if its folder already has the name.
    fn rename_page_tree_entry(
        &mut self,
        entry: &VaultPath,
        new_title: &str,
    ) -> Result<VaultPath, VaultFileError>;

    /// Moves an entry and its child pages to the Trash of macOS.
    ///
    /// The iPhone has no system trash. On the iPhone, the function deletes the files, and sync
    /// moves them to the Trash of the Mac.
    ///
    /// # Errors
    ///
    /// Returns an error if the entry is not in the vault.
    fn move_page_tree_entry_to_trash(&mut self, entry: &VaultPath) -> Result<(), VaultFileError>;
}

/// Reads and writes the favorites and the settings in the `.mind` folder. Sync moves them.
pub trait VaultSettings {
    /// Returns the favorites, in the order of the sidebar.
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot read the file of the favorites.
    fn read_favorites(&self) -> Result<Vec<VaultPath>, VaultFileError>;

    /// Puts a new list in the place of the favorites.
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot write the file of the favorites.
    fn write_favorites(&mut self, favorites: &[VaultPath]) -> Result<(), VaultFileError>;

    /// Returns the theme setting. A vault with no setting has [`ThemeSetting::System`].
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot read the settings file.
    fn read_theme_setting(&self) -> Result<ThemeSetting, VaultFileError>;

    /// Puts a new value in the place of the theme setting.
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot write the settings file.
    fn write_theme_setting(&mut self, theme_setting: ThemeSetting) -> Result<(), VaultFileError>;
}

/// Adds attachments to the `_assets` folder.
pub trait AttachmentStore {
    /// Writes an attachment and returns its path, for example `_assets/<hash>.png`.
    ///
    /// The content gives the file name. Thus the same content gives the same path, and the
    /// function writes it only one time. `file_extension` has no dot, for example `png`.
    ///
    /// # Errors
    ///
    /// Returns an error if Mind cannot write the file.
    fn add_attachment(
        &mut self,
        content: &[u8],
        file_extension: &str,
    ) -> Result<VaultPath, VaultFileError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_gives_its_path_and_its_title() {
        let page = PageTreeEntry::Page {
            page: PagePath::new("Projects/Plan.md").unwrap(),
            has_child_pages: false,
        };
        assert_eq!(page.vault_path().as_str(), "Projects/Plan.md");
        assert_eq!(page.title(), "Plan");

        let database = PageTreeEntry::Database {
            folder: VaultPath::new("Projects/Tasks").unwrap(),
        };
        assert_eq!(database.vault_path().as_str(), "Projects/Tasks");
        assert_eq!(database.title(), "Tasks");
    }

    #[test]
    fn system_is_the_theme_of_a_vault_with_no_setting() {
        assert_eq!(ThemeSetting::default(), ThemeSetting::System);
    }
}
