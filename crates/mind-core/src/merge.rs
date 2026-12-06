//! The three-way merge of page texts: by block first, then by word (PRD Y3).
//!
//! `diffy` does the diff work and the merge work, and it compares lines of text. Thus this
//! module gives a number to each different block or word, and gives `diffy` one number on each
//! line. A line with a number cannot look like a conflict marker of `diffy`.

use std::collections::HashMap;
use std::fmt::Write;
use std::mem;
use std::ops::Range;

use diffy::{ConflictStyle, DiffOptions, Line, MergeOptions};

use crate::contract::page_merge::{ChangedBlockFinder, PageMergeResult, PageTextMerger};
use crate::contract::paths::PagePath;

/// The number of marker characters at the start of each conflict marker line of `diffy`.
const CONFLICT_MARKER_LENGTH: usize = 7;

/// The line that `diffy` writes before the local lines of a conflict.
const LOCAL_MARKER_LINE: &str = "<<<<<<< ours";

/// The line that `diffy` writes before the base lines of a conflict.
const BASE_MARKER_LINE: &str = "||||||| original";

/// The line that `diffy` writes before the remote lines of a conflict.
const REMOTE_MARKER_LINE: &str = "=======";

/// The line that `diffy` writes after the remote lines of a conflict.
const CONFLICT_END_MARKER_LINE: &str = ">>>>>>> theirs";

/// The word that the title of a conflict copy has in brackets after the title of its page.
///
/// OPEN OWNER ITEM: the owner did not approve this name. A change here changes each new name.
const CONFLICT_COPY_WORD: &str = "conflict";

/// Merges page texts by block, then by word, and finds the changed blocks.
///
/// - A block is one line of the page text, with its line ending. Mind writes most blocks on
///   one line. A block with more lines, for example a code block, merges line by line.
/// - A word is a sequence of characters with no white space. The white space between two
///   words is also a word, thus the merge keeps each byte.
/// - When the two sides add different text at the same position, the merged text has the local
///   text first and then the remote text. When one addition starts or ends with the other
///   addition, the merged text has only the longer addition.
/// - When one side adds text immediately before or after text that the other side changed or
///   deleted, the merged text has the two changes. For words, this applies only in one line.
/// - When one side only deleted blocks and the other side only changed blocks, the merge
///   keeps each block whole. It does not merge these blocks by word.
/// - When the two sides change the same word in different ways, the result is a conflict. A
///   change in a block that the other side deleted is also a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BlockThenWordMerger;

impl PageTextMerger for BlockThenWordMerger {
    fn merge_page_texts(
        &self,
        base_text: &str,
        local_text: &str,
        remote_text: &str,
    ) -> PageMergeResult {
        // The contract asks for the text of the other side, byte for byte, in these cases.
        if local_text == base_text || local_text == remote_text {
            return PageMergeResult::Merged(remote_text.to_owned());
        }
        if remote_text == base_text {
            return PageMergeResult::Merged(local_text.to_owned());
        }
        match merge_texts_by_block(base_text, local_text, remote_text) {
            Some(merged_text)
                if keeps_added_words(base_text, [local_text, remote_text], &merged_text) =>
            {
                PageMergeResult::Merged(merged_text)
            }
            _ => PageMergeResult::Conflict,
        }
    }
}

impl ChangedBlockFinder for BlockThenWordMerger {
    /// Each range is one line of `text_after` without its line ending. A blank line is not a
    /// block of the page, thus the result has no range for it.
    fn find_changed_block_ranges(&self, text_before: &str, text_after: &str) -> Vec<Range<usize>> {
        let blocks_after = split_into_blocks(text_after);
        let mut segment_numbers = SegmentNumbers::default();
        let lines_before = segment_numbers.write_number_lines(&split_into_blocks(text_before));
        let lines_after = segment_numbers.write_number_lines(&blocks_after);
        let patch = DiffOptions::new()
            .set_context_len(0)
            .create_patch(&lines_before, &lines_after);

        let block_ranges = find_block_ranges(&blocks_after);
        let mut changed_block_ranges = Vec::new();
        for hunk in patch.hunks() {
            // The first line of a text has the number 1 in a hunk.
            let mut block_index = hunk.new_range().start().saturating_sub(1);
            for line in hunk.lines() {
                match line {
                    Line::Delete(_) => continue,
                    Line::Context(_) => {}
                    Line::Insert(_) => {
                        changed_block_ranges.extend(block_ranges.get(block_index).cloned());
                    }
                }
                block_index += 1;
            }
        }
        changed_block_ranges
            .retain(|block_range| !text_after[block_range.clone()].trim().is_empty());
        changed_block_ranges
    }
}

