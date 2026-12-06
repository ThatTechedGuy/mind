//! Speed test of the operations: one key on a page of 10,000 blocks.
//!
//! The limit of task 1.3 is 0.1 ms for one key. Each case times only the key. The undo after
//! the key is not in the time. It gives the page before the key, thus each key sees the same page.
//!
//! The page has 10,000 top-level text blocks. Each block is one line of the generated mixed
//! page, as plain text. The bench does not read the Markdown, because the Markdown module is a
//! different task. A flat list is the worst case for the operations: the list of the key is
//! the longest, and an insert moves the most blocks.

use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group, criterion_main};
use mind_core::contract::blocks::{Block, BlockContent, BlockKey, BlockKeySource};
use mind_core::contract::inlines::{InlineMark, InlineMarkRange, InlineText};
use mind_core::contract::operations::{BlockPosition, Operation, UndoGrouping};
use mind_core::contract::page_editing::OpenPageEditor;
use mind_core::contract::pages::Page;
use mind_core::ops::OpenPage;
use mind_testkit::Seed;
use mind_testkit::page::{self, BlockCount};

/// The index of the block that gets the keys: the middle of the page.
const KEY_BLOCK_INDEX: usize = 5_000;

/// The number of blocks that a paste puts above the block of the key.
const PASTED_BLOCK_COUNT: usize = 1_000;

/// The block of the keys, and the offsets in its text.
#[derive(Debug, Clone, Copy)]
struct KeyBlock {
    key: BlockKey,
    /// The start of the character before the middle of the text.
    character_before_middle: usize,
    /// A character boundary in the middle of the text.
    middle: usize,
    /// The length of the text.
    end: usize,
}

/// Returns the speed test page and the block in its middle.
///
/// The block in the middle has a bold mark on each second word.
fn make_speed_test_page(block_keys: &BlockKeySource) -> (Page, KeyBlock) {
    let markdown = page::random_mixed_page_markdown(BlockCount::SPEED_TEST, Seed::new(1));
    let body = markdown
        .splitn(3, "---\n")
        .nth(2)
        .expect("the generated page has properties between two lines of ---");
    let mut blocks: Vec<Block> = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(BlockCount::SPEED_TEST.get())
        .map(|line| make_text_block(block_keys.make_block_key(), line))
        .collect();
    assert_eq!(blocks.len(), BlockCount::SPEED_TEST.get());

    let key_block = &mut blocks[KEY_BLOCK_INDEX];
    let BlockContent::Text(text) = key_block.content() else {
        unreachable!("the bench makes only text blocks");
    };
    let text = text.text().to_owned();
    let middle = find_character_start_before(&text, text.len() / 2 + 1);
    let found_key_block = KeyBlock {
        key: key_block.key(),
        character_before_middle: find_character_start_before(&text, middle),
        middle,
        end: text.len(),
    };
    *key_block.content_mut() = BlockContent::Text(mark_each_second_word(text));
    (Page::new(None, blocks), found_key_block)
}

fn make_text_block(key: BlockKey, text: &str) -> Block {
    Block::new(key, BlockContent::Text(InlineText::from_plain_text(text)))
}

/// Returns the start of the last character that starts before `offset`.
fn find_character_start_before(text: &str, offset: usize) -> usize {
    (0..offset)
        .rev()
        .find(|&start| text.is_char_boundary(start))
        .expect("the text has a character before the offset")
}

/// Returns the text with a bold mark on each second word.
fn mark_each_second_word(text: String) -> InlineText {
    let mut mark_ranges = Vec::new();
    let mut word_start = 0;
    for (word_index, word) in text.split(' ').enumerate() {
        if word_index % 2 == 1 && !word.is_empty() {
            let byte_range = word_start..word_start + word.len();
            mark_ranges.push(InlineMarkRange::new(byte_range, InlineMark::Bold));
        }
        word_start += word.len() + 1;
    }
    InlineText::new(text, mark_ranges).expect("each word is in the text")
}

/// Applies `operations` one time for each iteration and returns the time of the apply calls.
///
/// `prepare` runs before each apply and returns its number of undo steps. After the time
/// stops, undo removes the steps of `prepare` and of the apply.
fn time_each_apply(
    open_page: &mut OpenPage,
    iterations: u64,
    prepare: impl Fn(&mut OpenPage) -> usize,
    operations: &[Operation],
) -> Duration {
    let mut total_time = Duration::ZERO;
    for _ in 0..iterations {
        let prepared_steps = prepare(open_page);
        let operations = operations.to_vec();
        let start = Instant::now();
        let changes = open_page.apply_operations(black_box(operations), UndoGrouping::StartNewStep);
        total_time += start.elapsed();
        changes.expect("the bench gives valid operations");
        for _ in 0..=prepared_steps {
            open_page.undo_last_step();
        }
    }
    total_time
}

