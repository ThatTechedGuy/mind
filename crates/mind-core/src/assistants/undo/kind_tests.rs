//! What: This file is responsible for the tests of a merge and of Undo with each kind of block.
//! Why: a rule that is right for one kind or for a live merge can lose, double, or hide a word in another kind or
//! in Undo, and nobody sees it at once.
//! How: random pages have each kind of block, and random changes write words that are there once. After a merge or
//! Undo, a test counts the words that show and looks for the word at the caret.

use std::{collections::HashMap, fs, mem::discriminant};

use futures_executor::block_on;
use mind_editor::{Artifact, Block, BlockId, BlockKind, Caret, Document, Table, merge, turn};

use super::tests::{open, random, undo_last};
use crate::{ChangeId, Error, PagesService};

/// Whether a text in this kind of block is not on the screen. An artifact shows its text as a page or as code.
fn hides(kind: BlockKind) -> bool {
    use BlockKind::{Divider, Image, Table, TableRow, Tabs};
    matches!(kind, Divider | Image(_) | Tabs { .. } | Table(_) | TableRow)
}

/// Gives random numbers, blocks, and words. No word comes two times.
struct Make {
    seed: u64,
    words: usize,
    /// Each kind that is no part of a table or tabs, also with its other views.
    kinds: Vec<BlockKind>,
}

