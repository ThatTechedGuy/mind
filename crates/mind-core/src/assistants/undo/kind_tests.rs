//! What: This file is responsible for the tests of a merge with each kind of block. It also gives the random pages to
//! the tests of Undo.
//! Why: a rule that is right for one kind can lose, double, or hide a word in another kind, and nobody sees it at once.
//! How: random pages have each kind of block, and random changes write words that are there once. After a merge, a test
//! counts the words that show and looks for the word at the caret.

use std::{
    collections::{HashMap, HashSet},
    mem::discriminant,
};

use mind_editor::{Artifact, Block, BlockId, BlockKind, Caret, Document, Table, merge, turn};

use super::tests::random;

/// Whether a text in this kind of block is not on the screen. An artifact shows its text as a page or as code.
fn hides(kind: BlockKind) -> bool {
    use BlockKind::{Divider, Image, Table, TableRow, Tabs};
    matches!(kind, Divider | Image(_) | Tabs { .. } | Table(_) | TableRow)
}

/// Gives random numbers, blocks, and words. No word comes two times.
pub(super) struct Make {
    seed: u64,
    words: usize,
    /// Each kind that is no part of a table or tabs, also with its other views.
    kinds: Vec<BlockKind>,
}

impl Make {
    pub(super) fn new(seed: u64) -> Self {
        let mut kinds: Vec<_> = (0..=u8::MAX).filter_map(BlockKind::from_code).collect();
        kinds.retain(|kind| {
            !kind.is_table() && kind.active_tab().is_none() && *kind != BlockKind::Tab
        });
        // One language of the many is enough.
        kinds.dedup_by_key(|kind| discriminant(kind));
        kinds.push(BlockKind::Toggle { open: false });
        kinds.push(BlockKind::Artifact(Artifact {
            page: true,
            ..Artifact::NEW
        }));
        Self {
            seed,
            words: 0,
            kinds,
        }
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        random(&mut self.seed, n)
    }

    fn word(&mut self) -> String {
        self.words += 1;
        format!("w{}", self.words)
    }

    fn kind(&mut self) -> BlockKind {
        let at = self.below(self.kinds.len());
        self.kinds[at]
    }

    fn block(&mut self, kind: BlockKind, depth: u8) -> Block {
        let text = match hides(kind) {
            true => String::new(),
            false => format!("{} {}", self.word(), self.word()),
        };
        Block::new(BlockId::new(), text).with_kind(kind, depth)
    }

    /// A new block, a block with two lines inside it, tabs with such a block in the last tab, or a table.
    fn piece(&mut self) -> Vec<Block> {
        use BlockKind::{Paragraph, Tab, TableRow, Tabs};
        let kinds = match self.below(7) {
            2 => vec![(BlockKind::BulletItem, 0), (Paragraph, 1), (Paragraph, 1)],
            0 => {
                let tab = [(Tab, 1), (Paragraph, 2)];
                let list = [(BlockKind::BulletItem, 2), (Paragraph, 3), (Paragraph, 3)];
                let last = [&[(Tab, 1)][..], &list, &[(Paragraph, 2)]].concat();
                [&[(Tabs { active: 0 }, 0)][..], &tab, &last].concat()
            }
            1 => {
                let row = [(TableRow, 1), (BlockKind::CELL, 2), (BlockKind::CELL, 2)];
                [&[(BlockKind::Table(Table::NEW), 0)][..], &row, &row].concat()
            }
            _ => vec![(self.kind(), 0)],
        };
        let kinds = kinds.into_iter();
        kinds.map(|(kind, depth)| self.block(kind, depth)).collect()
    }

    pub(super) fn page(&mut self) -> Document {
        Document::new((0..5).flat_map(|_| self.piece()).collect())
    }

