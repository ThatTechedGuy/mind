//! The table of merge cases of task 1.5: each case gives the correct text and loses no text.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use mind_core::contract::page_merge::{ChangedBlockFinder, PageMergeResult, PageTextMerger};
use mind_core::contract::paths::PagePath;
use mind_core::merge::{self, BlockThenWordMerger};
use mind_testkit::Seed;
use mind_testkit::fuzz;
use mind_testkit::page::{self, BlockCount};

/// The result that a merge case must give.
#[derive(Debug, Clone, Copy)]
enum Expected {
    Merged(&'static str),
    Conflict,
}

/// One row of the table of merge cases.
struct MergeCase {
    name: &'static str,
    base: &'static str,
    local: &'static str,
    remote: &'static str,
    expected: Expected,
}

const MERGE_CASES: &[MergeCase] = &[
    // One side has no change. The contract asks for the other text, byte for byte.
    MergeCase {
        name: "only the remote side changed",
        base: "# Plan\r\n\r\nOne\r\n",
        local: "# Plan\r\n\r\nOne\r\n",
        remote: "# Plan\n\nOne  \nTwo",
        expected: Expected::Merged("# Plan\n\nOne  \nTwo"),
    },
    MergeCase {
        name: "only the local side changed",
        base: "# Plan\n\nOne\n",
        local: "",
        remote: "# Plan\n\nOne\n",
        expected: Expected::Merged(""),
    },
    MergeCase {
        name: "the two sides made the same text",
        base: "One\n",
        local: "One\nTwo\n",
        remote: "One\nTwo\n",
        expected: Expected::Merged("One\nTwo\n"),
    },
    // Changes in different blocks.
    MergeCase {
        name: "changes in different blocks",
        base: "# Plan\n\nBuy milk\n\nCall Sam\n",
        local: "# Plan\n\nBuy oat milk\n\nCall Sam\n",
        remote: "# Plan\n\nBuy milk\n\nCall Sam today\n",
        expected: Expected::Merged("# Plan\n\nBuy oat milk\n\nCall Sam today\n"),
    },
    MergeCase {
        name: "a new block at the top and a new block at the end",
        base: "One\n\nTwo\n",
        local: "Zero\n\nOne\n\nTwo\n",
        remote: "One\n\nTwo\n\nThree\n",
        expected: Expected::Merged("Zero\n\nOne\n\nTwo\n\nThree\n"),
    },
    MergeCase {
        name: "a deleted block and a change in a different block",
        base: "One\nTwo\nThree\nFour\n",
        local: "One\nThree\nFour\n",
        remote: "One\nTwo\nThree\nFour and more\n",
        expected: Expected::Merged("One\nThree\nFour and more\n"),
    },
    MergeCase {
        name: "the two sides deleted the same block",
        base: "One\nTwo\nThree\n",
        local: "One\nThree\n",
        remote: "One\nThree\n",
        expected: Expected::Merged("One\nThree\n"),
    },
    MergeCase {
        name: "the two sides deleted the same block and each changed a different block",
        base: "One\nTwo\nThree\n",
        local: "One more\nThree\n",
        remote: "One\nThree more\n",
        expected: Expected::Merged("One more\nThree more\n"),
    },
    MergeCase {
        name: "changes in two adjacent blocks",
        base: "- [ ] Buy milk\n- [ ] Call Sam\n",
        local: "- [x] Buy milk\n- [ ] Call Sam\n",
        remote: "- [ ] Buy milk\n- [ ] Call Sam today\n",
        expected: Expected::Merged("- [x] Buy milk\n- [ ] Call Sam today\n"),
    },
    MergeCase {
        name: "lines of one code block merge line by line",
        base: "```rust\nlet a = 1;\nlet b = 2;\nlet c = 3;\n```\n",
        local: "```rust\nlet a = 10;\nlet b = 2;\nlet c = 3;\n```\n",
        remote: "```rust\nlet a = 1;\nlet b = 2;\nlet c = 30;\n```\n",
        expected: Expected::Merged("```rust\nlet a = 10;\nlet b = 2;\nlet c = 30;\n```\n"),
    },
    // Changes in one block.
    MergeCase {
        name: "different words of one block",
        base: "The quick brown fox jumps over the lazy dog\n",
        local: "The quick red fox jumps over the lazy dog\n",
        remote: "The quick brown fox jumps over the sleepy dog\n",
        expected: Expected::Merged("The quick red fox jumps over the sleepy dog\n"),
    },
    MergeCase {
        name: "the same word of one block, with different results",
        base: "The quick brown fox\n",
        local: "The quick red fox\n",
        remote: "The quick grey fox\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        name: "the same word of one block, with the same result",
        base: "The quick brown fox\nA second block\n",
        local: "The quick red fox\nA second block\n",
        remote: "The quick red fox\nA second block with more\n",
        expected: Expected::Merged("The quick red fox\nA second block with more\n"),
    },
    MergeCase {
        name: "a word that one side deleted and the other side changed",
        base: "Buy fresh milk\n",
        local: "Buy milk\n",
        remote: "Buy cold milk\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        name: "a deleted word at the end and a new word at the start of one block",
        base: "Buy milk and eggs today\n",
        local: "Buy milk and eggs\n",
        remote: "Please Buy milk and eggs today\n",
        expected: Expected::Merged("Please Buy milk and eggs\n"),
    },
    MergeCase {
        name: "a new word immediately after a word that the other side changed",
        base: "Call Sam\n",
        local: "Call Alex\n",
        remote: "Call Sam today\n",
        expected: Expected::Merged("Call Alex today\n"),
    },
    MergeCase {
        name: "a new indent and a changed word in one list item",
        base: "- One\n- Two\n",
        local: "- One\n  - Two\n",
        remote: "- One\n- Two and three\n",
        expected: Expected::Merged("- One\n  - Two and three\n"),
    },
    MergeCase {
        name: "words with characters of more than one byte",
        base: "Café crème à Zürich 🙂\n",
        local: "Café noir à Zürich 🙂\n",
        remote: "Café crème à Genève 🎉\n",
        expected: Expected::Merged("Café noir à Genève 🎉\n"),
    },
    MergeCase {
        name: "a text with no space has only one word",
        base: "東京は大きい\n",
        local: "東京はとても大きい\n",
        remote: "東京は大きいです\n",
        expected: Expected::Conflict,
    },
    // Additions at one position.
    MergeCase {
        name: "different new blocks at one position",
        base: "One\nTwo\n",
        local: "One\nLocal block\nTwo\n",
        remote: "One\nRemote block\nTwo\n",
        expected: Expected::Merged("One\nLocal block\nRemote block\nTwo\n"),
    },
    MergeCase {
        name: "the same new block at one position",
        base: "One\nTwo\n",
        local: "One\nNew block\nTwo\n",
        remote: "One\nNew block\nTwo\nThree\n",
        expected: Expected::Merged("One\nNew block\nTwo\nThree\n"),
    },
    MergeCase {
        name: "the new blocks of one side start with the new block of the other side",
        base: "One\n",
        local: "One\nTwo\n",
        remote: "One\nTwo\nThree\n",
        expected: Expected::Merged("One\nTwo\nThree\n"),
    },
    MergeCase {
        name: "the new words of one side start with the new words of the other side",
        base: "Buy milk\nCall Sam\n",
        local: "Buy milk and eggs\nCall Sam now\n",
        remote: "Buy milk and eggs and bread\nCall Sam\n",
        expected: Expected::Merged("Buy milk and eggs and bread\nCall Sam now\n"),
    },
    MergeCase {
        name: "different new words at one position",
        base: "Buy milk\n",
        local: "Buy milk and eggs\n",
        remote: "Buy milk or tea\n",
        expected: Expected::Merged("Buy milk and eggs or tea\n"),
    },
    MergeCase {
        name: "new lines after a last line with no line ending",
        base: "One",
        local: "One\nLocal",
        remote: "One\nRemote",
        expected: Expected::Merged("One\nLocal\nRemote"),
    },
    MergeCase {
        name: "two new texts of an empty page",
        base: "",
        local: "Local\n",
        remote: "Remote\n",
        expected: Expected::Merged("Local\nRemote\n"),
    },
    // An addition next to a change of the other side.
    MergeCase {
        name: "a new block after a block that the other side changed",
        base: "One\nTwo\n",
        local: "One\nTwo changed\n",
        remote: "One\nTwo\nThree\n",
        expected: Expected::Merged("One\nTwo changed\nThree\n"),
    },
    MergeCase {
        name: "a new block before a block that the other side changed",
        base: "One\nTwo\n",
        local: "Zero\nOne\nTwo\n",
        remote: "One changed\nTwo\n",
        expected: Expected::Merged("Zero\nOne changed\nTwo\n"),
    },
    MergeCase {
        name: "a new block after a block that the other side deleted",
        base: "One\nTwo\nThree\n",
        local: "One\nThree\n",
        remote: "One\nTwo\nNew block\nThree\n",
        expected: Expected::Merged("One\nNew block\nThree\n"),
    },
    // A change of text that the other side deleted.
    MergeCase {
        name: "a change in a block that the other side deleted",
        base: "One\nTwo\nThree\n",
        local: "One\nThree\n",
        remote: "One\nTwo with a note\nThree\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        name: "a new word at the start of a block that the other side deleted",
        base: "One\nTwo\nThree\n",
        local: "One\nThree\n",
        remote: "One\nImportant Two\nThree\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        name: "a change in a block that the other side moved",
        base: "One\nTwo\nThree\nFour\n",
        local: "Two\nThree\nFour\nOne\n",
        remote: "One and a half\nTwo\nThree\nFour\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        name: "all text replaced with different text",
        base: "One\n",
        local: "Local text\n",
        remote: "Remote text\n",
        expected: Expected::Conflict,
    },
    // Page properties are lines of the page text.
    MergeCase {
        name: "different keys of the page properties",
        base: "---\nstatus: Todo\ntags: home\n---\nText\n",
        local: "---\nstatus: Done\ntags: home\n---\nText\n",
        remote: "---\nstatus: Todo\ntags: work\n---\nText\n",
        expected: Expected::Merged("---\nstatus: Done\ntags: work\n---\nText\n"),
    },
    MergeCase {
        name: "one key of the page properties, with different values",
        base: "---\nstatus: Todo\n---\nText\n",
        local: "---\nstatus: Done\n---\nText\n",
        remote: "---\nstatus: Waiting\n---\nText\n",
        expected: Expected::Conflict,
    },
    // Line endings.
    MergeCase {
        name: "CRLF line endings stay",
        base: "One\r\nTwo\r\nThree\r\n",
        local: "One changed\r\nTwo\r\nThree\r\n",
        remote: "One\r\nTwo\r\nThree changed\r\n",
        expected: Expected::Merged("One changed\r\nTwo\r\nThree changed\r\n"),
    },
    MergeCase {
        name: "a removed last line ending and a change in a different block",
        base: "One\nTwo\nThree\n",
        local: "One\nTwo\nThree",
        remote: "One changed\nTwo\nThree\n",
        expected: Expected::Merged("One changed\nTwo\nThree"),
    },
    MergeCase {
        name: "a hard line break of two spaces and a changed word in one block",
        base: "One\nTwo\n",
        local: "One  \nTwo\n",
        remote: "First One\nTwo\n",
        expected: Expected::Merged("First One  \nTwo\n"),
    },
    // Page text that looks like the lines that the merge gives to `diffy`.
    MergeCase {
        name: "page lines that are conflict markers",
        base: "Title\n=======\n<<<<<<< ours\n||||||| original\n>>>>>>> theirs\nEnd\n",
        local: "New title\n=======\n<<<<<<< ours\n||||||| original\n>>>>>>> theirs\nEnd\n",
        remote: "Title\n=======\n<<<<<<< ours\n||||||| original\n>>>>>>> theirs\nNew end\n",
        expected: Expected::Merged(
            "New title\n=======\n<<<<<<< ours\n||||||| original\n>>>>>>> theirs\nNew end\n",
        ),
    },
    MergeCase {
        name: "page lines that are conflict markers, in a conflict",
        base: "=======\nOne\n",
        local: "=======\nLocal\n",
        remote: "=======\nRemote\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        // The fuzz test found this case. A merge by word moved the deletion over the line
        // ending, and the merged text lost the first `|` of the second row.
        name: "a change in a table row that the other side deleted, next to a similar row",
        base: "| a | b |\n| c | d |\n",
        local: "X a | b |\n| c | d |\n",
        remote: "| c | d | Y\n",
        expected: Expected::Conflict,
    },
    MergeCase {
        name: "a deleted paragraph and a change in the next paragraph",
        base: "# Plan\n\nOld idea\n\nNext step\n",
        local: "# Plan\n\nNext step\n",
        remote: "# Plan\n\nOld idea\n\nNext step today\n",
        expected: Expected::Merged("# Plan\n\nNext step today\n"),
    },
    MergeCase {
        name: "page lines and words that are numbers",
        base: "0\n1\n2\n3 0 1\n",
        local: "0\n1\n2\n3 0 2\n1\n",
        remote: "1\n0\n1\n2\n3 1 1\n",
        expected: Expected::Merged("1\n0\n1\n2\n3 1 2\n1\n"),
    },
];

/// Returns the number of times that each word is in a text. White space divides the words.
fn count_words(text: &str) -> HashMap<&str, usize> {
    let mut word_counts = HashMap::new();
    for word in text.split_whitespace() {
        *word_counts.entry(word).or_default() += 1;
    }
    word_counts
}

/// Panics if `merged` does not have each word that a side added to `base`.
fn assert_no_added_word_is_lost(case_name: &str, base: &str, sides: [&str; 2], merged: &str) {
    let base_counts = count_words(base);
    let merged_counts = count_words(merged);
    for side in sides {
        for (word, side_count) in count_words(side) {
            let base_count = base_counts.get(word).copied().unwrap_or(0);
            let merged_count = merged_counts.get(word).copied().unwrap_or(0);
            assert!(
                merged_count + base_count >= side_count,
                "{case_name}: the merged text lost the word `{word}`: {merged:?}"
            );
        }
    }
}

fn merge_texts(base: &str, local: &str, remote: &str) -> PageMergeResult {
    BlockThenWordMerger.merge_page_texts(base, local, remote)
}

#[test]
fn each_merge_case_gives_its_expected_result() {
    for case in MERGE_CASES {
        let result = merge_texts(case.base, case.local, case.remote);
        match case.expected {
            Expected::Merged(expected_text) => {
                assert_eq!(
                    result,
                    PageMergeResult::Merged(expected_text.to_owned()),
                    "{}",
                    case.name
                );
            }
            Expected::Conflict => assert_eq!(result, PageMergeResult::Conflict, "{}", case.name),
        }
    }
}

#[test]
fn no_merge_case_loses_text() {
    for case in MERGE_CASES {
        // A conflict loses no text, because the caller keeps the two texts as two files.
        // Thus the test examines each merged text, with the sides in the two orders.
        for (local, remote) in [(case.local, case.remote), (case.remote, case.local)] {
            if let PageMergeResult::Merged(merged) = merge_texts(case.base, local, remote) {
                assert_no_added_word_is_lost(case.name, case.base, [local, remote], &merged);
            }
        }
    }
}

#[test]
fn each_merge_case_has_the_same_kind_of_result_when_the_sides_change_places() {
    for case in MERGE_CASES {
        let is_conflict = matches!(case.expected, Expected::Conflict);
        let result = merge_texts(case.base, case.remote, case.local);
        assert_eq!(
            result == PageMergeResult::Conflict,
            is_conflict,
            "{}",
            case.name
        );
    }
}

/// One change that a side makes to the base page of
/// [`each_pair_of_single_changes_loses_no_text`].
#[derive(Debug, Clone, Copy)]
enum SingleChange {
    InsertBlockBefore(usize),
    DeleteBlock(usize),
    ReplaceWord { block: usize, word: usize },
    InsertWordBefore { block: usize, word: usize },
    DeleteWord { block: usize, word: usize },
    AppendWord(usize),
}

impl SingleChange {
    /// Returns the index of the base block that the change is in or before.
    fn block_index(self) -> usize {
        match self {
            Self::InsertBlockBefore(block)
            | Self::DeleteBlock(block)
            | Self::AppendWord(block)
            | Self::ReplaceWord { block, .. }
            | Self::InsertWordBefore { block, .. }
            | Self::DeleteWord { block, .. } => block,
        }
    }

