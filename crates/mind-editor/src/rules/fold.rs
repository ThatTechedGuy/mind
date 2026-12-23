//! What: This file is responsible for the blocks that show. A closed toggle or toggle heading
//! hides its children. A tabs block hides its tabs and the blocks of each tab that is not
//! active. The file also has the ops that show a hidden block, and the place of a new block that
//! Enter makes in a toggle.
//! Why: the page stays one flat list, and the kind of a block holds its open state and its
//! active tab. Thus the Mac app and the iPhone app must find the same blocks that show, and
//! Enter must put a new block at the same place, outside the hidden blocks.
//! How: `shown` walks the page one time. At a block that hides its children, it jumps to the
//! part of them that shows, from `Document::shown_children`: past all of them for a closed
//! toggle, or to the blocks of the active tab. A stack keeps the end of each active tab that
//! the walk is in, and at that end the walk jumps past the other tabs. Thus each block costs
//! one step, and a hidden block costs none. `reveal` opens each toggle and each tab around a block.
//! `enter` gives the ops of Enter in a toggle.
//! In an open toggle, the new block is its first child. In a closed toggle, the new block is
//! the next toggle after the hidden blocks: a split, and then a move of the new block. These
//! are ops of today, thus undo and the save need no change. A toggle heading obeys the same
//! rules, but after a closed toggle heading the new block is a paragraph, as after a heading.

use crate::{BlockId, BlockKind, Caret, Document, Op, rules::tabs};

/// The indexes of the blocks that show, in the order of the page. A block does not show when a
/// block before it, of which it is a child, hides it. `Document::shown_block` gives the same
/// answer for one block, with a walk back.
pub fn shown(document: &Document) -> Vec<usize> {
    let blocks = document.blocks();
    let mut shown = Vec::with_capacity(blocks.len());
    // For each active tab that the walk is in: the end of its blocks, and the end of its tabs
    // block.
    let mut tabs: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < blocks.len() {
        if let Some(&(tab_end, tabs_end)) = tabs.last()
            && at >= tab_end
        {
            tabs.pop();
            at = at.max(tabs_end);
            continue;
        }
        shown.push(at);
        at = match blocks[at].kind().hides_children() {
            false => at + 1,
            true => {
                let part = document.shown_children(at);
                if !part.is_empty() {
                    tabs.push((part.end, document.children_end(at)));
                }
                part.start
            }
        };
    }
    shown
}

/// The ops that show block `index`: they open each closed toggle that hides it, and pick each tab
/// that it is in. A tab shows when it is the active tab. No ops when the block shows.
pub fn reveal(document: &Document, index: usize) -> Vec<Op> {
    let blocks = document.blocks();
    let mut ops = Vec::new();
    // As `Document::shown_block`, the walk goes back over the parents of the block.
    let mut parents_under = blocks[index].depth();
    for (at, block) in blocks[..index].iter().enumerate().rev() {
        if parents_under == 0 {
            break;
        }
        if block.depth() >= parents_under {
            continue;
        }
        parents_under = block.depth();
        if block.kind().open() == Some(false) {
            ops.push(Op::SetKinds {
                block: block.id(),
                from: vec![block.kind()],
                to: vec![block.kind().with_open(true)],
            });
        } else if block.kind().active_tab().is_some() {
            let number = document.tabs(at).iter().rposition(|&tab| tab <= index);
            ops.extend(number.and_then(|number| tabs::pick(document, at, number)));
        }
    }
    ops
}