    /// `page` with a new word in one of its texts.
    pub(super) fn write(&mut self, page: &Document) -> Document {
        let mut blocks = page.blocks().to_vec();
        let texts = (0..blocks.len()).filter(|&at| !hides(blocks[at].kind()));
        let texts: Vec<_> = texts.collect();
        if let Some(at) = (!texts.is_empty()).then(|| texts[self.below(texts.len())]) {
            let block = &blocks[at];
            let text = format!("{} {}", block.text(), self.word());
            blocks[at] = Block::new(block.id(), text).with_kind(block.kind(), block.depth());
        }
        Document::new(blocks)
    }

    /// `old` after one to three random changes, as the editor or `mind` makes them.
    pub(super) fn change(&mut self, old: &Document) -> Document {
        let mut page = old.clone();
        for _ in 0..1 + self.below(3) {
            let mut blocks = page.blocks().to_vec();
            // The user often types in a line that is empty now, such as one that was a divider before.
            let mut own = blocks.iter();
            let empty = own.position(|block| !hides(block.kind()) && block.text().is_empty());
            let at = match empty {
                Some(at) if self.below(2) == 0 => at,
                _ => self.below(blocks.len()),
            };
            let (block, branch) = (blocks[at].clone(), at..page.children_end(at));
            let (kind, depth) = (block.kind(), block.depth());
            let tops: Vec<usize> = (0..blocks.len())
                .filter(|&at| blocks[at].depth() == 0)
                .chain([blocks.len()])
                .collect();
            let place = tops[self.below(tops.len())];
            match self.below(12) {
                0..=2 if !hides(kind) => {
                    let mut words: Vec<_> = block.text().split_whitespace().collect();
                    let word = self.word();
                    words.insert(self.below(words.len() + 1), &word);
                    blocks[at] = Block::new(block.id(), words.join(" ")).with_kind(kind, depth);
                }
                3 if self.kinds.iter().any(|own| own.code() == kind.code()) => {
                    let new = self.kind();
                    let text = if hides(new) { "" } else { block.text() };
                    blocks[at] = Block::new(block.id(), text.into()).with_kind(new, depth);
                }
                4 if !kind.is_cell()
                    && kind != BlockKind::TableRow
                    && branch.len() < blocks.len() =>
                {
                    drop(blocks.drain(branch));
                }
                5 => drop(blocks.splice(place..place, self.piece())),
                6 if depth == 0 && !branch.contains(&place) => {
                    let moved: Vec<_> = blocks.drain(branch.clone()).collect();
                    let place = if place > at {
                        place - moved.len()
                    } else {
                        place
                    };
                    blocks.splice(place..place, moved);
                }
                7 if kind == BlockKind::TableRow => {
                    let row = blocks[branch.clone()].to_vec();
                    let row = row.iter().map(|old| self.block(old.kind(), old.depth()));
                    let row: Vec<_> = row.collect();
                    blocks.splice(branch.end..branch.end, row);
                }
                // A column comes, or goes, or moves to the end.
                10 if kind.table().is_some() => {
                    let what = self.below(3);
                    let rows = branch
                        .clone()
                        .filter(|&at| blocks[at].kind() == BlockKind::TableRow);
                    for row in rows.collect::<Vec<_>>().into_iter().rev() {
                        let end = Document::new(blocks.clone()).children_end(row);
                        if what == 0 {
                            blocks.insert(row + 1, self.block(BlockKind::CELL, depth + 2));
                        } else if end > row + 2 {
                            let cell = blocks.remove(row + 1);
                            if what == 1 {
                                blocks.insert(end - 1, cell);
                            }
                        }
                    }
                }
                // A tab goes to the end of any tabs block, also of the tabs around its own ones.
                11 if kind == BlockKind::Tab => {
                    let mut moved: Vec<_> = blocks.drain(branch).collect();
                    let tabs =
                        (0..blocks.len()).filter(|&at| blocks[at].kind().active_tab().is_some());
                    let tabs: Vec<_> = tabs.collect();
                    let tabs = tabs[self.below(tabs.len())];
                    let new = blocks[tabs].depth() + 1;
                    for block in &mut moved {
                        *block = block
                            .clone()
                            .with_kind(block.kind(), block.depth() - depth + new);
                    }
                    let end = Document::new(blocks.clone()).children_end(tabs);
                    blocks.splice(end..end, moved);
                }
                // `mind block edit` gives a table or tabs the text of one line, and the line keeps the id.
                8 if kind.table().is_some() || kind.active_tab().is_some() => {
                    let line = Block::new(block.id(), self.word());
                    let line = line.with_kind(BlockKind::BulletItem, depth);
                    blocks.splice(branch, [line]);
                }
                // An assistant makes tabs of a line with lines inside it.
                9 if kind == BlockKind::BulletItem && branch.len() > 1 => {
                    let tabs = BlockKind::Tabs { active: 0 };
                    blocks[at] = Block::new(block.id(), String::new()).with_kind(tabs, depth);
                    let inside = blocks[branch].iter_mut().skip(1);
                    for child in inside.filter(|child| child.depth() == depth + 1) {
                        let text = Block::new(child.id(), child.text().to_owned());
                        *child = text.with_kind(BlockKind::Tab, depth + 1);
                    }
                }
                _ => {}
            }
            // A tabs block with no tab goes, as in the editor.
            let new = Document::new(blocks);
            page = merge(&new, &new, &new);
        }
        page
    }
}

