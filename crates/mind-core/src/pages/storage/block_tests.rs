//! What: This file is responsible for the tests of the save of a page that another program changed.
//! Why: a save over a change that the app does not know loses text or breaks a table.
//! How: two handles to one file, one of the app and one of an assistant. The assistant saves first.

use std::{collections::HashMap, env, fs};

use futures_executor::block_on;
use mind_editor::{Block, BlockId, Document};
use uuid::Uuid;

use super::blocks::KnownBlock;
use crate::{Database, Error, PageId, PagesService, markdown};

/// The app saves over the text that it knows. When the command changed, moved, or removed the block,
/// put a block before it, or removed the block before a new block, the app gets the page of the
/// database, and the change of the command stays.
#[test]
fn a_save_never_writes_over_a_change_that_the_app_does_not_know() {
    let folder = env::temp_dir().join(format!("mind-known-{}", Uuid::now_v7()));
    let path = folder.join("mind.db");
    let app = PagesService::new(&Database::open(&path).unwrap());
    let command = PagesService::new(&Database::open(&path).unwrap().by("Amp"));
    let block = |text: &str| Block::new(BlockId::new(), text.to_owned());
    let known = |document: &Document, at: usize| -> KnownBlock {
        let blocks = document.blocks();
        let before = at.checked_sub(1).map(|before| blocks[before].id());
        Some((before, blocks[at].clone()))
    };
    type Change = fn(&mut Vec<Block>);
    let changes: [(Change, bool); 6] = [
        (
            |blocks| blocks[1] = Block::new(blocks[1].id(), "x".into()),
            true,
        ),
        (|blocks| blocks.swap(1, 2), true),
        (|blocks| drop(blocks.remove(1)), true),
        (
            |blocks| blocks.insert(1, Block::new(BlockId::new(), "x".into())),
            true,
        ),
        // A change at another place is not in the way.
        (
            |blocks| blocks[3] = Block::new(blocks[3].id(), "x".into()),
            false,
        ),
        (
            |blocks| blocks.push(Block::new(BlockId::new(), "x".into())),
            false,
        ),
    ];
    for (index, (change, in_the_way)) in changes.into_iter().enumerate() {
        let lines = ["a", "b", "c", "d"].map(str::to_owned).to_vec();
        let id = block_on(app.add("Page", lines)).unwrap();
        let (_, base) = block_on(app.open(id)).unwrap();
        let mut blocks = base.blocks().to_vec();
        change(&mut blocks);
        let theirs = Document::new(blocks);
        block_on(command.save_merged(id, base.clone(), theirs.clone())).unwrap();

        let mut blocks = base.blocks().to_vec();
        blocks[1] = Block::new(blocks[1].id(), "b typed".into());
        let mine = Document::new(blocks);
        let versions = HashMap::from([(base.blocks()[1].id(), known(&base, 1))]);
        let answer = block_on(app.save_known(id, &mine, versions)).unwrap();
        assert_eq!(answer.is_some(), in_the_way, "change {index}");
        let saved = block_on(app.open(id)).unwrap().1;
        match answer {
            Some(page) => assert_eq!((&page, &saved), (&theirs, &theirs)),
            None => assert_eq!(saved.blocks()[1].text(), "b typed"),
        }
    }

    // The app added a block after a block that the command removed.
    let id = block_on(app.add("Page", vec!["a".into(), "b".into()])).unwrap();
    let (_, base) = block_on(app.open(id)).unwrap();
    let theirs = Document::new(base.blocks()[..1].to_vec());
    block_on(command.save_merged(id, base.clone(), theirs.clone())).unwrap();
    let new = block("new");
    let mine = Document::new([base.blocks(), std::slice::from_ref(&new)].concat());
    let versions = HashMap::from([(new.id(), None)]);
    let answer = block_on(app.save_known(id, &mine, versions)).unwrap();
    assert_eq!(answer, Some(theirs));

    // The user deleted the page for ever.
    let gone = PageId(Uuid::now_v7());
    let saved = block_on(command.save_merged(gone, base, mine));
    assert!(matches!(saved, Err(Error::Changed)));
    fs::remove_dir_all(folder).unwrap();
}

