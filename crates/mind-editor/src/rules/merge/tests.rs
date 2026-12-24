//! What: This file is responsible for the tests of the merge of two changes to one page.
//! Why: a wrong merge loses text of the user or of an assistant, and nobody sees it at once.
//! How: random changes of both sides, with words that a test can find again, and some fixed cases.

use std::collections::HashSet;

use super::{merge, turn, whole};
use crate::{
    Artifact, Block, BlockId, BlockKind, Caret, Document, InlineStyle, Mark, Marks, Span, Spans,
};

/// Random numbers that are the same in each run.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

/// `document` with random changes. `word` gives each new word, thus a test can find it again.
fn change(document: &Document, random: &mut Random, word: &mut impl FnMut() -> String) -> Document {
    let mut blocks = document.blocks().to_vec();
    for _ in 0..1 + random.below(4) {
        let at = random.below(blocks.len());
        match random.below(6) {
            0 if blocks.len() > 2 => drop(blocks.remove(at)),
            1 => {
                let block = blocks.remove(at);
                blocks.insert(random.below(blocks.len() + 1), block);
            }
            2 => {
                let depth = random.below(3) as u8;
                let block = Block::new(BlockId::new(), word());
                blocks.insert(at, block.with_kind(BlockKind::BulletItem, depth));
            }
            3 => {
                let block = blocks[at].clone();
                let kinds = [BlockKind::Paragraph, BlockKind::Quote, BlockKind::Heading1];
                blocks[at] = block.with_kind(kinds[random.below(3)], random.below(3) as u8);
            }
            _ => {
                // A word goes in at a space or at an end of the text.
                let block = &blocks[at];
                let mut words: Vec<String> = block.text().split(' ').map(str::to_owned).collect();
                words.insert(random.below(words.len() + 1), word());
                let text = words.join(" ");
                let marks = Marks::default().with(Mark::Bold);
                let style = InlineStyle {
                    marks,
                    ..InlineStyle::default()
                };
                let bold = text.floor_char_boundary(random.below(2) * random.below(text.len() + 1));
                blocks[at] = Block::new(block.id(), text)
                    .with_spans(Spans::whole(bold, style))
                    .with_kind(block.kind(), block.depth());
            }
        }
    }
    whole(blocks)
}

fn page(count: usize) -> Document {
    let block = |n| {
        let text = format!("é{n} word{n} end{n}");
        Block::new(BlockId::new(), text).with_kind(BlockKind::Paragraph, (n % 3) as u8)
    };
    Document::new((0..count).map(block).collect())
}

/// 6,000 random pairs of changes to one page. Each new word of the two sides is in the merge, each
/// block is there one time, and a block that no side touched stays. With one side that changed
/// nothing, the merge is the other side. `turn` gives exactly the merge, and its inverses give the
/// page back.
#[test]
fn a_merge_keeps_each_new_word_of_both_sides() {
    let mut random = Random(3);
    let mut words = 0;
    for _ in 0..6_000 {
        let base = page(2 + random.below(6));
        let first_word = words;
        let mut word = || {
            words += 1;
            format!("new{words}")
        };
        let mine = change(&base, &mut random, &mut word);
        let theirs = change(&base, &mut random, &mut word);
        assert_eq!(merge(&base, &base, &theirs), theirs);
        assert_eq!(merge(&base, &mine, &base), mine);
        assert_eq!(merge(&base, &mine, &mine), mine);

        let merged = merge(&base, &mine, &theirs);
        let text: Vec<&str> = merged
            .blocks()
            .iter()
            .flat_map(|b| b.text().split(' '))
            .collect();
        let has = |document: &Document, word: &str| {
            let mut blocks = document.blocks().iter();
            blocks.any(|block| block.text().split(' ').any(|own| own == word))
        };
        for number in first_word + 1..=words {
            let word = format!("new{number}");
            // One side can remove its own new block again.
            if has(&mine, &word) || has(&theirs, &word) {
                assert!(text.contains(&word.as_str()), "{word} went: {text:?}");
            }
        }
        let ids: HashSet<_> = merged.blocks().iter().map(Block::id).collect();
        assert_eq!(ids.len(), merged.blocks().len());
        for block in base.blocks() {
            // The depth can change when the parent went.
            let same = |document: &Document| {
                let mut blocks = document.blocks().iter();
                blocks.any(|own| own.clone().with_kind(own.kind(), block.depth()) == *block)
            };
            assert!(!(same(&mine) && same(&theirs)) || same(&merged));
        }

        let ops = turn(&mine, &merged);
        let mut document = mine.clone();
        let mut caret = Caret::new(document.blocks().len() - 1, 0);
        for op in &ops {
            let block = document.apply(op);
            assert!(!document.blocks().is_empty());
            caret = caret.after(op, block, &document);
            assert!(caret.block < document.blocks().len());
        }
        assert_eq!(document, merged);
        // The caret of a view, which gets all the ops at once, stays in its block.
        let block = random.below(mine.blocks().len());
        let id = mine.blocks()[block].id();
        let caret = Caret::new(block, 0).after_turn(&mine, &ops, &merged);
        let stays = merged.index_of(id);
        assert!(stays.is_none_or(|index| caret == Caret::new(index, 0)));
        for op in ops.iter().rev() {
            document.apply(&op.inverse());
        }
        assert_eq!(document, mine);
    }
}