/// `page` with the old text and kind of each line of `old` that changed, as ⌘Z gives them back.
pub(super) fn with_old_lines(old: &Document, page: &Document) -> Document {
    let is_line = |block: &Block| !hides(block.kind()) && block.kind() != BlockKind::Tab;
    let blocks = page.blocks().iter().map(|block| {
        let own = old.index_of(block.id()).map(|at| &old.blocks()[at]);
        match own.filter(|own| is_line(own) && is_line(block)) {
            Some(own) => own.clone().with_kind(own.kind(), block.depth()),
            None => block.clone(),
        }
    });
    Document::new(blocks.collect())
}

/// `page` with the top blocks of `old` that it does not have, as ⌘Z brings them back.
pub(super) fn with_removed(old: &Document, page: &Document) -> Document {
    let mut blocks = page.blocks().to_vec();
    let mut place = 0;
    for at in (0..old.blocks().len()).filter(|&at| old.blocks()[at].depth() == 0) {
        let branch = &old.blocks()[at..old.children_end(at)];
        let is_there = |block: &Block| blocks.iter().position(|own| own.id() == block.id());
        if let Some(own) = is_there(&branch[0]) {
            place = Document::new(blocks.clone()).children_end(own);
        } else if branch.iter().all(|block| is_there(block).is_none()) {
            blocks.splice(place..place, branch.to_vec());
            place += branch.len();
        }
    }
    Document::new(blocks)
}

/// The pages `pages`, short enough to read when a step fails.
pub(super) fn short(pages: &[&Document]) -> String {
    let line = |block: &Block| {
        let id = block.id().uuid().to_string();
        let (depth, kind) = (usize::from(block.depth()), block.kind().name());
        format!(
            "{:1$}{kind} {2:?} {3}\n",
            "",
            depth * 2,
            block.text(),
            &id[32..]
        )
    };
    let page = |page: &&Document| page.blocks().iter().map(line).collect::<String>();
    pages.iter().map(page).collect::<Vec<_>>().join("--\n")
}

