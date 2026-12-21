//! What: This file is responsible for the undo history of a document. It keeps the groups of ops.
//! ⌘Z undoes a group and ⇧⌘Z does it again.
//! Why: one user action, such as a paste over a selection, is many ops, and ⌘Z must undo all
//! of them. Fast typing is many actions, and ⌘Z must undo the typed text as one, as in TextEdit.
//! How: the note gives each op that it does to `push`. When the action ends, `close` makes its
//! ops one group. A typing action in one block within `TYPING_GAP` of the typing before it goes
//! into the same group. Each op has an exact inverse, thus an undo does the inverses of a group
//! in the opposite order. A new action removes the groups that an undo took back.

use std::time::{Duration, Instant};

use crate::{BlockId, Op};

/// The longest pause in fast typing. Typing after a longer pause starts a new group.
const TYPING_GAP: Duration = Duration::from_secs(1);

/// One group of ops that one undo removes.
#[derive(Debug)]
struct Group {
    /// The ops, in the order that they were done.
    ops: Vec<Op>,
    /// When the group only typed text in one block: the block, and the time of the last
    /// typing. Typing in the same block soon after goes into this group.
    typing: Option<(BlockId, Instant)>,
}

/// The undo history of a document.
#[derive(Debug, Default)]
pub struct History {
    /// The groups that undo can remove, the last at the end.
    done: Vec<Group>,
    /// The groups that undo removed, which redo can do again, the last undo at the end.
    undone: Vec<Vec<Op>>,
    /// The ops of the action that did not end yet.
    open: Vec<Op>,
}

impl History {
    /// Adds `op`, which the document did, to the current action. Returns true when it starts
    /// the action: then the caller must `close` it when the action ends.
    pub fn push(&mut self, op: Op) -> bool {
        self.undone.clear();
        let starts = self.open.is_empty();
        add(&mut self.open, op);
        starts
    }

    /// Ends the current action at `now`, and makes its ops a group, or adds them to the last
    /// group when both only typed in the same block with no long pause.
    pub fn close(&mut self, now: Instant) {
        if self.open.is_empty() {
            return;
        }
        let ops = std::mem::take(&mut self.open);
        let typing = typing_block(&ops).map(|block| (block, now));
        if let (Some((block, _)), Some(last)) = (typing, self.done.last_mut())
            && let Some((last_block, at)) = last.typing
            && last_block == block
            && now.saturating_duration_since(at) < TYPING_GAP
        {
            for op in ops {
                add(&mut last.ops, op);
            }
            last.typing = typing;
            return;
        }
        self.done.push(Group { ops, typing });
    }

    /// Takes back the last group, and returns the ops that undo it, in their order. `None`
    /// when no group is left.
    pub fn undo(&mut self) -> Option<Vec<Op>> {
        self.close_for_undo();
        let group = self.done.pop()?;
        let inverse = group.ops.iter().rev().map(Op::inverse).collect();
        self.undone.push(group.ops);
        Some(inverse)
    }

    /// Does the last undone group again, and returns its ops, in their order. `None` when no
    /// undo is left to take back.
    pub fn redo(&mut self) -> Option<Vec<Op>> {
        self.close_for_undo();
        let ops = self.undone.pop()?;
        // Typing after a redo starts a new group.
        self.done.push(Group {
            ops: ops.clone(),
            typing: None,
        });
        Some(ops)
    }

    /// Makes an action that did not end a group of its own, thus undo and redo see it.
    fn close_for_undo(&mut self) {
        if !self.open.is_empty() {
            let ops = std::mem::take(&mut self.open);
            self.done.push(Group { ops, typing: None });
        }
    }
}

/// Adds `op` to `ops`. Text typed right after the text of the last op, or removed right before
/// it, joins that op, thus fast typing keeps one op, not one for each character. The joined
/// op has the same exact inverse.
fn add(ops: &mut Vec<Op>, op: Op) {
    match (ops.last_mut(), op) {
        (
            Some(Op::InsertText {
                block,
                at,
                text,
                spans,
            }),
            Op::InsertText {
                block: new_block,
                at: new_at,
                text: new,
                spans: new_spans,
            },
        ) if *block == new_block && new_at == *at + text.len() => {
            spans.append(text.len(), &new_spans, new.len());
            text.push_str(&new);
        }
        (
            Some(Op::DeleteText {
                block,
                at,
                text,
                spans,
            }),
            Op::DeleteText {
                block: new_block,
                at: new_at,
                text: new,
                spans: mut new_spans,
            },
        ) if *block == new_block && new_at + new.len() == *at => {
            new_spans.append(new.len(), spans, text.len());
            *spans = new_spans;
            text.insert_str(0, &new);
            *at = new_at;
        }
        (_, op) => ops.push(op),
    }
}