/// The user types in a block while an assistant changes the page around it: new blocks above it, a
/// removed block, a move, and a new word in the same block. The caret stays after the typed text.
#[test]
fn a_change_from_outside_does_not_move_the_caret_in_the_text() {
    let base = page(4);
    let typed = "é2 word2 end2 and milk";
    let mut blocks = base.blocks().to_vec();
    blocks[2] = Block::new(blocks[2].id(), typed.into()).with_kind(blocks[2].kind(), 2);
    let mine = Document::new(blocks);
    let mut blocks = base.blocks().to_vec();
    blocks[2] =
        Block::new(blocks[2].id(), "é2 good word2 end2".into()).with_kind(blocks[2].kind(), 2);
    blocks.swap(0, 3);
    blocks.remove(1);
    blocks.insert(0, Block::new(BlockId::new(), "above".into()));
    let theirs = Document::new(blocks);

    let merged = merge(&base, &mine, &theirs);
    let ops = turn(&mine, &merged);
    let caret = Caret::new(2, typed.len()).after_turn(&mine, &ops, &merged);
    let block = &merged.blocks()[caret.block];
    assert_eq!(block.id(), base.blocks()[2].id());
    assert_eq!(block.text(), "é2 good word2 end2 and milk");
    assert_eq!(caret.offset, block.text().len());
    let ids = |document: &Document| -> Vec<_> { document.blocks().iter().map(Block::id).collect() };
    assert_eq!(ids(&merged), ids(&theirs));
}

/// 5,000 random pairs of changes to a block of ten words. Each side writes a word, or changes the style
/// of a word, or does both. Each old word has the style of the side that changed it, and the style of the
/// user when both did.
#[test]
fn a_merge_keeps_the_new_styles_of_both_sides() {
    let mut random = Random(9);
    let style = |mark| InlineStyle {
        marks: Marks::default().with(mark),
        ..InlineStyle::default()
    };
    // A block with the words and their styles.
    let id = BlockId::new();
    let page = |words: &[(String, InlineStyle)]| {
        let (mut text, mut spans) = (String::new(), Vec::new());
        for (word, style) in words {
            let start = text.len();
            text.push_str(word);
            spans.push(Span {
                range: start..text.len(),
                style: style.clone(),
            });
            text.push(' ');
        }
        let spans = Spans::from_spans(spans).unwrap();
        Document::new(vec![Block::new(id, text).with_spans(spans)])
    };
    let mut checked = 0;
    for _ in 0..5_000 {
        let base: Vec<(String, InlineStyle)> = (0..10)
            .map(|n| {
                let old = [InlineStyle::default(), style(Mark::Underline)];
                (format!("é{n}"), old[random.below(2)].clone())
            })
            .collect();
        let mut side = |mark, new: &str| {
            let (mut words, what) = (base.clone(), random.below(3));
            let styled = (what != 0).then(|| random.below(10));
            if let Some(at) = styled {
                words[at].1 = style(mark);
            }
            if what != 1 {
                words.insert(random.below(11), (new.to_owned(), InlineStyle::default()));
            }
            (page(&words), styled)
        };
        let (mine, my_word) = side(Mark::Bold, "mine");
        let (theirs, their_word) = side(Mark::Italic, "theirs");
        let merged = merge(&page(&base), &mine, &theirs);
        let block = &merged.blocks()[0];
        for (at, (word, old)) in base.iter().enumerate() {
            let places: Vec<_> = block.text().match_indices(word).collect();
            // Two new words at one place take their neighbours with them.
            let [(start, _)] = places[..] else { continue };
            let want = match () {
                () if my_word == Some(at) => style(Mark::Bold),
                () if their_word == Some(at) => style(Mark::Italic),
                () => old.clone(),
            };
            let end = start + word.len();
            assert_eq!(
                block.spans().slice(start..end),
                Spans::whole(word.len(), want)
            );
            checked += 1;
        }
    }
    assert!(checked > 45_000);
}