/// How many times each word shows on `page`. No block hides a text, each part of a table or of tabs is in it, and each
/// row of a table has as many cells.
pub(super) fn words(page: &Document) -> HashMap<&str, usize> {
    let mut above: Vec<&Block> = Vec::new();
    for (at, block) in page.blocks().iter().enumerate() {
        above.truncate(block.depth().into());
        let parent = above.last().map(|parent| parent.kind());
        let is_right = match block.kind() {
            BlockKind::TableRow => parent.is_some_and(|kind| kind.table().is_some()),
            kind if kind.is_cell() => parent == Some(BlockKind::TableRow),
            BlockKind::Tab => parent.is_some_and(|kind| kind.active_tab().is_some()),
            _ => parent.is_none_or(|kind| !kind.is_table() && kind.active_tab().is_none()),
        };
        assert!(
            is_right && above.len() == usize::from(block.depth()),
            "{}",
            short(&[page])
        );
        above.push(block);
        if block.kind().table().is_some() {
            let rows = (at..page.children_end(at))
                .filter(|&at| page.blocks()[at].depth() == block.depth() + 1);
            let widths: HashSet<_> = rows.map(|row| page.children_end(row) - row).collect();
            assert_eq!(widths.len(), 1, "{}", short(&[page]));
        }
    }
    let mut words = HashMap::new();
    for block in page.blocks() {
        assert!(!hides(block.kind()) || block.text().is_empty(), "{block:?}");
        for word in block.text().split_whitespace() {
            *words.entry(word).or_default() += 1;
        }
    }
    words
}

/// The block that each block of `page` is in.
fn parents(page: &Document) -> HashMap<BlockId, Option<BlockId>> {
    let mut above: Vec<BlockId> = Vec::new();
    let blocks = page.blocks().iter().map(|block| {
        above.truncate(block.depth().into());
        let parent = above.last().copied();
        above.push(block.id());
        (block.id(), parent)
    });
    blocks.collect()
}

/// The caret after each word of `mine` that is not in `known` is after the same word when `mine` becomes `new`.
fn assert_carets_stay(known: &HashMap<&str, usize>, mine: &Document, new: &Document) {
    let ops = turn(mine, new);
    for (at, block) in mine.blocks().iter().enumerate() {
        // An artifact that shows its page cannot hold the caret.
        let is_page = |block: &Block| block.kind().artifact().is_some_and(|own| own.page);
        let own = new.index_of(block.id()).map(|at| &new.blocks()[at]);
        if is_page(block) || own.is_some_and(is_page) {
            continue;
        }
        let own = block.text().split_whitespace();
        for word in own.filter(|word| !known.contains_key(word)) {
            if mine
                .blocks()
                .iter()
                .filter(|block| block.text().contains(word))
                .count()
                > 1
            {
                continue;
            }
            let offset = block.text().find(word).unwrap() + word.len();
            let caret = Caret::new(at, offset).after_turn(mine, &ops, new);
            let text = &new.blocks()[caret.block].text()[..caret.offset];
            assert!(
                text.ends_with(word),
                "{word} {text:?}\n{}",
                short(&[mine, new])
            );
        }
    }
}