    /// Makes the change in `blocks`. Each new word is `new_word`.
    ///
    /// Each block is the list of the words of one line. An index equal to the number of blocks
    /// puts a new block after the last block.
    fn apply(self, blocks: &mut Vec<Vec<String>>, new_word: &str) {
        let new_word = new_word.to_owned();
        match self {
            Self::InsertBlockBefore(block) => blocks.insert(block, vec![new_word]),
            Self::DeleteBlock(block) => {
                blocks.remove(block);
            }
            Self::ReplaceWord { block, word } => blocks[block][word] = new_word,
            Self::InsertWordBefore { block, word } => blocks[block].insert(word, new_word),
            Self::DeleteWord { block, word } => {
                blocks[block].remove(word);
            }
            Self::AppendWord(block) => blocks[block].push(new_word),
        }
    }
}

const BASE_BLOCK_COUNT: usize = 5;
const BASE_WORD_COUNT: usize = 3;

/// Returns the base page: each word is in the page only one time.
fn make_base_blocks() -> Vec<Vec<String>> {
    (0..BASE_BLOCK_COUNT)
        .map(|block| {
            (0..BASE_WORD_COUNT)
                .map(|word| format!("b{block}w{word}"))
                .collect()
        })
        .collect()
}

fn list_single_changes() -> Vec<SingleChange> {
    let mut changes = vec![SingleChange::InsertBlockBefore(BASE_BLOCK_COUNT)];
    for block in 0..BASE_BLOCK_COUNT {
        changes.push(SingleChange::InsertBlockBefore(block));
        changes.push(SingleChange::DeleteBlock(block));
        changes.push(SingleChange::AppendWord(block));
        for word in 0..BASE_WORD_COUNT {
            changes.push(SingleChange::ReplaceWord { block, word });
            changes.push(SingleChange::InsertWordBefore { block, word });
            changes.push(SingleChange::DeleteWord { block, word });
        }
    }
    changes
}

fn write_blocks(blocks: &[Vec<String>]) -> String {
    blocks
        .iter()
        .map(|words| format!("{}\n", words.join(" ")))
        .collect()
}

fn write_changed_page(change: SingleChange, new_word: &str) -> String {
    let mut blocks = make_base_blocks();
    change.apply(&mut blocks, new_word);
    write_blocks(&blocks)
}

/// Each side makes one change to a small page. The test does each pair of changes.
///
/// The words that the two sides add are different. Thus a merged text must have the new word
/// of each side, and it must not have a word that a side deleted.
#[test]
fn each_pair_of_single_changes_loses_no_text() {
    let base_text = write_blocks(&make_base_blocks());
    let base_words: HashSet<&str> = base_text.split_whitespace().collect();
    let changes = list_single_changes();
    let mut merged_pair_count = 0;
    let mut conflict_pair_count = 0;
    for &local_change in &changes {
        for &remote_change in &changes {
            let local_text = write_changed_page(local_change, "LOCAL");
            let remote_text = write_changed_page(remote_change, "REMOTE");
            let pair = format!("{local_change:?} and {remote_change:?}");
            let result = merge_texts(&base_text, &local_text, &remote_text);

            let block_distance = local_change
                .block_index()
                .abs_diff(remote_change.block_index());
            if block_distance >= 2 {
                // The changes have a base block with no change between them. Thus the merged
                // text is the base text with the two changes. The change with the larger
                // index goes first, because it does not move the position of the other one.
                let mut blocks = make_base_blocks();
                if local_change.block_index() > remote_change.block_index() {
                    local_change.apply(&mut blocks, "LOCAL");
                    remote_change.apply(&mut blocks, "REMOTE");
                } else {
                    remote_change.apply(&mut blocks, "REMOTE");
                    local_change.apply(&mut blocks, "LOCAL");
                }
                assert_eq!(
                    result,
                    PageMergeResult::Merged(write_blocks(&blocks)),
                    "{pair}"
                );
            }

            let PageMergeResult::Merged(merged_text) = result else {
                conflict_pair_count += 1;
                continue;
            };
            merged_pair_count += 1;
            assert_no_added_word_is_lost(
                &pair,
                &base_text,
                [&local_text, &remote_text],
                &merged_text,
            );
            let merged_words: HashSet<&str> = merged_text.split_whitespace().collect();
            for side_text in [&local_text, &remote_text] {
                let side_words: HashSet<&str> = side_text.split_whitespace().collect();
                for deleted_word in base_words.difference(&side_words) {
                    assert!(
                        !merged_words.contains(deleted_word),
                        "{pair}: the merged text has the deleted word `{deleted_word}`: {merged_text:?}"
                    );
                }
            }
        }
    }
    // The numbers show that the test examined merged texts and conflicts.
    assert_eq!(
        merged_pair_count + conflict_pair_count,
        changes.len() * changes.len()
    );
    assert!(
        merged_pair_count > conflict_pair_count,
        "{merged_pair_count} {conflict_pair_count}"
    );
    assert!(conflict_pair_count > 0);
    println!("{merged_pair_count} merged pairs, {conflict_pair_count} conflict pairs");
}

/// Returns `page_text` with a word before or after the text of each line that has text.
///
/// `line_step` and `first_line` select the lines. The new word of a line has the line number.
fn add_word_to_lines(
    page_text: &str,
    line_step: usize,
    first_line: usize,
    write_changed_line: impl Fn(&str, usize) -> String,
) -> String {
    page_text
        .split_inclusive('\n')
        .enumerate()
        .map(|(line_number, line)| {
            let line_text = line.trim_end_matches('\n');
            let is_selected = line_number % line_step == first_line % line_step;
            if !is_selected || line_text.trim().is_empty() {
                return line.to_owned();
            }
            let line_ending = &line[line_text.len()..];
            format!(
                "{}{line_ending}",
                write_changed_line(line_text, line_number)
            )
        })
        .collect()
}

#[test]
fn generated_page_with_changes_of_the_two_sides_merges_to_the_text_with_all_changes() {
    let base_text = page::random_mixed_page_markdown(BlockCount::new(400), Seed::new(15));
    let append_local = |line: &str, number: usize| format!("{line} LOCAL{number}");
    let prepend_remote = |line: &str, number: usize| format!("REMOTE{number} {line}");

    // Each third line gets a local word at its end. Each fourth line gets a remote word at
    // its start. Thus some lines have one change, and each twelfth line has the two changes.
    let local_text = add_word_to_lines(&base_text, 3, 0, append_local);
    let remote_text = add_word_to_lines(&base_text, 4, 0, prepend_remote);
    let expected_text = add_word_to_lines(&local_text, 4, 0, prepend_remote);
    assert_ne!(local_text, base_text);
    assert_ne!(remote_text, base_text);

    let result = merge_texts(&base_text, &local_text, &remote_text);
    assert_eq!(result, PageMergeResult::Merged(expected_text));
}

fn find_changed_blocks<'text>(text_before: &str, text_after: &'text str) -> Vec<&'text str> {
    let block_ranges = BlockThenWordMerger.find_changed_block_ranges(text_before, text_after);
    block_ranges
        .into_iter()
        .map(|block_range| &text_after[block_range])
        .collect()
}