/// An assistant turns the order of 1,000 blocks around and writes in one of them. The page gets few ops,
/// thus it does not stop the window, and the caret stays in its block.
#[test]
fn a_page_in_a_new_order_gets_few_ops() {
    let old = page(1_000);
    let mut blocks = old.blocks().to_vec();
    blocks[10] = Block::new(blocks[10].id(), "é".into());
    blocks.reverse();
    let new = Document::new(blocks);
    let ops = turn(&old, &new);
    assert!(ops.len() < 10);
    let mut document = old.clone();
    for op in &ops {
        document.apply(op);
    }
    assert_eq!(document, new);
    for (block, offset, want) in [(20, 3, 3), (10, 1, 0)] {
        let caret = Caret::new(block, offset).after_turn(&old, &ops, &new);
        assert_eq!(caret, Caret::new(999 - block, want));
    }
    // No block stays, and a caret has a block after each op.
    let other = page(3);
    for op in turn(&new, &other) {
        document.apply(&op);
        assert!(!document.blocks().is_empty());
    }
    assert_eq!(document, other);
}

/// Both sides change the same word, or write at the same place. The block has both texts as whole
/// words. A text that the other side has already does not come two times.
#[test]
fn two_changes_of_one_word_both_stay() {
    let id = BlockId::new();
    let page = |text: &str| Document::new(vec![Block::new(id, text.to_owned())]);
    for (base, mine, theirs, want) in [
        ("a cat sat", "a cart sat", "a cast sat", "a cart cast sat"),
        ("buy", "buy milk", "buy bread", "buy milk buy bread"),
        ("", "milk", "bread", "milk bread"),
        ("to", "to do now", "to do", "to do now"),
        ("one two", "one", "one two three", "one two three"),
    ] {
        let merged = merge(&page(base), &page(mine), &page(theirs));
        assert_eq!(merged.blocks()[0].text(), want);
    }
}

/// Two apps bring the same block back, each with its own Undo, and both write in it before a save. The saved page does
/// not have the block, and no word goes.
#[test]
fn a_block_that_both_brought_back_keeps_the_words_of_both() {
    let [top, back] = ["top", "Tent"].map(|text| Block::new(BlockId::new(), text.into()));
    let write = |text: &str| Block::new(back.id(), text.into());
    let page = |blocks: &[&Block]| Document::new(blocks.iter().copied().cloned().collect());
    for (mine, theirs, want) in [
        ("Tent", "Tent two", "Tent two"),
        ("Tent two", "Tent", "Tent two"),
        ("Tent one", "Tent two", "Tent one Tent two"),
    ] {
        let (mine, theirs) = (write(mine), write(theirs));
        let merged = merge(
            &page(&[&top]),
            &page(&[&top, &mine]),
            &page(&[&top, &theirs]),
        );
        assert_eq!(merged, page(&[&top, &write(want)]));
    }
}

/// One side makes a list of the tabs, and the other side adds a tab. A tab with no tabs block is a paragraph.
#[test]
fn a_new_tab_of_tabs_that_went_is_a_paragraph() {
    let block =
        |text: &str, kind, depth| Block::new(BlockId::new(), text.into()).with_kind(kind, depth);
    let tabs = block("", BlockKind::Tabs { active: 0 }, 0);
    let [a, b] = ["a", "b"].map(|text| block(text, BlockKind::Tab, 1));
    let inside = block("inside", BlockKind::Paragraph, 2);
    let item = a.clone().with_kind(BlockKind::BulletItem, 0);
    let page = |blocks: &[&Block]| Document::new(blocks.iter().copied().cloned().collect());
    let (base, mine) = (page(&[&tabs, &a]), page(&[&item]));
    let theirs = page(&[&tabs, &a, &b, &inside]);
    for merged in [merge(&base, &mine, &theirs), merge(&base, &theirs, &mine)] {
        let kind_of = |id| merged.blocks()[merged.index_of(id).unwrap()].kind();
        let has_tabs = merged.index_of(tabs.id()).is_some();
        assert_eq!(kind_of(b.id()) == BlockKind::Tab, has_tabs);
        assert!(merged.index_of(inside.id()).is_some());
    }
    let loose = page(&[&item, &b, &inside]);
    let want = [b.clone().with_kind(BlockKind::Paragraph, 1), inside.clone()];
    assert_eq!(merge(&loose, &loose, &loose).blocks()[1..], want);
}