/// Returns a path for the conflict copy of a page: the second file after a failed merge.
///
/// The conflict copy is in the folder of the page. Its title is the title of the page and
/// ` (conflict)`. If that path is in use, the title gets a number: ` (conflict 2)`.
///
/// `is_path_in_use` must return `true` for each path that is a file in the vault. The function
/// does not return while `is_path_in_use` returns `true` for each path.
pub fn choose_conflict_copy_path(
    page: &PagePath,
    is_path_in_use: impl Fn(&PagePath) -> bool,
) -> PagePath {
    let mut copy_number: u64 = 1;
    loop {
        let conflict_copy = make_conflict_copy_path(page, copy_number);
        if !is_path_in_use(&conflict_copy) {
            return conflict_copy;
        }
        copy_number += 1;
    }
}

/// Returns the path of the conflict copy of a page with a copy number. The first number is 1.
fn make_conflict_copy_path(page: &PagePath, copy_number: u64) -> PagePath {
    let title = page.title();
    let number_text = match copy_number {
        1 => String::new(),
        _ => format!(" {copy_number}"),
    };
    let file_name = format!("{title} ({CONFLICT_COPY_WORD}{number_text}).md");
    let path = page
        .parent_folder()
        .join(&file_name)
        .expect("the title of a page with more text is one name of a vault path");
    PagePath::try_from(path).expect("the file name ends in `.md`")
}

/// Returns the merged text, or `None` if the two sides changed the same words.
fn merge_texts_by_block(base_text: &str, local_text: &str, remote_text: &str) -> Option<String> {
    let merge_regions = merge_segments(
        &split_into_blocks(base_text),
        &split_into_blocks(local_text),
        &split_into_blocks(remote_text),
    )?;
    join_merge_regions(merge_regions, |changed_blocks| {
        let merged_blocks = merge_adjacent_addition(changed_blocks)
            .or_else(|| merge_deleted_and_edited_blocks(changed_blocks));
        match merged_blocks {
            Some(blocks) => Some(blocks.concat()),
            None => merge_blocks_by_word(changed_blocks),
        }
    })
}

/// Returns the merged text of blocks that the two sides changed, or `None` if the two sides
/// changed the same words.
fn merge_blocks_by_word(changed_blocks: &ConflictRegion) -> Option<String> {
    // When one side deletes a block and the other side changes it, `diffy` can move the
    // deletion over a line ending to an equal word in the next block. Then the merged text
    // loses a word that the two sides kept. Thus a deleted block merges by word only when
    // the two sides keep the same number of blocks.
    let base_block_count = changed_blocks.base.len();
    let local_block_count = changed_blocks.local.len();
    let remote_block_count = changed_blocks.remote.len();
    let deletes_block = local_block_count.min(remote_block_count) < base_block_count;
    if deletes_block && local_block_count != remote_block_count {
        return None;
    }
    let base_text = changed_blocks.base.concat();
    let local_text = changed_blocks.local.concat();
    let remote_text = changed_blocks.remote.concat();
    let merge_regions = merge_segments(
        &split_into_words(&base_text),
        &split_into_words(&local_text),
        &split_into_words(&remote_text),
    )?;
    join_merge_regions(merge_regions, |changed_words| {
        // An addition next to a deleted line ending would go into a different block. Thus
        // the merge joins adjacent changes of words only in one line.
        let has_line_ending = changed_words.base.iter().any(|word| word.ends_with('\n'));
        if has_line_ending {
            return None;
        }
        Some(merge_adjacent_addition(changed_words)?.concat())
    })
}

/// Divides a text into blocks. A block is one line with its line ending.
fn split_into_blocks(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// Divides a text into words. The white space between two words is also a word, and it ends
/// at each line ending. Thus each byte of the text is in one word.
fn split_into_words(text: &str) -> Vec<&str> {
    let mut word_start = 0;
    text.as_bytes()
        .chunk_by(|byte, next_byte| {
            *byte != b'\n' && byte.is_ascii_whitespace() == next_byte.is_ascii_whitespace()
        })
        .map(|word_bytes| {
            // A word starts or ends only at an ASCII white space byte. Thus it does not divide
            // a character.
            let word = &text[word_start..word_start + word_bytes.len()];
            word_start += word_bytes.len();
            word
        })
        .collect()
}

/// Returns the byte range of each block in its text, without the line ending of the block.
fn find_block_ranges(blocks: &[&str]) -> Vec<Range<usize>> {
    let mut block_start = 0;
    blocks
        .iter()
        .map(|block| {
            let line = block.strip_suffix('\n').unwrap_or(block);
            let line = line.strip_suffix('\r').unwrap_or(line);
            let block_range = block_start..block_start + line.len();
            block_start += block.len();
            block_range
        })
        .collect()
}

/// A region in the result of a merge of three sequences of segments.
///
/// A segment is one block or one word of a text.
enum MergeRegion<'text> {
    /// The segments of a region with no conflict.
    Resolved(Vec<&'text str>),
    /// The segments of a region that the two sides changed in different ways.
    Conflict(ConflictRegion<'text>),
}

/// The segments that the base and each side have in one region with a conflict.
#[derive(Default)]
struct ConflictRegion<'text> {
    base: Vec<&'text str>,
    local: Vec<&'text str>,
    remote: Vec<&'text str>,
}

/// The side that has the next lines in the merge result of `diffy`.
enum LineOwner {
    Resolved,
    Local,
    Base,
    Remote,
}

/// The number of each different segment in the texts of one merge.
#[derive(Default)]
struct SegmentNumbers<'text> {
    number_of_segment: HashMap<&'text str, usize>,
    segments: Vec<&'text str>,
}

