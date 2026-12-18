//! What: This file is responsible for the ops of a tabs block. It makes a tabs block, adds a tab,
//! picks a tab, renames a tab, and removes a tab. It also turns a tabs block into another kind.
//! Why: the Mac app and the iPhone app must change a tabs block in the same way. Each change
//! is made of ops of today, thus undo, the save, and the other views of the note need no change.
//! How: a tabs block keeps the index of its active tab in its kind. Its children one level
//! deeper are its tabs, and the text of a tab is its name. The children of a tab are its
//! blocks. A new tab gets the name "Tab" and its number, and one empty paragraph. A pick is one
//! `SetKinds` op, a new name is text ops on the tab, and a removal is a `RemoveBlocks` op of the
//! tab with its blocks. When a tab before the active tab goes, the active index goes down by
//! one, thus the same tab stays active. Turn into gives the tabs block the new kind and makes
//! its tabs paragraphs in one `SetKinds` op, thus no tab stays outside a tabs block.

use std::ops::Range;

use crate::{Block, BlockId, BlockKind, Caret, Document, InlineStyle, Op, Spans, outline};

/// A new tab with the name "Tab `number`" at `depth`, and its empty paragraph one level deeper.
fn new_tab(number: usize, depth: u8) -> [Block; 2] {
    [
        Block::new(BlockId::new(), format!("Tab {number}")).with_kind(BlockKind::Tab, depth),
        Block::new(BlockId::new(), String::new()).with_kind(BlockKind::Paragraph, depth + 1),
    ]
}

/// The ops that remove the typed text in the byte range `typed` of block `index`, such as
/// "/tabs" from the slash menu, and make a tabs block with one tab, and the caret in the empty
/// paragraph of the tab. A block with no other text and no children becomes the tabs block.
/// Else the tabs block comes after the block and its children, thus they keep their text.
pub fn make(document: &Document, index: usize, typed: Range<usize>) -> (Vec<Op>, Caret) {
    let block = &document.blocks()[index];
    let (kind, depth) = (block.kind(), block.depth());
    let tabs = BlockKind::Tabs { active: 0 };
    let mut ops = Vec::new();
    if !typed.is_empty() {
        ops.push(Op::DeleteText {
            block: block.id(),
            at: typed.start,
            text: block.text()[typed.clone()].to_owned(),
            spans: block.spans().slice(typed.clone()),
        });
    }
    let end = document.children_end(index);
    let mut blocks = new_tab(1, depth + 1).to_vec();
    let (after, tab) = match block.text().len() == typed.len() && end == index + 1 {
        true => {
            ops.push(Op::SetKinds {
                block: block.id(),
                from: vec![kind],
                to: vec![tabs],
            });
            (block.id(), index + 1)
        }
        false => {
            blocks.insert(
                0,
                Block::new(BlockId::new(), String::new()).with_kind(tabs, depth),
            );
            (document.blocks()[end - 1].id(), end + 1)
        }
    };
    ops.push(Op::InsertBlocks {
        after: Some(after),
        blocks,
    });
    (ops, Caret::new(tab + 1, 0))
}

/// The op that gives block `index` the kind `kind`, as Turn into does. A tabs block that gets
/// another kind makes each of its tabs a paragraph in the same op. Thus no tab stays outside a
/// tabs block, and the names and the blocks of all the tabs show.
pub fn turn(document: &Document, index: usize, kind: BlockKind) -> Op {
    let all = document.blocks();
    let block = &all[index];
    let tabs = match block.kind().active_tab().is_some() && kind.active_tab().is_none() {
        true => document.tabs(index),
        false => Vec::new(),
    };
    let end = tabs.last().map_or(index + 1, |last| last + 1);
    let from: Vec<_> = all[index..end].iter().map(Block::kind).collect();
    let mut to = from.clone();
    to[0] = kind;
    for tab in tabs {
        to[tab - index] = BlockKind::Paragraph;
    }
    Op::SetKinds {
        block: block.id(),
        from,
        to,
    }
}