/// One side makes a divider of a block, and the other side writes in it, or Undo makes a divider again of a line with
/// a new text. A divider shows no text, thus the text stays in its block, for the caret, and the divider comes after it.
#[test]
fn a_text_does_not_go_into_a_divider() {
    let old = Block::new(BlockId::new(), "two".into());
    let line = Block::new(old.id(), String::new()).with_kind(BlockKind::Divider, 0);
    let new = Block::new(old.id(), "two more".into());
    let page = |block: &Block| Document::new(vec![block.clone()]);
    let hidden = new.clone().with_kind(BlockKind::Divider, 0);
    for (mine, theirs) in [(&line, &new), (&new, &line), (&old, &hidden)] {
        let merged = merge(&page(&old), &page(mine), &page(theirs));
        assert_eq!(merged.blocks()[0].id(), old.id());
        let texts = merged
            .blocks()
            .iter()
            .map(|block| (block.kind(), block.text()));
        let want = [(BlockKind::Paragraph, "two more"), (BlockKind::Divider, "")];
        assert_eq!(texts.collect::<Vec<_>>(), want);
    }
}

/// The user writes in a line, and an assistant makes tabs of the line and of the lines inside it. The line keeps its text
/// and its kind, and the other lines stay inside it. A next change of the assistant changes nothing more there. The same
/// for a line in other tabs, where the lines after it stay in their tab.
#[test]
fn a_line_that_became_tabs_keeps_the_text_of_the_user() {
    for deep in [0, 2] {
        check_a_line_that_became_tabs(deep);
    }
}

/// The line has the depth `deep`: 0 at the top of the page, or 2 in the first one of two tabs.
fn check_a_line_that_became_tabs(deep: u8) {
    use BlockKind::{BulletItem, Paragraph, Tab};
    let ids = [(); 8].map(|()| BlockId::new());
    let tabs = BlockKind::Tabs { active: 0 };
    let page = |blocks: &[(usize, &str, BlockKind, u8)]| {
        let before = [(4, "", tabs, 0), (5, "Work", Tab, 1)];
        let after = [(6, "next line", Paragraph, 2), (7, "Home", Tab, 1)];
        let outside = usize::from(deep > 0) * 2;
        let own = blocks.iter();
        let own = own.map(|&(id, text, kind, depth)| (id, text, kind, depth + deep));
        let own = before.into_iter().take(outside).chain(own);
        let blocks = own.chain(after.into_iter().take(outside));
        let blocks = blocks
            .map(|(id, text, kind, depth)| Block::new(ids[id], text.into()).with_kind(kind, depth));
        Document::new(blocks.collect())
    };
    let inside = |kind| [(1, "one", kind, 1), (2, "in one", Paragraph, 2)];
    let base = page(&[&[(0, "plan", BulletItem, 0)][..], &inside(Paragraph)].concat());
    let mine = page(&[&[(0, "plan typed", BulletItem, 0)][..], &inside(Paragraph)].concat());
    let theirs = page(&[&[(0, "", tabs, 0)][..], &inside(Tab)].concat());
    assert_eq!(merge(&base, &mine, &theirs), mine);
    assert_eq!(merge(&base, &theirs, &mine), mine);

    let new = (3, "new", Paragraph, 0);
    let next = page(&[&[new, (0, "", tabs, 0)][..], &inside(Tab)].concat());
    let want = page(
        &[
            &[new, (0, "plan typed", BulletItem, 0)][..],
            &inside(Paragraph),
        ]
        .concat(),
    );
    assert_eq!(merge(&theirs, &mine, &next), want);
}

/// One side moves the tabs out of a list, and the other side adds a tab. The new tab goes to the tabs, and not into the
/// line of the tab before it.
#[test]
fn a_new_tab_goes_with_the_tabs_that_moved() {
    use BlockKind::{BulletItem, Paragraph, Tab};
    let block = |text: &str, kind| Block::new(BlockId::new(), text.into()).with_kind(kind, 0);
    let list = [block("a", BulletItem), block("b", BulletItem)];
    let tabs = block("", BlockKind::Tabs { active: 0 });
    let [a, b] = ["A", "B"].map(|name| [block(name, Tab), block("in it", Paragraph)]);
    let page = |parts: &[(&[Block], u8)]| {
        let blocks = parts.iter().flat_map(|&(blocks, depth)| {
            let blocks = blocks.iter().zip(depth..);
            blocks.map(|(block, depth)| block.clone().with_kind(block.kind(), depth))
        });
        Document::new(blocks.collect())
    };
    let tabs = [tabs];
    let base = page(&[(&list, 0), (&tabs, 2), (&a, 3)]);
    let mine = page(&[(&tabs, 0), (&a, 1), (&list, 0)]);
    let theirs = page(&[(&list, 0), (&tabs, 2), (&a, 3), (&b, 3)]);
    let want = page(&[(&tabs, 0), (&a, 1), (&b, 1), (&list, 0)]);
    assert_eq!(merge(&base, &mine, &theirs), want);
}