impl<'text> SegmentNumbers<'text> {
    /// Returns one line for each segment. The line has the number of the segment.
    fn write_number_lines(&mut self, segments: &[&'text str]) -> String {
        let mut number_lines = String::new();
        for &segment in segments {
            let next_number = self.segments.len();
            let number = *self.number_of_segment.entry(segment).or_insert(next_number);
            if number == next_number {
                self.segments.push(segment);
            }
            writeln!(number_lines, "{number}").expect("a write to a `String` does not fail");
        }
        number_lines
    }

    /// Returns the segment of a number line, or `None` if the line is not the number of a
    /// segment.
    fn read_number_line(&self, number_line: &str) -> Option<&'text str> {
        let number: usize = number_line.parse().ok()?;
        self.segments.get(number).copied()
    }

    /// Reads the merge result of `diffy` into regions.
    ///
    /// Returns `None` if a line is not a number line and not a conflict marker in its position.
    fn read_merge_regions(&self, merged_lines: &str) -> Option<Vec<MergeRegion<'text>>> {
        let mut merge_regions = Vec::new();
        let mut resolved_segments = Vec::new();
        let mut conflict = ConflictRegion::default();
        let mut line_owner = LineOwner::Resolved;
        for line in merged_lines.lines() {
            line_owner = match (line_owner, line) {
                (LineOwner::Resolved, LOCAL_MARKER_LINE) => {
                    merge_regions.push(MergeRegion::Resolved(mem::take(&mut resolved_segments)));
                    LineOwner::Local
                }
                (LineOwner::Local, BASE_MARKER_LINE) => LineOwner::Base,
                (LineOwner::Base, REMOTE_MARKER_LINE) => LineOwner::Remote,
                (LineOwner::Remote, CONFLICT_END_MARKER_LINE) => {
                    merge_regions.push(MergeRegion::Conflict(mem::take(&mut conflict)));
                    LineOwner::Resolved
                }
                (line_owner, number_line) => {
                    let segment = self.read_number_line(number_line)?;
                    match line_owner {
                        LineOwner::Resolved => resolved_segments.push(segment),
                        LineOwner::Local => conflict.local.push(segment),
                        LineOwner::Base => conflict.base.push(segment),
                        LineOwner::Remote => conflict.remote.push(segment),
                    }
                    line_owner
                }
            };
        }
        match line_owner {
            LineOwner::Resolved => {
                merge_regions.push(MergeRegion::Resolved(resolved_segments));
                Some(merge_regions)
            }
            LineOwner::Local | LineOwner::Base | LineOwner::Remote => None,
        }
    }
}

