//! What: This file is responsible for the tests of Undo of a change to the text of a page.
//! Why: Undo comes some minutes after the change, and the user can have changed the page since. It must take back the
//! whole change and no word of the user, or it must change nothing.
//! How: random changes of an assistant and of the user go through the real services. A second, simple form of the rule
//! gives the page that Undo must give. Fixed cases have the pages that an older Undo damaged.

use std::{collections::HashSet, fs};

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Document, Table};

use super::{
    kind_tests::{Make, short, with_old_lines, with_removed, words},
    tests::open,
};
use crate::{AssistantsService, ChangeId, Error, HistoryService, PagesService};

/// The page after Undo of the change from `before` to `after`, when the page is `now`. `None` when the page changed later
/// at a place that the change touched, or in its blocks when the change is more than a new text.
fn undone(before: &Document, after: &Document, now: &Document) -> Option<Document> {
    fn find(page: &Document, id: BlockId) -> Option<&Block> {
        page.index_of(id).map(|at| &page.blocks()[at])
    }
    let places = |page: &Document| -> Vec<_> {
        let blocks = page.blocks().iter();
        blocks
            .map(|block| (block.id(), block.kind().code(), block.depth()))
            .collect()
    };
    let is_text = places(before) == places(after);
    let ids = [before, after].map(|page| page.blocks().iter().map(Block::id));
    let ids: HashSet<_> = ids.into_iter().flatten().collect();
    let is_touched = |id: BlockId| find(before, id) != find(after, id);
    let mut touched = ids.into_iter().filter(|&id| is_touched(id));
    if touched.any(|id| find(now, id) != find(after, id))
        || !is_text && places(now) != places(after)
    {
        return None;
    }
    let blocks = if is_text { now } else { before }.blocks().iter();
    let blocks = blocks.map(|block| {
        let side = if is_touched(block.id()) { before } else { now };
        find(side, block.id()).unwrap().clone()
    });
    Some(Document::new(blocks.collect()))
}

/// An assistant changes a page one to three times, and then the user changes it, often after ⌘Z, which gives removed
/// blocks and old lines back. Each Undo gives the page of `undone`, or it changes nothing. With no change of the user,
/// it never refuses.
#[test]
fn undo_takes_back_the_whole_change_or_nothing() {
    let (folder, db, file) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let assistants = AssistantsService::new(&db);
    let mut make = Make::new(23);
    let (mut refused, mut kept) = (0, 0);
    for step in 0..400 {
        let id = block_on(user.add("Plan", Vec::new())).unwrap();
        let text = || block_on(user.text(id)).unwrap();
        let save = |pages: &PagesService, new: &Document| {
            let old = text();
            let ids = old.blocks().iter().chain(new.blocks()).map(Block::id);
            block_on(pages.save_changes(id, new, ids.collect())).unwrap();
        };
        let mut pages = vec![make.page()];
        save(&user, &pages[0]);
        let mut changes = Vec::new();
        for _ in 0..1 + step % 3 {
            let before = pages.last().unwrap();
            let after = make.change(before);
            if after != *before {
                save(&claude, &after);
                let sql = "SELECT id FROM assistant_change ORDER BY id DESC LIMIT 1";
                changes.push(ChangeId(file.query_row(sql, [], |row| row.get(0)).unwrap()));
                pages.push(after);
            }
        }
        let after = pages.last().unwrap();
        let mine = match make.below(5) {
            0 => after.clone(),
            1 => make.change(after),
            2 => make.change(&with_removed(&pages[0], after)),
            3 => make.change(&with_old_lines(&pages[0], after)),
            _ => make.write(after),
        };
        let is_alone = mine == *after;
        if !is_alone {
            save(&user, &mine);
        }
        for change in changes.into_iter().rev() {
            let (after, now) = (pages.pop().unwrap(), text());
            let before = pages.last().unwrap();
            let want = undone(before, &after, &now);
            let result = block_on(assistants.undo(change));
            let at = || {
                let pages = short(&[before, &after, &now, &text()]);
                format!("step {step}, {result:?}\n{pages}")
            };
            match (&want, &result) {
                (Some(want), Ok(())) => {
                    assert_eq!(text(), *want, "{}", at());
                    kept += usize::from(!is_alone);
                }
                (None, Err(Error::PageChanged)) => {
                    assert!(!is_alone && text() == now, "{}", at());
                    refused += 1;
                }
                _ => panic!("{}", at()),
            }
            words(&text());
        }
    }
    assert!(refused > 100 && kept > 30, "{refused} {kept}");
    fs::remove_dir_all(folder).unwrap();
}