/// The block of `ops` when they only put text into one block or remove text from it.
fn typing_block(ops: &[Op]) -> Option<BlockId> {
    let block = ops.first()?.block();
    ops.iter()
        .all(|op| {
            matches!(op, Op::InsertText { .. } | Op::DeleteText { .. }) && op.block() == block
        })
        .then_some(block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Block, BlockKind, BlockSelection, Caret, Colour, Document, InlineStyle, Mark, Marks,
        Selection, Span, Spans, format, outline, shortcut,
    };
    use std::sync::Arc;

    /// A small random number generator, thus the test needs no crate and gives the same
    /// numbers each run.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % n.max(1)
        }

        /// A random caret at a character boundary of `document`.
        fn caret(&mut self, document: &Document) -> Caret {
            let block = self.below(document.blocks().len());
            let text = document.blocks()[block].text();
            let boundaries: Vec<_> = text
                .char_indices()
                .map(|(offset, _)| offset)
                .chain([text.len()])
                .collect();
            Caret::new(block, boundaries[self.below(boundaries.len())])
        }
    }

    /// Fast typing is one op in the history, and its undo removes all the typed text.
    #[test]
    fn typed_text_is_one_op() {
        let block = BlockId::new();
        let mut document = Document::new(vec![Block::new(block, "ab".to_owned())]);
        let mut history = History::default();
        let start = Instant::now();
        // "hello" typed after "a", one key at a time, then two Backspaces.
        let mut ops: Vec<Op> = "hello"
            .char_indices()
            .map(|(index, letter)| Op::InsertText {
                block,
                at: 1 + index,
                text: letter.to_string(),
                spans: Spans::default(),
            })
            .collect();
        ops.push(Op::DeleteText {
            block,
            at: 5,
            text: "o".to_owned(),
            spans: Spans::default(),
        });
        ops.push(Op::DeleteText {
            block,
            at: 4,
            text: "l".to_owned(),
            spans: Spans::default(),
        });
        for (key, op) in ops.into_iter().enumerate() {
            document.apply(&op);
            history.push(op);
            history.close(start + Duration::from_millis(100 * key as u64));
        }
        assert_eq!(document.blocks()[0].text(), "ahelb");
        assert_eq!(history.done.len(), 1);
        assert_eq!(history.done[0].ops.len(), 2, "{:?}", history.done[0].ops);
        let undo = history.undo().unwrap();
        undo.iter().for_each(|op| _ = document.apply(op));
        assert_eq!(document.blocks()[0].text(), "ab");
    }

    /// True when the first block has depth 0, and each block is at most one level deeper than
    /// the block before it.
    fn obeys_depth_rules(document: &Document) -> bool {
        let depths: Vec<_> = document.blocks().iter().map(Block::depth).collect();
        depths[0] == 0 && depths.windows(2).all(|pair| pair[1] <= pair[0] + 1)
    }

    /// True when each span of each block ends inside its text, at a character boundary.
    fn spans_fit(document: &Document) -> bool {
        document.blocks().iter().all(|block| {
            let (text, mut end) = (block.text(), 0);
            block.spans().iter().all(|span| {
                let fits = span.range.start >= end && text.get(span.range.clone()).is_some();
                end = span.range.end;
                fits
            })
        })
    }

    /// Unit test 3: random edits in random groups, then undo of all gives the first document,
    /// and redo of all gives the last. The blocks have kinds and depths, and the edits also
    /// split blocks into new items, change kinds, indent blocks with their children, copy and
    /// remove whole blocks, and move them, also as a block selection, thus an undo must give
    /// back each kind, depth, block, and place. The text has styles, and typed text gets the
    /// style before it, thus an undo must also give back each style. The style keys also change the styles.
    #[test]
    fn undo_of_all_gives_the_first_document() {
        let words = ["a", "é", "👍🏽", "word ", "x\ny", "", "\n"];
        let bold = InlineStyle {
            marks: Marks::default().with(Mark::Bold),
            ..InlineStyle::default()
        };
        let link = InlineStyle {
            highlight: Colour::Yellow,
            link: Some(Arc::from("https://example.com")),
            ..InlineStyle::default()
        };
        let span = |range, style: &InlineStyle| Span {
            range,
            style: style.clone(),
        };
        for seed in 0..200 {
            let mut random = Random(seed);
            let texts = [
                ("One é", BlockKind::Heading2, 0),
                ("", BlockKind::Todo { checked: true }, 1),
                ("Two 👍🏽 three", BlockKind::NumberedItem, 2),
            ];
            // "One é" has a bold "One" and a link on "é". "Two 👍🏽 three" has a bold "Two".
            let styles = [
                vec![span(0..3, &bold), span(4..6, &link)],
                vec![],
                vec![span(0..3, &bold)],
            ];
            let blocks = std::array::from_fn::<_, 3, _>(|index| {
                let (text, kind, depth) = texts[index];
                Block::new(BlockId::new(), text.to_owned())
                    .with_spans(Spans::from_spans(styles[index].clone()).unwrap())
                    .with_kind(kind, depth)
            });
            let first = Document::new(blocks.to_vec());
            let mut document = first.clone();
            let mut history = History::default();
            let mut now = Instant::now();
            for _ in 0..30 {
                let anchor = random.caret(&document);
                let head = random.caret(&document);
                let selection = Selection { anchor, head };
                // The blocks of a block selection, or one block with its children.
                let blocks = BlockSelection {
                    anchor: anchor.block,
                    head: head.block,
                }
                .range(&document);
                let case = random.below(12);
                let legal_before = obeys_depth_rules(&document);
                let ops = match case {
                    0 => selection.delete(&document).unwrap_or_default(),
                    // A drag of the blocks to a random place and depth.
                    9 => {
                        let at = random.below(document.blocks().len() + 1);
                        outline::drop_depths(&document, blocks.clone(), at)
                            .and_then(|depths| {
                                let depth = depths.start() + random.below(3) as u8;
                                outline::move_to(&document, blocks, at, depth)
                            })
                            .into_iter()
                            .collect()
                    }
                    // ⌘B, the other style keys, and the colour menu, also over many blocks.
                    11 => {
                        let mark = Mark::ALL[random.below(Mark::ALL.len())];
                        let colour = Colour::ALL[random.below(Colour::ALL.len())];
                        match random.below(3) {
                            0 => format::toggle_mark(&document, selection, mark),
                            1 => format::paint(&document, selection, format::Paint::Text(colour)),
                            _ => format::paint(
                                &document,
                                selection,
                                format::Paint::Highlight(colour),
                            ),
                        }
                        .into_iter()
                        .collect()
                    }
                    // ⇧⌘↑ or ⇧⌘↓.
                    10 => outline::move_step(&document, blocks, random.below(2) == 0)
                        .into_iter()
                        .collect(),
                    // Duplicate and Delete in the menu of the block handle.
                    // The copies keep the styles of their blocks.
                    7 => {
                        let op = outline::duplicate(&document, head.block);
                        let Op::InsertBlocks { blocks: copies, .. } = &op else {
                            unreachable!()
                        };
                        let blocks =
                            &document.blocks()[outline::with_children(&document, head.block)];
                        assert!(
                            copies
                                .iter()
                                .zip(blocks)
                                .all(|(a, b)| a.spans() == b.spans())
                        );
                        vec![op]
                    }
                    8 => outline::remove(&document, blocks),
                    // Tab or ⇧Tab, which moves the children with the blocks.
                    6 => {
                        let by = [1, -1][random.below(2)];
                        outline::indent(&document, blocks, by).into_iter().collect()
                    }
                    // A pick in the slash menu, also of a divider after some text.
                    5 => {
                        let start = match anchor.block == head.block {
                            true => anchor.offset.min(head.offset),
                            false => 0,
                        };
                        let kind = BlockKind::ALL[random.below(BlockKind::ALL.len())];
                        shortcut::turn_into(&document, head.block, start..head.offset, kind).0
                    }
                    // Turn into on a block selection.
                    3 => {
                        let kind = BlockKind::ALL[random.below(BlockKind::ALL.len())];
                        let selection = BlockSelection {
                            anchor: anchor.block,
                            head: head.block,
                        };
                        selection.turn_into(&document, kind).into_iter().collect()
                    }
                    4 => {
                        let block = &document.blocks()[head.block];
                        vec![Op::SplitBlock {
                            block: block.id(),
                            at: head.offset,
                            new: BlockId::new(),
                            kind: block.kind().after_enter(),
                            depth: block.depth(),
                        }]
                    }
                    1 => selection
                        .paste(words[random.below(words.len())], &document)
                        .map(|(ops, _)| ops)
                        .unwrap_or_default(),
                    _ => {
                        let data = &document.blocks()[head.block];
                        let block = data.id();
                        let op = if head.offset > 0 && random.below(2) == 0 {
                            let text = &data.text()[..head.offset];
                            let start = text.char_indices().last().map_or(0, |(at, _)| at);
                            Op::DeleteText {
                                block,
                                at: start,
                                text: text[start..].to_owned(),
                                spans: data.spans().slice(start..head.offset),
                            }
                        } else {
                            let style = data.spans().style_before(head.offset).typed();
                            // A caller can also give a span that is longer than the text.
                            let len = 1 + random.below(3) * random.below(4);
                            Op::InsertText {
                                block,
                                at: head.offset,
                                text: "k".to_owned(),
                                spans: Spans::whole(len, style),
                            }
                        };
                        vec![op]
                    }
                };
                for op in ops {
                    document.apply(&op);
                    assert!(spans_fit(&document), "seed {seed}: {op:?}");
                    history.push(op);
                }
                // An action of the depth rules keeps them, also a delete or a paste over many
                // blocks. Only a page that obeyed them before counts.
                if matches!(case, 0 | 1 | 3 | 6..=10) && legal_before {
                    assert!(obeys_depth_rules(&document), "seed {seed}");
                }
                now += Duration::from_millis(random.below(1500) as u64);
                history.close(now);
            }
            let last = document.clone();
            while let Some(ops) = history.undo() {
                ops.iter().for_each(|op| _ = document.apply(op));
                assert!(spans_fit(&document), "seed {seed}: undo");
            }
            assert_eq!(document, first, "seed {seed}: undo");
            while let Some(ops) = history.redo() {
                ops.iter().for_each(|op| _ = document.apply(op));
                assert!(spans_fit(&document), "seed {seed}: redo");
            }
            assert_eq!(document, last, "seed {seed}: redo");
        }
    }
}