/// The ops of Enter at `caret` in a toggle or a toggle heading with text after the start, and
/// the caret after them. `None` for the other blocks, and at the start of a text that is not
/// empty: there Enter puts an empty block above, as for a list item or a heading.
///
/// In an open toggle, the text after the caret goes into a new paragraph, the first child of
/// the toggle. In a closed toggle, it goes into a new block after the hidden children, which
/// stay with the first toggle. The new block is a closed toggle after a toggle, and a
/// paragraph after a toggle heading.
pub fn enter(document: &Document, caret: Caret) -> Option<(Vec<Op>, Caret)> {
    let block = &document.blocks()[caret.block];
    let open = block.kind().open()?;
    if caret.offset == 0 && !block.text().is_empty() {
        return None;
    }
    let new = BlockId::new();
    let (kind, depth) = match open {
        true => (BlockKind::Paragraph, block.depth() + 1),
        false => (block.kind().after_enter(), block.depth()),
    };
    let mut ops = vec![Op::SplitBlock {
        block: block.id(),
        at: caret.offset,
        new,
        kind,
        depth,
    }];
    if open {
        return Some((ops, Caret::new(caret.block + 1, 0)));
    }
    // The index after the hidden children, before the split.
    let end = document.children_end(caret.block);
    if end > caret.block + 1 {
        ops.push(Op::MoveBlocks {
            block: new,
            count: 1,
            from: Some(block.id()),
            after: Some(document.blocks()[end - 1].id()),
            by: 0,
        });
    }
    Some((ops, Caret::new(end, 0)))
}

#[cfg(test)]
mod tests {
    use super::{enter, reveal, shown};
    use crate::{Block, BlockId, BlockKind, BlockSelection, Caret, Document, outline};

    /// A document of blocks with these texts, kinds, and depths.
    fn document(blocks: &[(&str, BlockKind, u8)]) -> Document {
        Document::new(
            blocks
                .iter()
                .map(|(text, kind, depth)| {
                    Block::new(BlockId::new(), (*text).to_owned()).with_kind(*kind, *depth)
                })
                .collect(),
        )
    }

    const OPEN: BlockKind = BlockKind::Toggle { open: true };
    const CLOSED: BlockKind = BlockKind::Toggle { open: false };
    const TEXT: BlockKind = BlockKind::Paragraph;

    #[test]
    fn a_closed_toggle_hides_only_its_children() {
        // A closed toggle in an open toggle hides only its own children, and a block at the
        // depth of the toggle after them shows.
        let page = document(&[
            ("a", OPEN, 0),
            ("b", CLOSED, 1),
            ("c", TEXT, 2),
            ("d", OPEN, 3),
            ("e", TEXT, 1),
            ("f", CLOSED, 0),
            ("g", TEXT, 1),
        ]);
        assert_eq!(shown(&page), [0, 1, 4, 5]);
        // The caret goes past the hidden blocks, in each direction.
        assert_eq!(page.text_block_after(1), Some(4));
        assert_eq!(page.text_block_before(4), Some(1));
        assert_eq!(page.text_block_before(7), Some(5));
        assert_eq!(Caret::document_end(&page), Caret::new(5, 1));
    }

    #[test]
    fn reveal_opens_each_toggle_and_tab_around_a_block() {
        let mut page = document(&[
            ("t", CLOSED, 0),
            ("tabs", BlockKind::Tabs { active: 0 }, 1),
            ("one", BlockKind::Tab, 2),
            ("a", TEXT, 3),
            ("two", BlockKind::Tab, 2),
            ("h", BlockKind::ToggleHeading1 { open: false }, 3),
            ("b", TEXT, 4),
            ("c", CLOSED, 0),
            ("d", TEXT, 1),
        ]);
        for op in reveal(&page, 6) {
            page.apply(&op);
        }
        // The toggle "c" is not around "b", thus it stays closed.
        assert_eq!(shown(&page), [0, 1, 5, 6, 7]);
        assert_eq!(reveal(&page, 6), []);
        // The name of the active tab shows, and the name of the other tab does not.
        assert_eq!((reveal(&page, 4).len(), reveal(&page, 2).len()), (0, 1));
    }