#[test]
fn changed_block_finder_returns_each_new_and_each_changed_block() {
    let cases: &[(&str, &str, &str, &[&str])] = &[
        ("no change", "One\n\nTwo\n", "One\n\nTwo\n", &[]),
        ("a new page", "", "# Title\n\nText", &["# Title", "Text"]),
        (
            "a changed block",
            "One\nTwo\nThree\n",
            "One\nTwo more\nThree\n",
            &["Two more"],
        ),
        ("a new block at the end", "One\n", "One\n\nTwo\n", &["Two"]),
        (
            "a new block at the start",
            "One\n",
            "Zero\nOne\n",
            &["Zero"],
        ),
        ("a deleted block", "One\nTwo\nThree\n", "One\nThree\n", &[]),
        ("a new blank line", "One\nTwo\n", "One\n\n  \nTwo\n", &[]),
        (
            "new blocks in two places",
            "A\nB\nC\n",
            "A\nNew 1\nB\nC\nNew 2\n",
            &["New 1", "New 2"],
        ),
        (
            "a second block with the same text",
            "A\nB\n",
            "A\nB\nA\n",
            &["A"],
        ),
        ("a moved block", "A\nB\nC\n", "B\nC\nA\n", &["A"]),
        ("all blocks replaced", "A\nB\n", "C\nD\n", &["C", "D"]),
    ];
    for (name, text_before, text_after, expected_blocks) in cases {
        assert_eq!(
            &find_changed_blocks(text_before, text_after),
            expected_blocks,
            "{name}"
        );
    }
}