/// Prepares nothing before a key.
fn prepare_nothing(_: &mut OpenPage) -> usize {
    0
}

/// Times each key on the page with no change before it.
fn time_keys(criterion: &mut Criterion) {
    let block_keys = BlockKeySource::new();
    let (page, key_block) = make_speed_test_page(&block_keys);
    let mut open_page = OpenPage::new(page);
    let new_block = block_keys.make_block_key();
    let type_letter = Operation::InsertText {
        block: key_block.key,
        byte_offset: key_block.middle,
        text: String::from("e"),
    };
    let keys = [
        ("type one letter", vec![type_letter.clone()]),
        (
            "Backspace",
            vec![Operation::DeleteText {
                block: key_block.key,
                byte_range: key_block.character_before_middle..key_block.middle,
            }],
        ),
        (
            "Enter: split the block",
            vec![
                Operation::DeleteText {
                    block: key_block.key,
                    byte_range: key_block.middle..key_block.end,
                },
                Operation::InsertBlocks {
                    position: BlockPosition::at_top_level(KEY_BLOCK_INDEX + 1),
                    blocks: vec![make_text_block(new_block, "the text after the caret")],
                },
            ],
        ),
        (
            "Enter at the top of the page",
            vec![Operation::InsertBlocks {
                position: BlockPosition::at_top_level(0),
                blocks: vec![make_text_block(new_block, "")],
            }],
        ),
    ];

    let mut group = criterion.benchmark_group("one key on 10,000 blocks");
    for (name, operations) in keys {
        group.bench_function(name, |bencher| {
            bencher.iter_custom(|iterations| {
                time_each_apply(&mut open_page, iterations, prepare_nothing, &operations)
            });
        });
    }
    group.bench_function("undo of one letter", |bencher| {
        bencher.iter_custom(|iterations| {
            let mut total_time = Duration::ZERO;
            for _ in 0..iterations {
                open_page
                    .apply_operations(vec![type_letter.clone()], UndoGrouping::StartNewStep)
                    .expect("the letter is a valid operation");
                let start = Instant::now();
                let changes = open_page.undo_last_step();
                total_time += start.elapsed();
                black_box(changes);
            }
            total_time
        });
    });
    group.finish();

    time_key_after_paste(criterion, &block_keys, &mut open_page, key_block);
}

/// Times one letter after a paste of 1,000 blocks above its block.
///
/// The paste makes the stored index of each later block old. The letter is the first operation
/// that searches for its block. This is the worst case of the block index.
fn time_key_after_paste(
    criterion: &mut Criterion,
    block_keys: &BlockKeySource,
    open_page: &mut OpenPage,
    key_block: KeyBlock,
) {
    let pasted_blocks: Vec<Block> = (0..PASTED_BLOCK_COUNT)
        .map(|_| make_text_block(block_keys.make_block_key(), "Pasted line."))
        .collect();
    // An empty insert changes nothing, but it corrects the stored index of the block.
    // Without it, the undo of the last paste leaves an index that the next paste makes true.
    let correct_stored_index = Operation::InsertText {
        block: key_block.key,
        byte_offset: 0,
        text: String::new(),
    };
    let paste_above = |open_page: &mut OpenPage| {
        let paste = Operation::InsertBlocks {
            position: BlockPosition::at_top_level(0),
            blocks: pasted_blocks.clone(),
        };
        open_page
            .apply_operations(
                vec![correct_stored_index.clone(), paste],
                UndoGrouping::StartNewStep,
            )
            .expect("the pasted blocks have new keys");
        1
    };
    let operations = [Operation::InsertText {
        block: key_block.key,
        byte_offset: key_block.middle,
        text: String::from("e"),
    }];

    let mut group = criterion.benchmark_group("one key on 10,000 blocks, after a paste");
    // The paste and its undo are not in the time, but they make each iteration slow.
    group.warm_up_time(Duration::from_millis(200));
    group.measurement_time(Duration::from_millis(50));
    group.bench_function("type one letter below 1,000 pasted blocks", |bencher| {
        bencher.iter_custom(|iterations| {
            time_each_apply(open_page, iterations, paste_above, &operations)
        });
    });
    group.finish();
}

criterion_group!(benches, time_keys);
criterion_main!(benches);