/// Merges three sequences of segments with `diffy`.
///
/// Returns `None` if the result of `diffy` is not in the format that its documentation gives.
fn merge_segments<'text>(
    base_segments: &[&'text str],
    local_segments: &[&'text str],
    remote_segments: &[&'text str],
) -> Option<Vec<MergeRegion<'text>>> {
    let mut segment_numbers = SegmentNumbers::default();
    let base_lines = segment_numbers.write_number_lines(base_segments);
    let local_lines = segment_numbers.write_number_lines(local_segments);
    let remote_lines = segment_numbers.write_number_lines(remote_segments);
    // The result with conflicts has the same lines as the result with no conflict, and the
    // conflict markers.
    let (Ok(merged_lines) | Err(merged_lines)) = MergeOptions::new()
        .set_conflict_style(ConflictStyle::Diff3)
        .set_conflict_marker_length(CONFLICT_MARKER_LENGTH)
        .merge(&base_lines, &local_lines, &remote_lines);
    segment_numbers.read_merge_regions(&merged_lines)
}

/// Returns the text of the merge regions, or `None` if a conflict stays.
///
/// `merge_conflict_region` gives the merged text of one conflict region of `diffy`, or `None`.
fn join_merge_regions(
    merge_regions: Vec<MergeRegion>,
    merge_conflict_region: impl Fn(&ConflictRegion) -> Option<String>,
) -> Option<String> {
    let mut merged_text = String::new();
    for merge_region in merge_regions {
        match merge_region {
            MergeRegion::Resolved(segments) => merged_text.extend(segments),
            MergeRegion::Conflict(conflict) => {
                merged_text.push_str(&merge_conflict_region(&conflict)?);
            }
        }
    }
    Some(merged_text)
}

/// Merges a conflict region where a side only added segments before or after the base
/// segments. Returns `None` for each other region.
///
/// `diffy` gives a conflict when the changes of the two sides have no base segment between
/// them. To keep the two changes loses no text, and a conflict gives the user more work.
fn merge_adjacent_addition<'text>(conflict: &ConflictRegion<'text>) -> Option<Vec<&'text str>> {
    let base = conflict.base.as_slice();
    let local = conflict.local.as_slice();
    let remote = conflict.remote.as_slice();
    if base.is_empty() {
        return Some(join_additions_at_one_position(local, remote));
    }
    if let Some(remote_addition) = remote.strip_prefix(base) {
        return Some([local, remote_addition].concat());
    }
    if let Some(remote_addition) = remote.strip_suffix(base) {
        return Some([remote_addition, local].concat());
    }
    if let Some(local_addition) = local.strip_prefix(base) {
        return Some([remote, local_addition].concat());
    }
    let local_addition = local.strip_suffix(base)?;
    Some([local_addition, remote].concat())
}

/// Merges a conflict region where one side only deleted blocks and the other side only
/// changed blocks in their positions. Returns `None` for each other region, and when a side
/// changed a block that the other side deleted.
///
/// A merge by word can move a deletion over a line ending. This merge keeps each block whole.
fn merge_deleted_and_edited_blocks<'text>(
    conflict: &ConflictRegion<'text>,
) -> Option<Vec<&'text str>> {
    let base = conflict.base.as_slice();
    let (kept_blocks, edited_blocks) = if conflict.local.len() == base.len() {
        (conflict.remote.as_slice(), conflict.local.as_slice())
    } else if conflict.remote.len() == base.len() {
        (conflict.local.as_slice(), conflict.remote.as_slice())
    } else {
        return None;
    };
    let mut kept_blocks = kept_blocks.iter().peekable();
    let mut merged_blocks = Vec::new();
    for (&base_block, &edited_block) in base.iter().zip(edited_blocks) {
        // The first base block with the text of the next kept block is the kept block. When
        // two base blocks have the same text, a wrong choice gives a conflict, not lost text.
        if kept_blocks
            .next_if(|&&kept_block| kept_block == base_block)
            .is_some()
        {
            merged_blocks.push(edited_block);
        } else if edited_block != base_block {
            return None;
        }
    }
    // A block that is not in the base text is a change, not a deletion.
    kept_blocks.next().is_none().then_some(merged_blocks)
}

/// Joins the segments that the two sides added at the same position.
///
/// When one addition starts or ends with the other addition, the result is the longer
/// addition. Thus text that the two sides have is not in the merged text two times.
fn join_additions_at_one_position<'text>(
    local: &[&'text str],
    remote: &[&'text str],
) -> Vec<&'text str> {
    if local.starts_with(remote) || local.ends_with(remote) {
        return local.to_vec();
    }
    if remote.starts_with(local) || remote.ends_with(local) {
        return remote.to_vec();
    }
    [local, remote].concat()
}

/// Returns `true` if `merged_text` has each word that a side added to `base_text`.
///
/// This is a second examination of a merged text. A text that fails it becomes a conflict.
/// Thus an error in the merge cannot lose the words that a side added.
fn keeps_added_words(base_text: &str, side_texts: [&str; 2], merged_text: &str) -> bool {
    let base_word_counts = count_words(base_text);
    let merged_word_counts = count_words(merged_text);
    side_texts.into_iter().all(|side_text| {
        count_words(side_text)
            .into_iter()
            .all(|(word, side_count)| {
                let base_count = base_word_counts.get(word).copied().unwrap_or(0);
                let merged_count = merged_word_counts.get(word).copied().unwrap_or(0);
                merged_count >= side_count.saturating_sub(base_count)
            })
    })
}

/// Returns the number of times that each word is in a text.
fn count_words(text: &str) -> HashMap<&str, usize> {
    let mut word_counts = HashMap::new();
    for word in split_into_words(text) {
        *word_counts.entry(word).or_default() += 1;
    }
    word_counts
}