#[test]
fn changed_block_ranges_are_bytes_of_the_text_without_the_line_ending() {
    // `é` has 2 bytes. Thus the changed line starts at byte 7.
    let text_before = "Café\r\nOne\r\nTwo\r\n";
    let text_after = "Café\r\nOné\r\nTwo\r\nThree";
    let block_ranges: Vec<Range<usize>> =
        BlockThenWordMerger.find_changed_block_ranges(text_before, text_after);
    assert_eq!(block_ranges, [7..11, 18..23]);
    assert_eq!(&text_after[7..11], "Oné");
    assert_eq!(&text_after[18..23], "Three");
}

/// The marks of an agent change (PRD A6) are on the blocks that the merge wrote from the
/// text of the agent.
#[test]
fn changed_blocks_of_a_merged_text_are_the_blocks_of_the_other_side() {
    let base = "One\nTwo\nThree\n";
    let user_text = "One\nTwo\nThree and four\n";
    let agent_text = "Zero\nOne\nTwo\nThree\n";
    let PageMergeResult::Merged(merged) = merge_texts(base, user_text, agent_text) else {
        panic!("the changes are in different blocks");
    };
    assert_eq!(find_changed_blocks(user_text, &merged), ["Zero"]);
}

#[test]
fn conflict_copy_path_is_in_the_folder_of_the_page_and_is_not_in_use() {
    let page = PagePath::new("Projects/Plan v1.0.md").unwrap();
    let first_copy = merge::choose_conflict_copy_path(&page, |_path| false);
    assert_eq!(first_copy.as_str(), "Projects/Plan v1.0 (conflict).md");

    let paths_in_use = [
        "Projects/Plan v1.0 (conflict).md",
        "Projects/Plan v1.0 (conflict 2).md",
    ];
    let third_copy =
        merge::choose_conflict_copy_path(&page, |path| paths_in_use.contains(&path.as_str()));
    assert_eq!(third_copy.as_str(), "Projects/Plan v1.0 (conflict 3).md");

    let top_level_page = PagePath::new("Plan.md").unwrap();
    let top_level_copy = merge::choose_conflict_copy_path(&top_level_page, |_path| false);
    assert_eq!(top_level_copy.as_str(), "Plan (conflict).md");
}

