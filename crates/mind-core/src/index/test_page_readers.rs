//! Test helpers of the index: a simple reader of page text, until the Markdown module is on
//! `main`, and a temporary folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::contract::blocks::{Block, BlockContent, BlockKeySource};
use crate::contract::inlines::{InlineMark, InlineMarkRange, InlineText, PageLinkTarget};
use crate::contract::page_markdown::{PageTextParser, ParsedPage};
use crate::contract::page_sources::{BlockSourceRange, PageSource};
use crate::contract::pages::Page;

/// The line before and after the properties of a page.
const PROPERTIES_FENCE: &str = "---\n";

/// Reads each line that is not empty as one text block. `[[target]]` and `[[target|label]]`
/// become page links. Properties between two `---` lines become the properties YAML.
pub(super) struct LinePageParser;

impl PageTextParser for LinePageParser {
    fn parse_page_text(&self, page_text: String, block_keys: &BlockKeySource) -> ParsedPage {
        let (properties_yaml, body_start) = split_properties(&page_text);
        let mut blocks = Vec::new();
        let mut block_ranges = Vec::new();
        let mut line_start = body_start;
        for line in page_text[body_start..].split_inclusive('\n') {
            let line_text = line.trim_end_matches('\n');
            if !line_text.is_empty() {
                let key = block_keys.make_block_key();
                blocks.push(Block::new(key, BlockContent::Text(read_links(line_text))));
                block_ranges.push(BlockSourceRange::new(
                    key,
                    line_start..line_start + line_text.len(),
                ));
            }
            line_start += line.len();
        }
        let page = Page::new(properties_yaml, blocks);
        let source = PageSource::new(page_text, block_ranges).expect("each range is a line");
        ParsedPage::new(page, source)
    }

    fn parse_changed_page_text(
        &self,
        page_text: String,
        _source_before: &PageSource,
        block_keys: &BlockKeySource,
    ) -> ParsedPage {
        self.parse_page_text(page_text, block_keys)
    }
}

/// Returns the properties YAML and the byte where the blocks start.
fn split_properties(page_text: &str) -> (Option<String>, usize) {
    let Some(after_fence) = page_text.strip_prefix(PROPERTIES_FENCE) else {
        return (None, 0);
    };
    let closing_fence = format!("\n{PROPERTIES_FENCE}");
    match after_fence.find(&closing_fence) {
        Some(end) => {
            let yaml = after_fence[..=end].to_owned();
            let body_start = PROPERTIES_FENCE.len() + end + closing_fence.len();
            (Some(yaml), body_start)
        }
        None => (None, 0),
    }
}

/// Returns the line with each `[[...]]` link as a page link mark on its label or its target.
fn read_links(line: &str) -> InlineText {
    let mut text = String::new();
    let mut mark_ranges = Vec::new();
    let mut rest = line;
    while let Some(link_start) = rest.find("[[") {
        let Some(link_length) = rest[link_start..].find("]]") else {
            break;
        };
        text.push_str(&rest[..link_start]);
        let inside = &rest[link_start + 2..link_start + link_length];
        let (target, label) = inside.split_once('|').unwrap_or((inside, inside));
        let label_start = text.len();
        text.push_str(label);
        if !label.is_empty() {
            mark_ranges.push(InlineMarkRange::new(
                label_start..text.len(),
                InlineMark::PageLink {
                    target: PageLinkTarget::new(target),
                },
            ));
        }
        rest = &rest[link_start + link_length + 2..];
    }
    text.push_str(rest);
    InlineText::new(text, mark_ranges).expect("each mark is on the text of its label")
}

/// A new empty folder in the temporary folder. The folder goes away at the end of the test.
pub(super) struct TemporaryFolder {
    path: PathBuf,
}

impl TemporaryFolder {
    /// Makes the folder. `name` makes the folder easy to find when a test fails.
    pub(super) fn new(name: &str) -> Self {
        static NEXT_NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT_NUMBER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "mind-core-index-{name}-{}-{number}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Writes a file at a path relative to the folder, and makes its parent folders.
    pub(super) fn write_file(&self, relative_path: &str, text: &str) {
        let file = self.path.join(relative_path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    pub(super) fn remove_file(&self, relative_path: &str) {
        fs::remove_file(self.path.join(relative_path)).unwrap();
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_reads_properties_and_links() {
        let parsed_page = LinePageParser.parse_page_text(
            String::from("---\nStatus: Done\n---\nSee [[Plan#Goals|the plan]]\n\nEnd\n"),
            &BlockKeySource::new(),
        );
        let page = parsed_page.page();
        assert_eq!(page.properties_yaml(), Some("Status: Done\n"));
        assert_eq!(page.blocks().len(), 2);
        let BlockContent::Text(text) = page.blocks()[0].content() else {
            panic!("the first block is a text block");
        };
        assert_eq!(text.text(), "See the plan");
        assert_eq!(text.mark_ranges()[0].byte_range(), 4..12);
    }
}