/// The number of the tab of tabs block `index` that shows: the active index of its kind, or
/// the last tab when the index is after it.
pub fn active(document: &Document, index: usize) -> usize {
    let count = document.tabs(index).len();
    let active = document.blocks()[index].kind().active_tab().unwrap_or(0);
    active.min(count.saturating_sub(1))
}

/// The ops that add a tab after the last tab of tabs block `index` and make it active, and the
/// caret in its empty paragraph.
// shortcut: the kind holds the active index in a byte, thus only the first 256 tabs can be
// active. Change the byte when a tabs block needs more tabs.
pub fn add(document: &Document, index: usize) -> (Vec<Op>, Caret) {
    let block = &document.blocks()[index];
    let count = document.tabs(index).len();
    let end = document.children_end(index);
    let ops = vec![
        Op::InsertBlocks {
            after: Some(document.blocks()[end - 1].id()),
            blocks: new_tab(count + 1, block.depth() + 1).to_vec(),
        },
        Op::SetKinds {
            block: block.id(),
            from: vec![block.kind()],
            to: vec![block.kind().with_active_tab(count)],
        },
    ];
    (ops, Caret::new(end + 1, 0))
}

/// The op that makes tab `number` of tabs block `index` active, as a click on its name does.
/// `None` when that tab already shows.
pub fn pick(document: &Document, index: usize, number: usize) -> Option<Op> {
    let kind = document.blocks()[index].kind();
    let new = kind.with_active_tab(number);
    (number != active(document, index) && new != kind).then(|| Op::SetKinds {
        block: document.blocks()[index].id(),
        from: vec![kind],
        to: vec![new],
    })
}

/// The ops that give tab block `tab` the name `name` as plain text. No ops when it already
/// has that name.
pub fn rename(document: &Document, tab: usize, name: &str) -> Vec<Op> {
    let block = &document.blocks()[tab];
    let mut ops = Vec::new();
    if block.text() == name {
        return ops;
    }
    if !block.text().is_empty() {
        ops.push(Op::DeleteText {
            block: block.id(),
            at: 0,
            text: block.text().to_owned(),
            spans: block.spans().slice(0..block.text().len()),
        });
    }
    if !name.is_empty() {
        ops.push(Op::InsertText {
            block: block.id(),
            at: 0,
            text: name.to_owned(),
            spans: Spans::whole(name.len(), InlineStyle::default()),
        });
    }
    ops
}