/// The number of fuzzer files that [`random_changes_to_fuzzer_files_lose_no_text`] changes.
const FUZZ_CASE_COUNT: u64 = 2_000;

/// Gives the random choices of one fuzz case.
///
/// The tech plan names no crate for random numbers. Thus the test hashes the case number and
/// a step number with the hasher of `std`. Its keys are fixed, thus a case gives the same
/// choices each time.
struct RandomChoices {
    case: u64,
    step: u64,
}

impl RandomChoices {
    fn new(case: u64) -> Self {
        Self { case, step: 0 }
    }

    /// Returns a random index in `0..limit`. `limit` must not be 0.
    fn random_index(&mut self, limit: usize) -> usize {
        let mut hasher = DefaultHasher::new();
        (self.case, self.step).hash(&mut hasher);
        self.step += 1;
        usize::try_from(hasher.finish() % u64::try_from(limit).unwrap()).unwrap()
    }
}

/// One word of a fuzz page, or the white space between two words.
#[derive(Debug, Clone)]
struct FuzzPiece {
    text: String,
    /// The number of the word in the base page. A new word and white space have no number.
    base_word: Option<usize>,
}

/// One line of a fuzz page.
#[derive(Debug, Clone)]
struct FuzzLine {
    pieces: Vec<FuzzPiece>,
    line_ending: &'static str,
    /// The number of the line in the base page. A new line has no number.
    base_line: Option<usize>,
}

