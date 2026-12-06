//! The signatures of the Markdown module: read a page file into blocks and write it back (PRD S3).

use crate::contract::blocks::BlockKeySource;
use crate::contract::operations::PageChange;
use crate::contract::page_sources::PageSource;
use crate::contract::pages::Page;

/// A page and the page text that gave it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ParsedPage {
    page: Page,
    source: PageSource,
}

impl ParsedPage {
    /// Makes a parsed page. Each block of `page` has one range in `source`.
    pub fn new(page: Page, source: PageSource) -> Self {
        Self { page, source }
    }

    /// Returns the page.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Returns the page text with the range of each block.
    pub fn source(&self) -> &PageSource {
        &self.source
    }

    /// Returns the page and the page source as two values.
    pub fn into_page_and_source(self) -> (Page, PageSource) {
        (self.page, self.source)
    }
}

/// Reads the text of a page file into blocks.
///
/// Each implementation must keep this behaviour:
/// - Each text is a page. Markdown with no Mind block becomes a raw block.
/// - The bytes that are in no block range are blank lines, footnotes that no text uses, and
///   link reference definitions. The page properties are also in no block range.
/// - Each block gets a new key from `block_keys`, unless the function says that it keeps a key.
pub trait PageTextParser {
    /// Reads a page text. The page source of the result keeps `page_text` without a change.
    fn parse_page_text(&self, page_text: String, block_keys: &BlockKeySource) -> ParsedPage;

    /// Reads a page text that a different writer changed while the page was open.
    ///
    /// A block keeps its key when its bytes are the same as the bytes of a block in
    /// `source_before`, and the two blocks are in the same order. Each other block gets a new key.
    fn parse_changed_page_text(
        &self,
        page_text: String,
        source_before: &PageSource,
        block_keys: &BlockKeySource,
    ) -> ParsedPage;
}

/// Writes the changes of an open page into its page text.
///
/// Each implementation must keep this behaviour:
/// - It does not write the page with the Markdown formatter of a library.
/// - It replaces only the byte range of each block that `changes` names. It keeps all other
///   bytes, also the blank lines, the line endings, and the bytes that are in no block range.
/// - It writes a new or changed block in the forms of tech plan section 2, and it writes the
///   block ID of the block again.
/// - It writes a nested block line by line, with the prefix of its parent block on each line.
/// - [`PageTextParser::parse_page_text`] on the new text gives a page that is equal to `page`,
///   but with different keys.
pub trait PageTextWriter {
    /// Returns the page source after the changes.
    ///
    /// `source` is the text before the changes. `page` is the page after the changes.
    /// `changes` are all the changes that the operations gave after `source` was correct.
    /// For [`PageChange::PageReplaced`], the function writes each block of `page`. Use it with
    /// an empty `source` to write a new page.
    fn write_page_changes(
        &self,
        source: &PageSource,
        page: &Page,
        changes: &[PageChange],
    ) -> PageSource;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsed_page_gives_its_page_and_its_source_back() {
        let page = Page::new(Some(String::from("Status: Done\n")), Vec::new());
        let source = PageSource::new(String::from("---\nStatus: Done\n---\n"), Vec::new()).unwrap();
        let parsed_page = ParsedPage::new(page.clone(), source.clone());
        assert_eq!(parsed_page.page(), &page);
        assert_eq!(parsed_page.source(), &source);
        assert_eq!(parsed_page.into_page_and_source(), (page, source));
    }
}