/// The user and an assistant change one page three times, and the user saves nothing. Each new word shows as many
/// times as before, and each word that both kept shows. The caret stays after its word. With a change of one side only,
/// the page is the page of this side. Both sides can bring the same block back.
#[test]
fn a_merge_loses_doubles_and_hides_no_word_of_any_kind() {
    let mut make = Make::new(17);
    for step in 0..2_000 {
        let old = make.page();
        let (mut base, mut mine, mut theirs) = (old.clone(), old.clone(), old.clone());
        if step % 3 == 0 {
            base = make.change(&old);
            mine = with_removed(&old, &base);
            theirs = mine.clone();
        }
        for round in 0..3 {
            // Both sides had these words before the round.
            let (my_start, their_start) = (mine, theirs);
            mine = make.change(&my_start);
            theirs = make.change(&their_start);
            assert_eq!(merge(&base, &base, &theirs), theirs, "step {step}");
            assert_eq!(merge(&base, &mine, &base), mine, "step {step}");

            // The user only writes in a line that the assistant leaves as it is. A cell can give two tables.
            let typed = make.write(&base);
            let mut want = theirs.blocks().to_vec();
            for (old, new) in base.blocks().iter().zip(typed.blocks()) {
                if let Some(own) = want.iter_mut().find(|own| own.id() == old.id())
                    && old != new
                    && !old.kind().is_cell()
                    && own.text() == old.text()
                    && own.kind() == old.kind()
                {
                    *own = new.clone().with_kind(own.kind(), own.depth());
                    let want = Document::new(want.clone());
                    for merged in [merge(&base, &typed, &theirs), merge(&base, &theirs, &typed)] {
                        let pages = short(&[&base, &typed, &theirs, &merged]);
                        assert!(merged == want, "step {step}, round {round}, typed\n{pages}");
                    }
                    break;
                }
            }

            let merged = merge(&base, &mine, &theirs);
            let at = |word: &str| {
                let pages = short(&[&base, &mine, &theirs, &merged]);
                format!("step {step}, round {round}: {word}\n{pages}")
            };
            let [was, start, my, their, now] =
                [&base, &my_start, &mine, &theirs, &merged].map(|page| words(page));
            for word in my.keys().chain(their.keys()) {
                let [my, their, now] =
                    [&my, &their, &now].map(|own| own.get(word).copied().unwrap_or(0));
                if !was.contains_key(word) && (my == 0 || their == 0) {
                    assert_eq!(now, my + their, "{}", at(word));
                } else if my > 0 && their > 0 {
                    assert!(now > 0, "{}", at(word));
                }
            }
            let [my_in, their_in, now_in] = [&mine, &theirs, &merged].map(parents);
            // Each side can remove another tab, and then the tabs block goes. The depth can change, when the parent went.
            let parts = base.blocks().iter();
            for block in parts.filter(|block| block.kind().active_tab().is_none()) {
                let same = |page: &Document| {
                    let own = page
                        .index_of(block.id())
                        .map(|at| page.blocks()[at].clone());
                    own.is_some_and(|own| {
                        own.clone().with_kind(own.kind(), block.depth()) == *block
                    })
                };
                // A tab is a line when one side took its tabs block away, or moved it to tabs that went.
                let has_gone = block.kind() == BlockKind::Tab
                    && [&my_in, &their_in].into_iter().any(|own| {
                        let tabs = own.get(&block.id()).copied().flatten();
                        let tabs = tabs.and_then(|tabs| merged.index_of(tabs));
                        tabs.is_none_or(|at| merged.blocks()[at].kind().active_tab().is_none())
                    });
                assert!(
                    has_gone || !(same(&mine) && same(&theirs)) || same(&merged),
                    "{}",
                    at(block.text())
                );
            }
            // A block that both sides keep in the same block stays in it. Only a tab can stay in a tabs block. When a
            // line with blocks in it became a divider or an image and keeps its text, they stay in the new divider or
            // image after it.
            for (block, parent) in now_in {
                let parents = [&my_in, &their_in].map(|own| own.get(&block).copied().flatten());
                let [Some(my), Some(their)] = parents else {
                    continue;
                };
                let Some(place) = merged.index_of(my).filter(|_| my == their) else {
                    continue;
                };
                let is_tabs = merged.blocks()[place].kind().active_tab().is_some();
                let next = merged.blocks().get(place + 1);
                let is_split = next.is_some_and(|next| {
                    matches!(next.kind(), BlockKind::Divider | BlockKind::Image(_))
                        && parent == Some(next.id())
                });
                assert!(
                    is_tabs || is_split || parent == Some(my),
                    "{}",
                    at("parent")
                );
            }
            assert_carets_stay(&start, &mine, &merged);
            // A second merge changes nothing more, and no tabs block is new.
            assert_eq!(merge(&theirs, &merged, &theirs), merged, "{}", at("again"));
            let blocks = merged.blocks().iter();
            for tabs in blocks.filter(|block| block.kind().active_tab().is_some()) {
                let is_old = |page: &Document| page.index_of(tabs.id()).is_some();
                assert!(is_old(&mine) || is_old(&theirs), "{}", at("tabs"));
            }
            // The app now knows the page of the assistant, and has the merged page.
            base = theirs.clone();
            mine = merged;
        }
    }
}