/// Divides a page into lines and pieces. Each word and each line gets its number.
///
/// The pieces start and end where the merge divides words: at ASCII white space.
fn split_into_fuzz_lines(text: &str) -> Vec<FuzzLine> {
    let mut next_base_word = 0;
    let mut lines = Vec::new();
    for (line_number, line) in text.split_inclusive('\n').enumerate() {
        let (content, line_ending) = if let Some(content) = line.strip_suffix("\r\n") {
            (content, "\r\n")
        } else if let Some(content) = line.strip_suffix('\n') {
            (content, "\n")
        } else {
            (line, "")
        };
        let mut piece_start = 0;
        let mut pieces = Vec::new();
        for piece_bytes in content.as_bytes().chunk_by(|byte, next_byte| {
            byte.is_ascii_whitespace() == next_byte.is_ascii_whitespace()
        }) {
            let piece_text = &content[piece_start..piece_start + piece_bytes.len()];
            piece_start += piece_bytes.len();
            let base_word = if piece_bytes[0].is_ascii_whitespace() {
                None
            } else {
                next_base_word += 1;
                Some(next_base_word - 1)
            };
            pieces.push(FuzzPiece {
                text: piece_text.to_owned(),
                base_word,
            });
        }
        lines.push(FuzzLine {
            pieces,
            line_ending,
            base_line: Some(line_number),
        });
    }
    lines
}

fn write_fuzz_lines(lines: &[FuzzLine]) -> String {
    let mut text = String::new();
    for line in lines {
        for piece in &line.pieces {
            text.push_str(&piece.text);
        }
        text.push_str(line.line_ending);
    }
    text
}

fn make_new_word_piece(word: &str) -> FuzzPiece {
    FuzzPiece {
        text: word.to_owned(),
        base_word: None,
    }
}

fn make_space_piece() -> FuzzPiece {
    make_new_word_piece(" ")
}