/// Undo changes nothing when the user changed the same line since. A mix of the two texts could write a line two times,
/// put a text into a divider, or bring rows back with no table.
#[test]
fn undo_says_no_when_the_user_changed_the_same_lines() {
    let (folder, db, _) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let (assistants, history) = (AssistantsService::new(&db), HistoryService::new(&db));
    let ids: Vec<BlockId> = (0..6).map(|_| BlockId::new()).collect();
    let page = |blocks: &[(usize, &str, BlockKind, u8)]| {
        let blocks = blocks.iter().map(|&(id, text, kind, depth)| {
            Block::new(ids[id], text.to_owned()).with_kind(kind, depth)
        });
        Document::new(blocks.collect())
    };
    use BlockKind::{BulletItem, Divider, Heading1, Paragraph, TableRow};
    let one = (0, "one", Paragraph, 0);
    let line = |text| (1, text, Paragraph, 0);
    let divider = (1, "", Divider, 0);
    let table = [
        one,
        (1, "", BlockKind::Table(Table::NEW), 0),
        (2, "", TableRow, 1),
        (3, "Tent", BlockKind::CELL, 2),
    ];
    // The page, the page of the assistant, and the page of the user after it.
    let cases = [
        // The assistant changes or removes a line. The user takes it back with ⌘Z and writes.
        [
            vec![one, line("buy milk")],
            vec![one, line("get tea")],
            vec![one, line("buy oat milk")],
        ],
        [
            vec![one, line("buy milk")],
            vec![one],
            vec![one, line("buy oat milk")],
        ],
        // The assistant changes only the text, and the user changes only the kind.
        [
            vec![one, line("two")],
            vec![one, line("2")],
            vec![one, (1, "2", Heading1, 0)],
        ],
        [
            vec![one, line("two")],
            vec![one, line("")],
            vec![one, divider],
        ],
        // The assistant makes an empty line of a divider, and the user writes there.
        [
            vec![one, divider],
            vec![one, line("")],
            vec![one, line("hello")],
        ],
        // The assistant makes a line of a table, and the user removes the line.
        [
            table.to_vec(),
            vec![one, (1, "shop", BulletItem, 0)],
            vec![one],
        ],
        // The user removes the row that the assistant left, or adds a line to the page.
        [
            table.to_vec(),
            vec![one],
            vec![one, (4, "new", Paragraph, 0)],
        ],
        // The assistant adds a line, and the user puts it into another one.
        [
            vec![one],
            vec![one, line("two")],
            vec![one, (1, "two", Paragraph, 1)],
        ],
    ];
    for (step, pages) in cases.iter().enumerate() {
        let [before, after, mine] = [0, 1, 2].map(|at| page(&pages[at]));
        let id = block_on(user.add("Plan", vec!["x".into()])).unwrap();
        let save = |pages: &PagesService, new: &Document| {
            let old = block_on(pages.text(id)).unwrap();
            block_on(pages.save_merged(id, old, new.clone())).unwrap();
        };
        save(&user, &before);
        save(&claude, &after);
        save(&user, &mine);
        let last = block_on(assistants.last_change()).unwrap().unwrap();
        let result = block_on(assistants.undo(last));
        assert!(matches!(result, Err(Error::PageChanged)), "step {step}");
        assert_eq!(block_on(user.text(id)).unwrap(), mine, "step {step}");
        assert_eq!(block_on(assistants.last_change()).unwrap(), Some(last));
        // The last version is the page of the assistant, and the one before it the old page.
        let versions = block_on(history.list(id)).unwrap();
        let old = versions
            .iter()
            .filter_map(|version| version.id())
            .nth(1)
            .unwrap();
        let shown = |page: &Document| {
            short(&[page])
                .lines()
                .map(|line| line[..line.len() - 5].to_owned())
                .collect::<Vec<_>>()
        };
        let restored = block_on(history.restore(id, old)).unwrap().1;
        assert_eq!(shown(&restored), shown(&before), "step {step}");
        // The next page has the same blocks, thus they leave this one.
        save(
            &user,
            &Document::new(vec![Block::new(BlockId::new(), "x".into())]),
        );
    }
    fs::remove_dir_all(folder).unwrap();
}

/// A change from the first build with assistants has no list of the blocks after a new kind, and not all values of a
/// changed line. Undo cannot tell what the user changed since, thus it changes nothing.
#[test]
fn undo_says_no_when_an_old_change_has_not_all_values() {
    let (folder, db, file) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let assistants = AssistantsService::new(&db);
    for (text, kind, gone) in [
        (
            "",
            BlockKind::Paragraph,
            "name IN ('kind', 'data', 'asset', 'depth')",
        ),
        ("one", BlockKind::Quote, "kind = 'page_blocks'"),
    ] {
        let id = block_on(user.add("Plan", vec!["one".into()])).unwrap();
        let old = block_on(user.text(id)).unwrap();
        let line = Block::new(old.blocks()[0].id(), text.into()).with_kind(kind, 0);
        let new = Document::new(vec![line]);
        block_on(claude.save_merged(id, old, new.clone())).unwrap();
        file.execute(&format!("DELETE FROM assistant_cell WHERE {gone}"), [])
            .unwrap();
        let last = block_on(assistants.last_change()).unwrap().unwrap();
        let result = block_on(assistants.undo(last));
        assert!(
            matches!(result, Err(Error::PageChanged)),
            "{gone}: {result:?}"
        );
        assert_eq!(block_on(user.text(id)).unwrap(), new);
    }
    fs::remove_dir_all(folder).unwrap();
}
