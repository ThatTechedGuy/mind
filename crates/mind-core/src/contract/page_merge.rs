//! The signatures of the merge module: the three-way merge of page texts (PRD Y3).

use std::ops::Range;

/// The result of a three-way merge of page texts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PageMergeResult {
    /// The merge is complete. The value is the page text with the changes of the two sides.
    Merged(String),
    /// The two sides changed the same words. The caller keeps the two texts as two files.
    Conflict,
}

/// Merges two changed texts of one page.
///
/// Each implementation must keep this behaviour:
/// - It merges by block first. It merges by word only in a block that the two sides changed.
/// - A merged text loses no text that one side added.
/// - When one side did not change the base text, the result is the text of the other side,
///   byte for byte.
/// - It returns [`PageMergeResult::Conflict`] when it cannot keep the changes of the two sides.
pub trait PageTextMerger {
    /// Merges `local_text` and `remote_text`, which the two sides made from `base_text`.
    fn merge_page_texts(
        &self,
        base_text: &str,
        local_text: &str,
        remote_text: &str,
    ) -> PageMergeResult;
}

/// Finds the blocks that a change wrote, for the marks on changed blocks (PRD A6).
///
/// Each implementation must divide the text into blocks as [`PageTextMerger`] does.
pub trait ChangedBlockFinder {
    /// Returns the byte ranges, in `text_after`, of the blocks that are not in `text_before`.
    fn find_changed_block_ranges(&self, text_before: &str, text_after: &str) -> Vec<Range<usize>>;
}
