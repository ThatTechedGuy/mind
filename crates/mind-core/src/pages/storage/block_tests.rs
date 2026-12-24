//! What: This file is responsible for the tests of the save of a page that another program changed.
//! Why: a save over a change that the app does not know loses text or breaks a table.
//! How: two handles to one file, one of the app and one of an assistant. The assistant saves first.

use std::{collections::HashMap, env, fs};

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Colour, Document, merge};
use uuid::Uuid;

use crate::{Database, Error, PageId, PagesService, markdown};

type Change = fn(&mut Vec<Block>);

/// The app saves its change over the blocks that it knows, and a command changed the page first. When both changed
/// one block, or when a block of the app came, went, moved, or got another depth and the page of the command has
/// other blocks or depths, the app gets the page of the database. The change of the command always stays.
#[test]
fn a_save_never_writes_over_a_change_that_the_app_does_not_know() {
    let folder = env::temp_dir().join(format!("mind-known-{}", Uuid::now_v7()));
    let path = folder.join("mind.db");
    let app = PagesService::new(&Database::open(&path).unwrap());
    let command = PagesService::new(&Database::open(&path).unwrap().by("Amp"));
    let types: Change = |blocks| blocks[1] = Block::new(blocks[1].id(), "typed".into());
    let adds: Change = |blocks| blocks.insert(1, Block::new(BlockId::new(), "new".into()));
    let ends: Change = |blocks| blocks.push(Block::new(BlockId::new(), "end".into()));
    let removes: Change = |blocks| drop(blocks.remove(1));
    let shortens: Change = |blocks| drop(blocks.pop());
    let swaps: Change = |blocks| blocks.swap(1, 2);
    let turns: Change = |blocks| blocks.swap(2, 3);
    let quotes: Change = |blocks| blocks[1] = blocks[1].clone().with_kind(BlockKind::Quote, 0);
    let indents: Change = |blocks| blocks[1] = blocks[1].clone().with_kind(blocks[1].kind(), 1);
    let colours: Change = |blocks| {
        let kind = BlockKind::Callout {
            colour: Colour::Red,
        };
        blocks[0] = blocks[0].clone().with_kind(kind, 0);
    };
    let lists: Change = |blocks| blocks[3] = blocks[3].clone().with_kind(BlockKind::BulletItem, 0);
    let other: Change = |blocks| blocks[3] = Block::new(blocks[3].id(), "x".into());
    let deep: Change = |blocks| blocks[3] = blocks[3].clone().with_kind(blocks[3].kind(), 1);
    // The change of the app, the change of the command, and whether the app gets the page of the database.
    let cases = [
        (types, types, true),
        (types, swaps, true),
        (types, removes, true),
        (types, adds, true),
        (types, other, false),
        (types, ends, false),
        (colours, ends, false),
        (quotes, ends, true),
        (adds, ends, true),
        (adds, turns, true),
        (removes, ends, true),
        (shortens, ends, true),
        (swaps, ends, true),
        (indents, ends, true),
        (removes, deep, true),
        (removes, lists, true),
        (removes, other, false),
        // The app adds a block after a block that the command removed.
        (ends, shortens, true),
    ];
    for (index, (change, by_command, waits)) in cases.into_iter().enumerate() {
        let lines = ["a", "b", "c", "d"].map(str::to_owned).to_vec();
        let id = block_on(app.add("Page", lines)).unwrap();
        let old = block_on(app.text(id)).unwrap();
        let mut blocks = old.blocks().to_vec();
        let kind = BlockKind::Callout {
            colour: Colour::Gray,
        };
        blocks[0] = blocks[0].clone().with_kind(kind, 0);
        let base = block_on(app.save_merged(id, old, Document::new(blocks))).unwrap();
        let [mine, theirs] = [change, by_command].map(|change| {
            let mut blocks = base.blocks().to_vec();
            change(&mut blocks);
            Document::new(blocks)
        });
        block_on(command.save_merged(id, base.clone(), theirs.clone())).unwrap();

        // The blocks that the app changed, as it had them.
        let versions = |page: &Document| -> HashMap<BlockId, (Option<BlockId>, Block)> {
            let mut before = None;
            let blocks = page.blocks().iter();
            blocks
                .map(|block| (block.id(), (before.replace(block.id()), block.clone())))
                .collect()
        };
        let (old, new) = (versions(&base), versions(&mine));
        let known = (old.keys().chain(new.keys()))
            .filter(|id| old.get(id) != new.get(id))
            .map(|id| (*id, old.get(id).cloned()))
            .collect();
        let answer = block_on(app.save_known(id, &mine, known)).unwrap();
        assert_eq!(answer, waits.then(|| theirs.clone()), "case {index}");
        let want = match waits {
            true => theirs,
            false => merge(&base, &mine, &theirs),
        };
        assert_eq!(block_on(app.text(id)).unwrap(), want, "case {index}");
    }

    // The user deleted the page for ever.
    let (gone, page) = (PageId(Uuid::now_v7()), Document::new(vec![]));
    let new = Document::new(markdown::read("new"));
    let known = HashMap::from([(new.blocks()[0].id(), Some((None, new.blocks()[0].clone())))]);
    assert_eq!(block_on(app.save_known(gone, &new, known)).unwrap(), None);
    let saved = block_on(command.save_merged(gone, page, new));
    assert!(matches!(saved, Err(Error::Changed)));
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