/// An artifact that shows its page has its HTML in its text. The changes of both sides at other places, or of one side,
/// leave it as it is.
#[test]
fn a_merge_leaves_the_html_in_an_artifact() {
    let kind = BlockKind::Artifact(Artifact {
        page: true,
        ..Artifact::NEW
    });
    let ids = [BlockId::new(), BlockId::new()];
    let artifact = Block::new(BlockId::new(), "<b>hi</b>".into()).with_kind(kind, 0);
    let page = |one: &str, two: &str| {
        let [one, two] =
            [(ids[0], one), (ids[1], two)].map(|(id, text)| Block::new(id, text.into()));
        Document::new(vec![one, artifact.clone(), two])
    };
    let base = page("one", "two");
    let (mine, theirs) = (page("one typed", "two"), page("one", "two more"));
    assert_eq!(merge(&base, &mine, &theirs), page("one typed", "two more"));
    assert_eq!(merge(&base, &base, &theirs), theirs);
}

/// One side adds a child to a block, and the other side adds a block after that block. The child stays with its
/// parent.
#[test]
fn a_new_block_does_not_take_the_child_of_the_block_before_it() {
    let [a, b, new] = ["a", "b", "new"].map(|text| Block::new(BlockId::new(), text.into()));
    let child = Block::new(BlockId::new(), "child".into()).with_kind(BlockKind::Paragraph, 1);
    let page = |blocks: &[&Block]| Document::new(blocks.iter().copied().cloned().collect());
    let (mine, theirs) = (page(&[&a, &new, &b]), page(&[&a, &child, &b]));
    let want = page(&[&a, &child, &new, &b]);
    assert_eq!(merge(&page(&[&a, &b]), &mine, &theirs), want);
    assert_eq!(merge(&page(&[&a, &b]), &theirs, &mine), want);
}

/// Each side removes another tab, or one side adds a tab and the other one removes the tabs that were
/// there. A tabs block with no tab does not stay, because the editor never makes one.
#[test]
fn a_merge_leaves_no_tabs_block_without_a_tab() {
    let block = |text: &str, kind, depth| {
        Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
    };
    let all = [
        block("top", BlockKind::Paragraph, 0),
        block("", BlockKind::Tabs { active: 0 }, 0),
        block("A", BlockKind::Tab, 1),
        block("a", BlockKind::Paragraph, 2),
        block("B", BlockKind::Tab, 1),
        block("b", BlockKind::Paragraph, 2),
        block("end", BlockKind::Paragraph, 0),
    ];
    let page =
        |blocks: &[usize]| Document::new(blocks.iter().map(|&index| all[index].clone()).collect());
    let (whole, a, b) = (
        page(&[0, 1, 2, 3, 4, 5, 6]),
        page(&[0, 1, 2, 3, 6]),
        page(&[0, 1, 4, 5, 6]),
    );
    assert_eq!(merge(&whole, &a, &b), page(&[0, 6]));
    assert_eq!(merge(&whole, &b, &a), page(&[0, 6]));
    assert_eq!(merge(&a, &a, &whole), whole);
    // Undo: one side has no change, and the old text has no tab, or no block.
    assert_eq!(merge(&a, &a, &page(&[0, 1, 6])), page(&[0, 6]));
    assert_eq!(merge(&a, &page(&[0, 1, 6]), &a), page(&[0, 6]));
    assert_eq!(merge(&a, &a, &page(&[])).blocks().len(), 1);
    // The tab after tabs in a tab goes to the outer tabs block.
    let deep = |index: usize| {
        let (kind, depth) = (all[index].kind(), all[index].depth() + 2);
        Block::new(BlockId::new(), all[index].text().into()).with_kind(kind, depth)
    };
    let nested = [&all[..4], &[deep(1), deep(2)], &all[4..]].concat();
    let nested = Document::new(nested);
    assert_eq!(merge(&whole, &whole, &nested), nested);
}