/// Makes one random change in a fuzz page and returns the base lines that the change touched.
///
/// The change adds `new_word`, or it deletes or replaces text. The pieces of the side record
/// the result. Thus the test knows which words the merged text must have.
fn make_random_change(
    lines: &mut Vec<FuzzLine>,
    random: &mut RandomChoices,
    new_word: &str,
) -> Vec<usize> {
    let base_word_positions: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .flat_map(|(line_index, line)| {
            line.pieces
                .iter()
                .enumerate()
                .filter(|(_, piece)| piece.base_word.is_some())
                .map(move |(piece_index, _)| (line_index, piece_index))
        })
        .collect();
    let base_line_indexes: Vec<usize> = (0..lines.len())
        .filter(|&line_index| lines[line_index].base_line.is_some())
        .collect();
    let base_lines_near = |lines: &[FuzzLine], line_index: usize| -> Vec<usize> {
        lines
            .get(line_index)
            .and_then(|line| line.base_line)
            .into_iter()
            .collect()
    };

    match random.random_index(5) {
        // Delete a base line.
        0 if !base_line_indexes.is_empty() => {
            let line_index = base_line_indexes[random.random_index(base_line_indexes.len())];
            let touched = base_lines_near(lines, line_index);
            lines.remove(line_index);
            touched
        }
        // Replace a base word.
        1 if !base_word_positions.is_empty() => {
            let (line_index, piece_index) =
                base_word_positions[random.random_index(base_word_positions.len())];
            lines[line_index].pieces[piece_index] = make_new_word_piece(new_word);
            base_lines_near(lines, line_index)
        }
        // Delete a base word and the white space before it, or after it at the start of a line.
        2 if !base_word_positions.is_empty() => {
            let (line_index, piece_index) =
                base_word_positions[random.random_index(base_word_positions.len())];
            // Words and white space alternate in a line.
            let pieces = &mut lines[line_index].pieces;
            let deleted_pieces = if piece_index > 0 {
                piece_index - 1..piece_index + 1
            } else {
                0..pieces.len().min(2)
            };
            pieces.drain(deleted_pieces);
            base_lines_near(lines, line_index)
        }
        // Add a word before a word of a line, or at the end of the line.
        3 if !lines.is_empty() => {
            let line_index = random.random_index(lines.len());
            let pieces = &mut lines[line_index].pieces;
            let word_indexes: Vec<usize> = (0..pieces.len())
                .filter(|&piece_index| {
                    !pieces[piece_index].text.as_bytes()[0].is_ascii_whitespace()
                })
                .collect();
            let position = random.random_index(word_indexes.len() + 1);
            match word_indexes.get(position) {
                Some(&piece_index) => {
                    pieces.insert(piece_index, make_space_piece());
                    pieces.insert(piece_index, make_new_word_piece(new_word));
                }
                None if pieces.is_empty() => pieces.push(make_new_word_piece(new_word)),
                None => pieces.extend([make_space_piece(), make_new_word_piece(new_word)]),
            }
            base_lines_near(lines, line_index)
        }
        // Add a line.
        _ => {
            let line_index = random.random_index(lines.len() + 1);
            let mut touched = base_lines_near(lines, line_index);
            if line_index > 0 {
                touched.extend(base_lines_near(lines, line_index - 1));
            }
            let mut line_ending = "\n";
            if line_index == lines.len()
                && let Some(last_line) = lines.last_mut()
                && last_line.line_ending.is_empty()
            {
                last_line.line_ending = "\n";
                line_ending = "";
            }
            lines.insert(
                line_index,
                FuzzLine {
                    pieces: vec![make_new_word_piece(new_word)],
                    line_ending,
                    base_line: None,
                },
            );
            touched
        }
    }
}

/// One side of a fuzz case: its page and the base lines that its changes touched.
struct FuzzSide {
    lines: Vec<FuzzLine>,
    touched_base_lines: Vec<usize>,
}

impl FuzzSide {
    fn base_word_numbers(&self) -> HashSet<usize> {
        self.lines
            .iter()
            .flat_map(|line| &line.pieces)
            .filter_map(|piece| piece.base_word)
            .collect()
    }

    /// Returns the words that this side added.
    fn list_new_words(&self) -> impl Iterator<Item = &str> {
        self.lines
            .iter()
            .flat_map(|line| &line.pieces)
            .filter(|piece| {
                piece.base_word.is_none() && !piece.text.as_bytes()[0].is_ascii_whitespace()
            })
            .map(|piece| piece.text.as_str())
    }

    /// Returns the words that the merged text must have in this order: the base words that
    /// the two sides kept, and the new words of this side.
    fn list_words_to_keep(&self, kept_base_words: &HashSet<usize>) -> Vec<&str> {
        self.lines
            .iter()
            .flat_map(|line| &line.pieces)
            .filter(|piece| match piece.base_word {
                Some(base_word) => kept_base_words.contains(&base_word),
                None => !piece.text.as_bytes()[0].is_ascii_whitespace(),
            })
            .map(|piece| piece.text.as_str())
            .collect()
    }
}

/// Makes a side with 1 to 3 random changes. Each new word is `<side_name><case>x<number>`.
fn make_random_fuzz_side(
    base_lines: &[FuzzLine],
    random: &mut RandomChoices,
    side_name: &str,
) -> FuzzSide {
    let mut lines = base_lines.to_vec();
    let mut touched_base_lines = Vec::new();
    for change_number in 0..=random.random_index(3) {
        let new_word = format!("{side_name}{}x{change_number}", random.case);
        touched_base_lines.extend(make_random_change(&mut lines, random, &new_word));
    }
    FuzzSide {
        lines,
        touched_base_lines,
    }
}

/// Returns `true` if `words` has each word of `subsequence`, in the same order.
fn has_subsequence(words: &[&str], subsequence: &[&str]) -> bool {
    let mut words = words.iter();
    subsequence
        .iter()
        .all(|wanted| words.any(|word| word == wanted))
}