/// The command put a block at the end of the page. The app saves a new text at another place, but it first gets the
/// page of the database when a block came, went, moved, or got another depth: the new block can be a part of the
/// same table.
#[test]
fn a_new_order_of_the_blocks_waits_for_the_page_of_the_database() {
    let folder = env::temp_dir().join(format!("mind-order-{}", Uuid::now_v7()));
    let path = folder.join("mind.db");
    let app = PagesService::new(&Database::open(&path).unwrap());
    let command = PagesService::new(&Database::open(&path).unwrap().by("Amp"));
    type Change = fn(&mut Vec<Block>);
    let changes: [(Change, bool); 6] = [
        (
            |blocks| blocks[1] = Block::new(blocks[1].id(), "typed".into()),
            false,
        ),
        (
            |blocks| blocks.insert(1, Block::new(BlockId::new(), "new".into())),
            true,
        ),
        (|blocks| drop(blocks.remove(1)), true),
        (|blocks| drop(blocks.pop()), true),
        (|blocks| blocks.swap(0, 1), true),
        (
            |blocks| blocks[1] = blocks[1].clone().with_kind(blocks[1].kind(), 1),
            true,
        ),
    ];
    for (index, (change, waits)) in changes.into_iter().enumerate() {
        let lines = ["a", "b", "c", "d"].map(str::to_owned).to_vec();
        let id = block_on(app.add("Page", lines)).unwrap();
        let base = block_on(app.text(id)).unwrap();
        let end = Block::new(BlockId::new(), "end".into());
        let theirs = Document::new([base.blocks(), &[end]].concat());
        block_on(command.save_merged(id, base.clone(), theirs.clone())).unwrap();

        let mut blocks = base.blocks().to_vec();
        change(&mut blocks);
        let mine = Document::new(blocks);
        // The blocks at another place than before, as the app has them.
        let places = |page: &Document| -> HashMap<BlockId, (Option<BlockId>, Block)> {
            let blocks = page.blocks().iter().enumerate();
            let before = |at: usize| at.checked_sub(1).map(|at| page.blocks()[at].id());
            blocks
                .map(|(at, block)| (block.id(), (before(at), block.clone())))
                .collect()
        };
        let (old, new) = (places(&base), places(&mine));
        let ids = old.keys().chain(new.keys());
        let known = ids
            .filter(|id| old.get(id) != new.get(id))
            .map(|id| (*id, old.get(id).cloned()))
            .collect();
        let answer = block_on(app.save_known(id, &mine, known)).unwrap();
        assert_eq!(answer, waits.then_some(theirs), "change {index}");
    }
    fs::remove_dir_all(folder).unwrap();
}

/// Two programs read one table. One adds a row and the other one a column. The second assistant must read the page
/// again, and the page keeps one table. The user gets both tables, thus no text goes.
#[test]
fn an_assistant_never_makes_a_second_table() {
    let folder = env::temp_dir().join(format!("mind-tables-{}", Uuid::now_v7()));
    let db = Database::open(folder.join("mind.db")).unwrap();
    let [user, one, two] =
        [db.clone(), db.by("Amp"), db.by("Claude Code")].map(|db| PagesService::new(&db));
    let id = block_on(user.add("Page", vec![])).unwrap();
    let empty = block_on(user.text(id)).unwrap();
    let table = Document::new(markdown::read("| a | b |\n| - | - |\n| c | d |"));
    let base = block_on(user.save_merged(id, empty, table)).unwrap();
    let edited = |text| markdown::edit(&base, text).unwrap();
    let row = edited("| a | b |\n| - | - |\n| c | d |\n| e | f |");
    let column = edited("| a | b | g |\n| - | - | - |\n| c | d | h |");
    let page = block_on(one.save_merged(id, base.clone(), row)).unwrap();

    let answer = block_on(two.save_merged(id, base.clone(), column.clone()));
    assert!(matches!(answer, Err(Error::Changed)));
    assert_eq!(block_on(user.text(id)).unwrap(), page);
    let both = block_on(user.save_merged(id, base, column)).unwrap();
    let tables = both.blocks().iter();
    assert_eq!(
        tables
            .filter(|block| block.kind().table().is_some())
            .count(),
        2
    );
    fs::remove_dir_all(folder).unwrap();
}