/// The ops that remove tab `number` of tabs block `index` with its blocks. When it is the only
/// tab, the tabs block goes also. When it is before the active tab, the same tab stays active.
pub fn remove(document: &Document, index: usize, number: usize) -> Vec<Op> {
    let tabs = document.tabs(index);
    if tabs.len() <= 1 {
        return outline::remove(document, outline::with_children(document, index));
    }
    let mut ops = outline::remove(document, outline::with_children(document, tabs[number]));
    let active = active(document, index);
    if number < active {
        let kind = document.blocks()[index].kind();
        ops.push(Op::SetKinds {
            block: document.blocks()[index].id(),
            from: vec![kind],
            to: vec![kind.with_active_tab(active - 1)],
        });
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::{active, add, make, pick, remove, rename};
    use crate::{
        Block, BlockId, BlockKind, BlockSelection, Caret, Document, fold, outline, shortcut,
    };

    /// The text, the kind, and the depth of each block.
    fn blocks(page: &Document) -> Vec<(String, BlockKind, u8)> {
        page.blocks()
            .iter()
            .map(|block| (block.text().to_owned(), block.kind(), block.depth()))
            .collect()
    }

    /// A random page of toggles, tabs, and paragraphs, with legal depths. As the rules of
    /// `outline` keep it, a child one level under a tabs block is a tab.
    fn random_page(below: &mut impl FnMut(usize) -> usize) -> Document {
        let mut page: Vec<Block> = Vec::new();
        for at in 0..below(30) + 1 {
            let deepest = page.last().map_or(0, |block| block.depth() + 1);
            let depth = below(usize::from(deepest) + 1) as u8;
            let parent = page.iter().rev().find(|block| block.depth() < depth);
            let in_tabs = parent.is_some_and(|parent| parent.kind().active_tab().is_some());
            let kind = match below(6) {
                _ if in_tabs => BlockKind::Tab,
                0 => BlockKind::Toggle {
                    open: below(2) == 0,
                },
                1 => BlockKind::Tabs {
                    active: below(4) as u8,
                },
                2 => BlockKind::Tab,
                3 => BlockKind::Divider,
                _ => BlockKind::Paragraph,
            };
            page.push(Block::new(BlockId::new(), at.to_string()).with_kind(kind, depth));
        }
        Document::new(page)
    }

    /// On random pages, the walk of `fold::shown` and the walks of the caret agree with
    /// `Document::shown_block`, which looks at the parents of one block.
    #[test]
    fn the_walks_agree_on_the_blocks_that_show() {
        let mut seed = 7u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..2000 {
            let page = random_page(&mut below);
            let len = page.blocks().len();
            let want: Vec<usize> = (0..len).filter(|&at| page.shown_block(at) == at).collect();
            assert_eq!(fold::shown(&page), want, "{:?}", blocks(&page));
            let texts: Vec<usize> = want
                .iter()
                .copied()
                .filter(|&at| page.blocks()[at].kind().has_text())
                .collect();
            for &at in &want {
                let after = texts.iter().copied().find(|&text| text > at);
                assert_eq!(page.text_block_after(at), after, "{:?}", blocks(&page));
                let before = texts.iter().copied().rev().find(|&text| text < at);
                assert_eq!(page.text_block_before(at), before, "{:?}", blocks(&page));
            }
            assert_eq!(page.text_block_before(len), texts.last().copied());
        }
    }

    #[test]
    fn tabs_show_only_the_blocks_of_the_active_tab() {
        let mut page = Document::new(vec![Block::new(BlockId::new(), "/tabs".to_owned())]);
        let apply = |page: &mut Document, ops: &[crate::Op]| {
            for op in ops {
                page.apply(op);
            }
        };
        // The slash menu turns the empty block into a tabs block with one tab.
        let (ops, caret) = make(&page, 0, 0..5);
        apply(&mut page, &ops);
        assert_eq!(caret, Caret::new(2, 0));
        let one = |text: &str| (text.to_owned(), BlockKind::Paragraph, 2);
        let tab = |name: &str| (name.to_owned(), BlockKind::Tab, 1);
        let tabs = |active| (String::new(), BlockKind::Tabs { active }, 0);
        assert_eq!(blocks(&page), [tabs(0), tab("Tab 1"), one("")]);

        // A new tab is active, and the blocks of the first tab do not show.
        let (ops, caret) = add(&page, 0);
        apply(&mut page, &ops);
        assert_eq!(caret, Caret::new(4, 0));
        assert_eq!(fold::shown(&page), [0, 4]);
        // A pick of the first tab shows its blocks, and the caret goes past the hidden tab.
        let ops = [pick(&page, 0, 0).unwrap()];
        apply(&mut page, &ops);
        assert_eq!(pick(&page, 0, 0), None);
        assert_eq!(fold::shown(&page), [0, 2]);
        assert_eq!(page.text_block_after(0), Some(2));

        // A new name is plain text in the tab.
        let ops = rename(&page, 3, "Two");
        apply(&mut page, &ops);
        assert_eq!(page.blocks()[3].text(), "Two");

        // The removal of the first tab keeps the second tab active, and an index after the
        // last tab shows the last tab.
        let ops = [pick(&page, 0, 1).unwrap()];
        apply(&mut page, &ops);
        let ops = remove(&page, 0, 0);
        apply(&mut page, &ops);
        assert_eq!(blocks(&page), [tabs(0), tab("Two"), one("")]);
        page.apply(&crate::Op::SetKinds {
            block: page.blocks()[0].id(),
            from: vec![BlockKind::Tabs { active: 0 }],
            to: vec![BlockKind::Tabs { active: 9 }],
        });
        assert_eq!(active(&page, 0), 0);
        assert_eq!(fold::shown(&page), [0, 2]);
        // The removal of the only tab removes the tabs block.
        let ops = remove(&page, 0, 0);
        assert!(matches!(
            ops.last(),
            Some(crate::Op::RemoveBlocks { blocks, .. }) if blocks.len() == 3
        ));
    }

    #[test]
    fn a_line_of_a_tab_does_not_become_a_tab() {
        let tabs = BlockKind::Tabs { active: 0 };
        let page = Document::new(
            [
                ("", tabs, 0),
                ("Tab 1", BlockKind::Tab, 1),
                ("a", BlockKind::Paragraph, 2),
                ("b", BlockKind::Paragraph, 2),
            ]
            .map(|(text, kind, depth)| {
                Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
            })
            .to_vec(),
        );
        // ⇧Tab would move "b" one level back, under the tabs block.
        assert_eq!(outline::indent(&page, 3..4, -1), None);
        // Backspace at the start of "b" joins it to "a". At the start of "a", the block before
        // is the tab, which does not show, thus nothing changes.
        let backspace = |at| {
            crate::block_keys::backspace_at_start(&page, Caret::new(at, 0)).map(|(ops, _)| ops)
        };
        assert!(matches!(
            backspace(3).as_deref(),
            Some([crate::Op::JoinBlocks { .. }])
        ));
        assert_eq!(backspace(2), Some(Vec::new()));
        // A drag of "b" to that depth also does nothing.
        assert_eq!(outline::move_to(&page, 3..4, 4, 1), None);
    }

    /// A tabs block with two tabs, the first active, and a paragraph after it.
    fn two_tabs() -> Document {
        let text = BlockKind::Paragraph;
        Document::new(
            [
                ("", BlockKind::Tabs { active: 0 }, 0),
                ("Tab 1", BlockKind::Tab, 1),
                ("one", text, 2),
                ("Tab 2", BlockKind::Tab, 1),
                ("two", text, 2),
                ("after", text, 0),
            ]
            .map(|(text, kind, depth)| {
                Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
            })
            .to_vec(),
        )
    }

    #[test]
    fn a_block_selection_that_goes_out_of_a_tab_takes_its_tabs_block() {
        let page = two_tabs();
        // In the tab, the selection holds only its blocks.
        assert_eq!(BlockSelection::block(2).range(&page), 2..3);
        // ⇧↓ from "one" goes past the hidden second tab to "after". The selection then holds
        // the tabs block, which shows the hidden tab, and not the hidden tab alone.
        let down = BlockSelection::block(2).extend(true, &page);
        assert_eq!((down.head, down.range(&page)), (5, 0..6));
    }

    #[test]
    fn turn_into_on_a_tabs_block_makes_its_tabs_paragraphs() {
        let mut page = two_tabs();
        let (ops, _) = shortcut::turn_into(&page, 0, 0..0, BlockKind::Heading1);
        for op in &ops {
            page.apply(op);
        }
        // No tab stays outside a tabs block, and all the blocks show.
        let text = |text: &str, depth| (text.to_owned(), BlockKind::Paragraph, depth);
        let want = [
            (String::new(), BlockKind::Heading1, 0),
            text("Tab 1", 1),
            text("one", 2),
            text("Tab 2", 1),
            text("two", 2),
            text("after", 0),
        ];
        assert_eq!(blocks(&page), want);
        assert_eq!(fold::shown(&page), [0, 1, 2, 3, 4, 5]);
    }
}
