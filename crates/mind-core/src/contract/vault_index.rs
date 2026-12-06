//! The signatures of the index module: build `index.db`, full-text search, and backlinks
//! (PRD S6, N2, L2).

use std::ops::Range;

use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::paths::PagePath;
use crate::contract::timestamp::Timestamp;

/// One page that a full-text search found.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageTextMatch {
    page: PagePath,
    snippet: String,
    matched_byte_ranges: Vec<Range<usize>>,
}

impl PageTextMatch {
    /// Makes a match. Each range is a range of `snippet`, in UTF-8 bytes.
    pub fn new(page: PagePath, snippet: String, matched_byte_ranges: Vec<Range<usize>>) -> Self {
        Self {
            page,
            snippet,
            matched_byte_ranges,
        }
    }

    /// Returns the page that has the words.
    pub fn page(&self) -> &PagePath {
        &self.page
    }

    /// Returns a short part of the page text around the first match.
    pub fn snippet(&self) -> &str {
        &self.snippet
    }

    /// Returns the ranges of the snippet that the search words match.
    pub fn matched_byte_ranges(&self) -> &[Range<usize>] {
        &self.matched_byte_ranges
    }
}

/// One link to a page, from a different page.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Backlink {
    source_page: PagePath,
    link_context: String,
}

impl Backlink {
    /// Makes a backlink.
    pub fn new(source_page: PagePath, link_context: String) -> Self {
        Self {
            source_page,
            link_context,
        }
    }

    /// Returns the page that has the link.
    pub fn source_page(&self) -> &PagePath {
        &self.source_page
    }

    /// Returns the text of the block that has the link, without Markdown syntax.
    pub fn link_context(&self) -> &str {
        &self.link_context
    }
}

/// Keeps `index.db` the same as the vault. Do this work off the UI thread.
pub trait VaultIndexWriter {
    /// Puts one page in the index, in the place of its old rows.
    ///
    /// `file_modified` is the modification time of the page file.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails.
    fn index_page(
        &mut self,
        page: &PagePath,
        page_text: &str,
        file_modified: Timestamp,
    ) -> Result<(), LocalDatabaseError>;

    /// Removes one page from the index, after a deletion, a move, or a rename.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails.
    fn remove_page_from_index(&mut self, page: &PagePath) -> Result<(), LocalDatabaseError>;

    /// Reads each page file whose time or size is not that of the index, and removes each page
    /// that is not in the vault. Call it when the app starts.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails. A page file that Mind cannot read stays out of
    /// the index.
    fn update_index_from_vault(&mut self) -> Result<(), LocalDatabaseError>;

    /// Deletes all rows and reads each page file of the vault again.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails. A page file that Mind cannot read stays out of
    /// the index.
    fn rebuild_index(&mut self) -> Result<(), LocalDatabaseError>;
}

/// Finds pages by the words in their text.
///
/// Each implementation must give its results in less than 50 ms on a vault of 50,000 pages.
pub trait PageTextSearch {
    /// Returns the pages that have all words of `query`. The best match comes first.
    ///
    /// The last word of `query` also matches the start of a word, because the user is still
    /// typing it. The function returns a maximum of `result_limit` pages.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails.
    fn search_page_text(
        &self,
        query: &str,
        result_limit: usize,
    ) -> Result<Vec<PageTextMatch>, LocalDatabaseError>;
}

/// Reads the pages and the links of the index.
pub trait IndexedPages {
    /// Returns the path of each page in the index, for quick find and for link targets.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails.
    fn list_indexed_pages(&self) -> Result<Vec<PagePath>, LocalDatabaseError>;

    /// Returns each link to `page` from a different page.
    ///
    /// # Errors
    ///
    /// Returns an error if `index.db` fails.
    fn list_backlinks(&self, page: &PagePath) -> Result<Vec<Backlink>, LocalDatabaseError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_match_keeps_the_snippet_and_its_ranges() {
        let text_match = PageTextMatch::new(
            PagePath::new("Plan.md").unwrap(),
            String::from("Build the editor"),
            vec![0..5, 10..16],
        );
        assert_eq!(text_match.page().title(), "Plan");
        let matched_range = text_match.matched_byte_ranges()[1].clone();
        assert_eq!(&text_match.snippet()[matched_range], "editor");
    }

    #[test]
    fn backlink_keeps_the_source_page_and_the_context() {
        let backlink = Backlink::new(
            PagePath::new("Journal.md").unwrap(),
            String::from("See Plan"),
        );
        assert_eq!(backlink.source_page().as_str(), "Journal.md");
        assert_eq!(backlink.link_context(), "See Plan");
    }
}
