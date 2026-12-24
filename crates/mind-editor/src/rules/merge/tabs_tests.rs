//! What: This file is responsible for the tests of the merge of two changes to tabs.
//! Why: a tab in the wrong place takes the lines after it with it, and nobody sees it at once.
//! How: one side makes, moves, or removes tabs, and the other side writes in the same blocks or moves them.

use super::merge;
use crate::{Block, BlockId, BlockKind, Document};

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

    // The user moves the line "one" out of "plan". It is no tab of the outer tabs, thus the lines after it stay.
    let list = [(0, "plan", BulletItem, 0), (3, "new", Paragraph, 1)];
    let one = [(1, "one", Paragraph, 0), (2, "in one", Paragraph, 1)];
    let base = page(&[&list[..], &inside(Paragraph)].concat());
    let mine = page(&[&one[..], &list].concat());
    let made = [(0, "", tabs, 0), (3, "new", Tab, 1)];
    let theirs = page(&[&made[..], &inside(Tab)].concat());
    let want = page(&[&one[..], &made].concat());
    assert_eq!(merge(&base, &mine, &theirs), want);
    assert_eq!(merge(&base, &theirs, &mine), want);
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

/// One side moves a tab from inner tabs to the tabs around them, and the other side types or adds a line. The tab stays
/// there.
#[test]
fn a_tab_that_moved_to_the_outer_tabs_stays_there() {
    use BlockKind::{Paragraph, Tab};
    let tabs = BlockKind::Tabs { active: 0 };
    let block = |text: &str, kind| Block::new(BlockId::new(), text.into()).with_kind(kind, 0);
    let [outer, inner] = [(); 2].map(|()| block("", tabs));
    let [work, x, y] = ["Work", "X", "Y"].map(|name| block(name, Tab));
    let [in_x, in_y, end] = ["in x", "in y", "end"].map(|text| block(text, Paragraph));
    let typed = Block::new(end.id(), "end typed".into());
    let page = |blocks: &[(&Block, u8)]| {
        let blocks = blocks.iter();
        let blocks = blocks.map(|&(block, depth)| block.clone().with_kind(block.kind(), depth));
        Document::new(blocks.collect())
    };
    let start = [(&outer, 0), (&work, 1), (&inner, 2), (&x, 3), (&in_x, 4)];
    let old = |end| page(&[&start[..], &[(&y, 3), (&in_y, 4), (end, 0)]].concat());
    let new = |end| page(&[&start[..], &[(&y, 1), (&in_y, 2), (end, 0)]].concat());
    assert_eq!(merge(&old(&end), &old(&typed), &new(&end)), new(&typed));
    assert_eq!(merge(&old(&end), &new(&end), &old(&typed)), new(&typed));

    // The other side adds a line.
    let line = block("new", Paragraph);
    let with_line =
        |page: Document| Document::new([page.blocks(), std::slice::from_ref(&line)].concat());
    let (moved, longer) = (new(&end), with_line(old(&end)));
    let want = with_line(new(&end));
    assert_eq!(merge(&old(&end), &moved, &longer), want);
    assert_eq!(merge(&old(&end), &longer, &moved), want);
}

/// One side makes new tabs and moves a tab into them, and the other side only types. The page is as the first side made
/// it, with the new text.
#[test]
fn a_tab_that_moved_to_new_tabs_stays_there() {
    use BlockKind::{Paragraph, Tab};
    let block =
        |text: &str, kind, depth| Block::new(BlockId::new(), text.into()).with_kind(kind, depth);
    let tabs = [(); 2].map(|()| block("", BlockKind::Tabs { active: 0 }, 0));
    let [a, b, new] = ["A", "B", "New"].map(|name| block(name, Tab, 1));
    let end = block("end", Paragraph, 0);
    let typed = Block::new(end.id(), "end typed".into());
    let page = |blocks: &[&Block]| Document::new(blocks.iter().copied().cloned().collect());
    let old = |end| page(&[&tabs[0], &a, &b, end]);
    let moved = |end| page(&[&tabs[0], &a, &tabs[1], &new, &b, end]);
    assert_eq!(merge(&old(&end), &old(&typed), &moved(&end)), moved(&typed));
    assert_eq!(merge(&old(&end), &moved(&end), &old(&typed)), moved(&typed));
}

/// The user presses Enter after a line with lines inside it, and an assistant makes tabs of the line. The tabs stay, and
/// the new line goes after them.
#[test]
fn a_new_line_does_not_take_the_lines_of_new_tabs() {
    use BlockKind::{BulletItem, Paragraph, Tab};
    let ids = [(); 5].map(|()| BlockId::new());
    let page = |blocks: &[(usize, &str, BlockKind, u8)]| {
        let blocks = blocks.iter().map(|&(id, text, kind, depth)| {
            Block::new(ids[id], text.into()).with_kind(kind, depth)
        });
        Document::new(blocks.collect())
    };
    let tabs = BlockKind::Tabs { active: 0 };
    let inside = |kind| [(1, "T1", kind, 1), (2, "one", Paragraph, 2)];
    let (plan, made) = ((0, "plan", BulletItem, 0), (0, "", tabs, 0));
    let (new, end) = ((3, "new", BulletItem, 0), (4, "end", Paragraph, 0));
    let base = page(&[&[plan][..], &inside(Paragraph), &[end]].concat());
    let mine = page(&[&[plan, new][..], &inside(Paragraph), &[end]].concat());
    let theirs = page(&[&[made][..], &inside(Tab), &[end]].concat());
    let want = page(&[&[made][..], &inside(Tab), &[new, end]].concat());
    assert_eq!(merge(&base, &mine, &theirs), want);
}

/// The user moves a line, and an assistant moves another line and a tab. The tab stays where the assistant put it.
#[test]
fn a_moved_line_does_not_put_a_moved_tab_back() {
    use BlockKind::{Paragraph, Tab};
    let tabs = BlockKind::Tabs { active: 0 };
    let block =
        |text: &str, kind, depth| Block::new(BlockId::new(), text.into()).with_kind(kind, depth);
    let [outer, inner] = [0, 2].map(|depth| block("", tabs, depth));
    let [work, x, y] =
        [("Work", 1), ("X", 3), ("Y", 3)].map(|(name, depth)| block(name, Tab, depth));
    let [top, line, end, last] =
        ["top", "line", "end", "last"].map(|text| block(text, Paragraph, 0));
    let out = y.clone().with_kind(Tab, 1);
    let new = block("new in y", Paragraph, 2);
    let page = |blocks: &[&Block]| Document::new(blocks.iter().copied().cloned().collect());
    let base = page(&[&top, &line, &outer, &work, &inner, &x, &y, &end, &last]);
    let mine = page(&[&line, &top, &outer, &work, &inner, &x, &y, &end, &last]);
    let theirs = page(&[
        &top, &line, &outer, &work, &inner, &x, &out, &new, &last, &end,
    ]);
    let want = page(&[
        &line, &top, &outer, &work, &inner, &x, &out, &new, &end, &last,
    ]);
    assert_eq!(merge(&base, &mine, &theirs), want);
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