impl Make {
    fn new(seed: u64) -> Self {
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

    fn below(&mut self, n: usize) -> usize {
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

    /// A new block, tabs, or a table.
    fn piece(&mut self) -> Vec<Block> {
        use BlockKind::{Paragraph, Tab, TableRow, Tabs};
        let kinds = match self.below(6) {
            0 => {
                let tab = [(Tab, 1), (Paragraph, 2)];
                [&[(Tabs { active: 0 }, 0)][..], &tab, &tab].concat()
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

    fn page(&mut self) -> Document {
        Document::new((0..5).flat_map(|_| self.piece()).collect())
    }

    /// `old` after one to three random changes, as the editor or `mind` makes them.
    fn change(&mut self, old: &Document) -> Document {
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
            match self.below(8) {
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
                _ => {}
            }
            // A tabs block with no tab goes, as in the editor.
            let new = Document::new(blocks);
            page = merge(&new, &new, &new);
        }
        page
    }
}

/// `page` with the top blocks of `old` that it does not have, as ⌘Z brings them back.
fn with_removed(old: &Document, page: &Document) -> Document {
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
fn short(pages: &[&Document]) -> String {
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

/// How many times each word shows on `page`. No block hides a text.
fn words(page: &Document) -> HashMap<&str, usize> {
    let mut words = HashMap::new();
    for block in page.blocks() {
        assert!(!hides(block.kind()) || block.text().is_empty(), "{block:?}");
        for word in block.text().split_whitespace() {
            *words.entry(word).or_default() += 1;
        }
    }
    words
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

/// The user and an assistant change one page. Each new word shows once, and each word that both kept shows. The caret
/// stays after its word. With a change of one side only, the page is the page of this side. Both sides can bring the
/// same block back.
#[test]
fn a_merge_loses_doubles_and_hides_no_word_of_any_kind() {
    let mut make = Make::new(17);
    for step in 0..3_000 {
        let old = make.page();
        let (base, start) = match step % 3 {
            0 => {
                let base = make.change(&old);
                let back = with_removed(&old, &base);
                (base, back)
            }
            _ => (old.clone(), old),
        };
        let (mine, theirs) = (make.change(&start), make.change(&start));
        assert_eq!(merge(&base, &base, &theirs), theirs, "step {step}");
        assert_eq!(merge(&base, &mine, &base), mine, "step {step}");

        let merged = merge(&base, &mine, &theirs);
        let [was, first, my, their, now] =
            [&base, &start, &mine, &theirs, &merged].map(|page| words(page));
        for word in my.keys().chain(their.keys()) {
            let count = now.get(word).copied().unwrap_or(0);
            if !was.contains_key(word) && !first.contains_key(word) {
                assert_eq!(
                    count,
                    1,
                    "step {step}: {word}\n{}",
                    short(&[&base, &mine, &theirs, &merged])
                );
            } else if my.contains_key(word) && their.contains_key(word) {
                assert!(count > 0, "step {step}: {word}");
            }
        }

        // Each side can remove another tab, and then the tabs block goes. The depth can change, when the parent went.
        let parts = base.blocks().iter();
        for block in parts.filter(|block| block.kind().active_tab().is_none()) {
            let same = |page: &Document| {
                let own = page
                    .index_of(block.id())
                    .map(|at| page.blocks()[at].clone());
                own.is_some_and(|own| own.clone().with_kind(own.kind(), block.depth()) == *block)
            };
            assert!(
                !(same(&mine) && same(&theirs)) || same(&merged),
                "step {step}: {block:?}"
            );
        }

        assert_carets_stay(&first, &mine, &merged);
    }
}

/// An assistant changes a page, and then the user changes it, often after ⌘Z, which brings removed blocks back. After
/// Undo, each word of the user shows once, and so does each word of a block that came back. With no change of the user,
/// Undo gives the old page. A refused Undo changes nothing.
#[test]
fn undo_loses_doubles_and_hides_no_word_of_any_kind() {
    let (folder, db, file) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let mut make = Make::new(23);
    for step in 0..300 {
        let id = block_on(user.add("Plan", Vec::new())).unwrap();
        let text = || block_on(user.text(id)).unwrap();
        let save = |pages: &PagesService, new: &Document| {
            let old = text();
            let ids = old.blocks().iter().chain(new.blocks()).map(Block::id);
            block_on(pages.save_changes(id, new, ids.collect())).unwrap();
        };
        let before = make.page();
        save(&user, &before);
        let after = make.change(&before);
        if after == before {
            continue;
        }
        save(&claude, &after);
        if step % 4 == 0 {
            undo_last(&db, &file);
            assert_eq!(text(), before, "step {step}");
            continue;
        }
        let back = match step % 4 {
            1 => after.clone(),
            _ => with_removed(&before, &after),
        };
        let mine = make.change(&back);
        save(&user, &mine);
        let sql = "SELECT id FROM assistant_change ORDER BY id DESC LIMIT 1";
        let change = ChangeId(file.query_row(sql, [], |row| row.get(0)).unwrap());
        match block_on(crate::AssistantsService::new(&db).undo(change)) {
            Err(Error::TableChanged) => assert_eq!(text(), mine, "step {step}"),
            answer => answer.unwrap(),
        }
        let undone = text();
        let [old, theirs, start, my, now] =
            [&before, &after, &back, &mine, &undone].map(|page| words(page));
        assert_carets_stay(&start, &mine, &undone);
        for word in my.keys() {
            let is_new = !start.contains_key(word);
            let came_back = old.contains_key(word) && !theirs.contains_key(word);
            if is_new || came_back {
                let count = now.get(word).copied().unwrap_or(0);
                assert_eq!(
                    count,
                    1,
                    "step {step}: {word}\n{}",
                    short(&[&before, &after, &mine, &undone])
                );
            }
        }
    }
    fs::remove_dir_all(folder).unwrap();
}

/// An assistant makes an empty line of a divider, and the user writes in it. After Undo, the divider is there again, and
/// the text shows before it.
#[test]
fn undo_of_a_removed_divider_keeps_the_new_text_of_the_line() {
    let (folder, db, file) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let id = block_on(user.add("Plan", vec!["one".into()])).unwrap();
    let line = BlockId::new();
    let save = |pages: &PagesService, text: &str, kind| {
        let one = block_on(user.text(id)).unwrap().blocks()[0].clone();
        let new = Document::new(vec![one, Block::new(line, text.into()).with_kind(kind, 0)]);
        block_on(pages.save_changes(id, &new, vec![line])).unwrap();
    };
    save(&user, "", BlockKind::Divider);
    save(&claude, "", BlockKind::Paragraph);
    save(&user, "hello", BlockKind::Paragraph);
    undo_last(&db, &file);
    let undone = block_on(user.text(id)).unwrap();
    let blocks = undone.blocks().iter();
    let blocks: Vec<_> = blocks.map(|block| (block.kind(), block.text())).collect();
    let want = [
        (BlockKind::Paragraph, "one"),
        (BlockKind::Paragraph, "hello"),
        (BlockKind::Divider, ""),
    ];
    assert_eq!(blocks, want);
    fs::remove_dir_all(folder).unwrap();
}