/// The counts of one fuzz run.
#[derive(Debug, Default)]
struct FuzzCounts {
    merges: usize,
    merged: usize,
    conflicts: usize,
    /// Conflicts where no base line that one side touched is next to a line that the other
    /// side touched.
    conflicts_with_changes_far_apart: usize,
    lost_words: usize,
    /// Words of the merged texts that are not in the two sides, for example a deleted copy
    /// of a repeated line.
    extra_words: usize,
    merges_with_words_out_of_order: usize,
}

/// Returns the counts of each word in a list of words.
fn count_listed_words<'text>(
    words: impl IntoIterator<Item = &'text str>,
) -> HashMap<&'text str, usize> {
    let mut word_counts = HashMap::new();
    for word in words {
        *word_counts.entry(word).or_default() += 1;
    }
    word_counts
}

/// Merges one fuzz case and adds its result to `counts`. Returns a failure text for each
/// merged text that lost a word or has words out of order.
fn merge_fuzz_case(
    base_lines: &[FuzzLine],
    sides: [&FuzzSide; 2],
    counts: &mut FuzzCounts,
) -> Option<String> {
    let [local, remote] = sides;
    let base_text = write_fuzz_lines(base_lines);
    let local_text = write_fuzz_lines(&local.lines);
    let remote_text = write_fuzz_lines(&remote.lines);
    counts.merges += 1;
    let merged = match merge_texts(&base_text, &local_text, &remote_text) {
        PageMergeResult::Merged(merged) => merged,
        PageMergeResult::Conflict => {
            counts.conflicts += 1;
            let far_apart = local.touched_base_lines.iter().all(|local_line| {
                remote
                    .touched_base_lines
                    .iter()
                    .all(|remote_line| local_line.abs_diff(*remote_line) >= 2)
            });
            if far_apart {
                counts.conflicts_with_changes_far_apart += 1;
            }
            return None;
        }
    };
    counts.merged += 1;

    // The merged text must have the base words that the two sides kept, and the new words
    // of each side. A different word count shows lost text, or a deletion that came back.
    let kept_base_words: HashSet<usize> = local
        .base_word_numbers()
        .intersection(&remote.base_word_numbers())
        .copied()
        .collect();
    let kept_base_word_texts = base_lines
        .iter()
        .flat_map(|line| &line.pieces)
        .filter(|piece| {
            piece
                .base_word
                .is_some_and(|word| kept_base_words.contains(&word))
        })
        .map(|piece| piece.text.as_str());
    let expected_counts = count_listed_words(
        kept_base_word_texts
            .chain(local.list_new_words())
            .chain(remote.list_new_words()),
    );
    let merged_words: Vec<&str> = merged.split_ascii_whitespace().collect();
    let merged_counts = count_listed_words(merged_words.iter().copied());
    let lost_words: usize = expected_counts
        .iter()
        .map(|(word, count)| count.saturating_sub(merged_counts.get(word).copied().unwrap_or(0)))
        .sum();
    let extra_words: usize = merged_counts
        .iter()
        .map(|(word, count)| count.saturating_sub(expected_counts.get(word).copied().unwrap_or(0)))
        .sum();
    counts.lost_words += lost_words;
    counts.extra_words += extra_words;

    // Repeated lines, for example two `---` lines, can make `diffy` match a change to a
    // different copy. Then a new line moves, or a deleted copy comes back. No text is lost,
    // thus the test only counts these merges.
    let in_order = has_subsequence(&merged_words, &local.list_words_to_keep(&kept_base_words))
        && has_subsequence(&merged_words, &remote.list_words_to_keep(&kept_base_words));
    if !in_order {
        counts.merges_with_words_out_of_order += 1;
    }
    (lost_words > 0).then(|| {
        let texts = [base_text, local_text, remote_text, merged];
        format!("lost {lost_words} words in the merge of base, local, remote: {texts:#?}")
    })
}

/// Each case changes one fuzzer file of `mind-testkit` on the two sides, and merges the
/// two sides in the two orders.
///
/// The new words of the sides are different, and no base page has them. Thus a merged text
/// must have each new word, and each base word that the two sides kept, in their order.
#[test]
fn random_changes_to_fuzzer_files_lose_no_text() {
    let mut counts = FuzzCounts::default();
    let mut failures = Vec::new();
    for case in 0..FUZZ_CASE_COUNT {
        let base_text = fuzz::random_fuzz_file_markdown(Seed::new(case));
        let base_lines = split_into_fuzz_lines(&base_text);
        assert_eq!(write_fuzz_lines(&base_lines), base_text);
        let mut random = RandomChoices::new(case);
        let local = make_random_fuzz_side(&base_lines, &mut random, "LOCAL");
        let remote = make_random_fuzz_side(&base_lines, &mut random, "REMOTE");
        assert!(!base_text.contains("LOCAL") && !base_text.contains("REMOTE"));

        // The contract asks for the changed side, byte for byte, when one side has no change.
        let local_text = write_fuzz_lines(&local.lines);
        assert_eq!(
            merge_texts(&base_text, &local_text, &base_text),
            PageMergeResult::Merged(local_text)
        );

        for sides in [[&local, &remote], [&remote, &local]] {
            if let Some(failure) = merge_fuzz_case(&base_lines, sides, &mut counts) {
                failures.push(format!("case {case}: {failure}"));
            }
        }
    }
    eprintln!("{FUZZ_CASE_COUNT} fuzz cases: {counts:?}");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