    #[test]
    fn enter_in_a_closed_toggle_makes_the_next_toggle_after_its_children() {
        let mut page = document(&[("ab", CLOSED, 0), ("child", TEXT, 1), ("after", TEXT, 0)]);
        let (ops, caret) = enter(&page, Caret::new(0, 1)).unwrap();
        for op in &ops {
            page.apply(op);
        }
        let blocks: Vec<_> = page
            .blocks()
            .iter()
            .map(|block| (block.text(), block.kind(), block.depth()))
            .collect();
        let want = [
            ("a", CLOSED, 0),
            ("child", TEXT, 1),
            ("b", CLOSED, 0),
            ("after", TEXT, 0),
        ];
        assert_eq!(blocks, want);
        assert_eq!(caret, Caret::new(2, 0));
    }

    #[test]
    fn whole_block_commands_keep_hidden_blocks_with_their_toggle() {
        const HEADING: BlockKind = BlockKind::ToggleHeading2 { open: false };
        let page = document(&[
            ("p", TEXT, 0),
            ("a", TEXT, 1),
            ("T", HEADING, 0),
            ("c", TEXT, 1),
            ("d", TEXT, 2),
            ("e", TEXT, 0),
        ]);
        let texts = |page: &Document| -> Vec<(String, u8)> {
            page.blocks()
                .iter()
                .map(|block| (block.text().to_owned(), block.depth()))
                .collect()
        };
        let want = |blocks: &[(&str, u8)]| -> Vec<(String, u8)> {
            blocks
                .iter()
                .map(|(text, depth)| ((*text).to_owned(), *depth))
                .collect()
        };
        assert_eq!(shown(&page), [0, 1, 2, 5]);

        // ⇧⌘↓ moves "a" past the heading and its hidden blocks, at the depth of the heading,
        // thus "a" does not go into them.
        let mut moved = page.clone();
        moved.apply(&outline::move_step(&page, 1..2, true).unwrap());
        let after_move = [("p", 0), ("T", 0), ("c", 1), ("d", 2), ("a", 0), ("e", 0)];
        assert_eq!(texts(&moved), want(&after_move));

        // ⇧↑ from "e" selects the heading, and ⇧↓ goes back past its hidden blocks.
        let up = BlockSelection::block(5).extend(false, &page);
        assert_eq!((up.head, up.range(&page)), (2, 2..6));
        let down = up.extend(true, &page);
        assert_eq!((down.head, down.range(&page)), (5, 5..6));

        // After Delete on "e", the caret goes to the heading, not into a hidden block.
        let mut removed = page.clone();
        let ops = outline::remove(&page, 5..6);
        for op in &ops {
            removed.apply(op);
        }
        let caret = Caret::end_of(ops.last().unwrap(), 5, &removed);
        assert_eq!(caret, Caret::new(2, 0));

        // Enter at the end of the closed heading makes a paragraph after its hidden blocks.
        let mut entered = page.clone();
        let (ops, caret) = enter(&page, Caret::new(2, 1)).unwrap();
        for op in &ops {
            entered.apply(op);
        }
        assert_eq!(entered.blocks()[5].kind(), TEXT);
        let after_enter = [
            ("p", 0),
            ("a", 1),
            ("T", 0),
            ("c", 1),
            ("d", 2),
            ("", 0),
            ("e", 0),
        ];
        assert_eq!(
            (texts(&entered), caret),
            (want(&after_enter), Caret::new(5, 0))
        );
    }

    #[test]
    fn enter_in_an_open_toggle_makes_its_first_child() {
        let mut page = document(&[("ab", OPEN, 0), ("child", TEXT, 1)]);
        let (ops, caret) = enter(&page, Caret::new(0, 2)).unwrap();
        for op in &ops {
            page.apply(op);
        }
        let blocks: Vec<_> = page
            .blocks()
            .iter()
            .map(|block| (block.text(), block.depth()))
            .collect();
        assert_eq!(blocks, [("ab", 0), ("", 1), ("child", 1)]);
        assert_eq!(caret, Caret::new(1, 0));
    }
}
