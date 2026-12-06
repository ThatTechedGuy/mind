//! The signatures of the links module: the page of a link target, and a rename that updates
//! the links (PRD L1, L3).

use std::error::Error;
use std::fmt;

use crate::contract::authors::AuthorTag;
use crate::contract::inlines::PageLinkTarget;
use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::vault_file_error::VaultFileError;

/// Finds the page of a link target, and makes the link target of a page.
///
/// `pages` is the list of all pages, from [`IndexedPages::list_indexed_pages`].
///
/// [`IndexedPages::list_indexed_pages`]: crate::contract::vault_index::IndexedPages::list_indexed_pages
pub trait PageLinkResolver {
    /// Returns the page that a `[[...]]` link points to, or `None` when no page has the target.
    ///
    /// A target is a page title, or a vault path without `.md`. A `#heading` part has no effect.
    fn find_linked_page(&self, target: &PageLinkTarget, pages: &[PagePath]) -> Option<PagePath>;

    /// Returns the shortest link target that points to `page` and to no other page.
    fn make_page_link_target(&self, page: &PagePath, pages: &[PagePath]) -> PageLinkTarget;
}

/// The result of a move or a rename that updates the links.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MovedPageTreeEntry {
    new_path: VaultPath,
    pages_with_updated_links: Vec<PagePath>,
}

impl MovedPageTreeEntry {
    /// Makes the result of a move or a rename.
    pub fn new(new_path: VaultPath, pages_with_updated_links: Vec<PagePath>) -> Self {
        Self {
            new_path,
            pages_with_updated_links,
        }
    }

    /// Returns the path of the entry after the move or the rename.
    pub fn new_path(&self) -> &VaultPath {
        &self.new_path
    }

    /// Returns each page that has a changed link.
    pub fn pages_with_updated_links(&self) -> &[PagePath] {
        &self.pages_with_updated_links
    }
}

/// The error for a move or a rename that Mind cannot complete.
#[derive(Debug)]
pub enum PageTreeMoveError {
    /// Mind cannot move the entry, or cannot write a page that has a link.
    VaultFile(VaultFileError),
    /// Mind cannot read the links from `index.db`.
    Index(LocalDatabaseError),
}

impl fmt::Display for PageTreeMoveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VaultFile(_) => formatter.write_str("the vault files of the move did not change"),
            Self::Index(_) => formatter.write_str("the links to the entry are not available"),
        }
    }
}

impl Error for PageTreeMoveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::VaultFile(cause) => Some(cause),
            Self::Index(cause) => Some(cause),
        }
    }
}

impl From<VaultFileError> for PageTreeMoveError {
    fn from(cause: VaultFileError) -> Self {
        Self::VaultFile(cause)
    }
}

impl From<LocalDatabaseError> for PageTreeMoveError {
    fn from(cause: LocalDatabaseError) -> Self {
        Self::Index(cause)
    }
}

/// Moves and renames an entry of the page tree, and updates each link to it and to its child
/// pages.
///
/// An entry is the path that [`PageTreeEntry::vault_path`] returns.
///
/// Each implementation must keep this behaviour:
/// - It changes each link to the entry and no other byte.
/// - It writes each page through the write path, with `author_tag`.
/// - It also moves the rows of the index and the agent changes to the new path.
///
/// [`PageTreeEntry::vault_path`]: crate::contract::vault_tree::PageTreeEntry::vault_path
pub trait LinkedPageTreeEditor {
    /// Gives a new title to an entry and updates the links.
    ///
    /// # Errors
    ///
    /// Returns an error if the entry is not in the vault, if its folder already has the name,
    /// or if the vault or `index.db` fails.
    fn rename_page_tree_entry_and_update_links(
        &mut self,
        entry: &VaultPath,
        new_title: &str,
        author_tag: &AuthorTag,
    ) -> Result<MovedPageTreeEntry, PageTreeMoveError>;

    /// Moves an entry into a folder, to a position among its entries, and updates the links.
    ///
    /// # Errors
    ///
    /// Returns an error if the entry is not in the vault, if the folder already has its name,
    /// or if the vault or `index.db` fails.
    fn move_page_tree_entry_and_update_links(
        &mut self,
        entry: &VaultPath,
        new_parent_folder: &VaultPath,
        new_position: usize,
        author_tag: &AuthorTag,
    ) -> Result<MovedPageTreeEntry, PageTreeMoveError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::local_database_error::LocalDatabase;
    use crate::contract::vault_file_error::VaultFileProblem;

    #[test]
    fn moved_entry_gives_its_new_path_and_the_changed_pages() {
        let changed_page = PagePath::new("Journal.md").unwrap();
        let moved_entry = MovedPageTreeEntry::new(
            VaultPath::new("Projects/Plan v2.md").unwrap(),
            vec![changed_page.clone()],
        );
        assert_eq!(moved_entry.new_path().as_str(), "Projects/Plan v2.md");
        assert_eq!(moved_entry.pages_with_updated_links(), [changed_page]);
    }

    #[test]
    fn move_error_gives_its_cause_as_the_source() {
        let vault_file_error =
            VaultFileError::new(VaultPath::vault_folder(), VaultFileProblem::NotFound);
        let error = PageTreeMoveError::from(vault_file_error);
        assert!(
            error
                .source()
                .unwrap()
                .to_string()
                .contains("not in the vault")
        );

        let cause = std::io::Error::other("the disk is full");
        let error = PageTreeMoveError::from(LocalDatabaseError::new(
            LocalDatabase::Index,
            Box::new(cause),
        ));
        assert_eq!(
            error.to_string(),
            "the links to the entry are not available"
        );
    }
}
