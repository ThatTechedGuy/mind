//! What: This file is responsible for the test of the marks of sync with random edits through each
//! service. It also writes the rows on a second device.
//! Why: each service writes its tables in its own way, as the user and as an assistant. A change that
//! sync misses, or an agreed version that a later change loses, stays wrong on the other devices.
//! How: a linear congruential generator, as in the other tests of Mind, picks the edits. Before them, the
//! test makes a full copy of the data, and after them it checks the unsent rows against the copy. Then a
//! second device takes the rows, and must have the same data and nothing to send.

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Document};
use rusqlite::Connection;

use super::{
    rows::{Row, apply, mark_agreed},
    tests::{agree_all, all_unsent, check, copy, open, rows, second, send, without_people},
};
use crate::{
    AssetsService, AssistantsService, Change, Database, DatabasesService, Error, FieldKind,
    HistoryService, Layout, PageId, PagePlace, PagesService, PeopleService, Result, Setting,
    SettingsService, SyncService, Value,
};

/// A number from 0 to `n` − 1, from a linear congruential generator.
fn random(seed: &mut u64, n: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as usize % n
}

/// The notes of the test and the services of the user and of an assistant.
pub(super) struct Notes {
    user: Database,
    claude: Database,
    /// Each page that the test made, also the ones that went.
    pub(super) pages: Vec<PageId>,
    pub(super) databases: Vec<PageId>,
    seed: u64,
    /// The tag of the words of these notes, and the number of words that they wrote.
    tag: u64,
    words: usize,
}

impl Notes {
    /// The notes of `db`, whose edits come from `seed`.
    pub(super) fn new(db: &Database, seed: u64) -> Self {
        Self {
            claude: db.by("Claude Code"),
            user: db.clone(),
            pages: Vec::new(),
            databases: Vec::new(),
            seed,
            tag: seed,
            words: 0,
        }
    }

    /// A word that no other edit writes.
    fn word(&mut self) -> String {
        self.words += 1;
        format!("n{}w{}", self.tag, self.words)
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[random(&mut self.seed, items.len())]
    }

    /// The database of the user or of the assistant, at random.
    fn someone(&mut self) -> Database {
        let both = [self.user.clone(), self.claude.clone()];
        both[random(&mut self.seed, 2)].clone()
    }

    fn page(&mut self) -> PageId {
        let pages = self.pages.clone();
        self.pick(&pages)
    }

    /// Makes the first notes: pages in pages, a database with values, a picture, a favourite, and a page in
    /// the Trash.
    pub(super) fn start(&mut self) {
        let pages = PagesService::new(&self.user);
        let top = block_on(pages.add("Plan", vec!["a".into(), "b".into(), "c".into()])).unwrap();
        let inside = block_on(pages.add_text("Inside", Document::new(vec![]), Some(top))).unwrap();
        let trashed = block_on(pages.create(None)).unwrap().id();
        block_on(pages.trash(vec![trashed])).unwrap();
        block_on(pages.set_favourites(vec![top], true)).unwrap();
        self.pages.extend([top, inside.id(), trashed]);
        let database = block_on(DatabasesService::new(&self.user).create(Some(top))).unwrap();
        self.pages.push(database.id());
        self.databases.push(database.id());
        for kind in [
            FieldKind::Text,
            FieldKind::Number,
            FieldKind::Choice,
            FieldKind::Checkbox,
        ] {
            self.add_field(kind).unwrap();
        }
        for _ in 0..3 {
            self.add_row().unwrap();
        }
        for _ in 0..6 {
            self.set_value().unwrap();
        }
        block_on(AssetsService::new(&self.user).add_to_page(top, png(4))).unwrap();
        block_on(PeopleService::new(&self.user).set_my_name("Sam Lee")).unwrap();
    }

    fn add_field(&mut self, kind: FieldKind) -> Result<()> {
        let id = self.databases[0];
        let databases = DatabasesService::new(&self.someone());
        let content = block_on(databases.load(id)).unwrap();
        let (_, changes) = content.add_field(kind);
        block_on(databases.save(id, changes, vec![]))
    }

    fn add_row(&mut self) -> Result<()> {
        let id = self.databases[0];
        let databases = DatabasesService::new(&self.someone());
        // An app adds a row only to a database that is there.
        if !self.is_there(id)? {
            return Ok(());
        }
        let (row, saved) = databases.add_row(id, "Row", vec![]);
        block_on(saved)?;
        self.pages.push(row);
        Ok(())
    }

    /// Gives a row a random value of a random field, or clears it.
    fn set_value(&mut self) -> Result<()> {
        let id = self.databases[0];
        let databases = DatabasesService::new(&self.someone());
        let pages = PagesService::new(&self.user);
        let (Ok(content), Ok(tree)) = (block_on(databases.load(id)), block_on(pages.tree())) else {
            return Ok(());
        };
        let rows = tree.children(Some(id)).to_vec();
        let fields: Vec<_> = content.fields().iter().skip(1).cloned().collect();
        if rows.is_empty() || fields.is_empty() {
            return Ok(());
        }
        let (row, field) = (
            self.pick(&rows),
            &fields[random(&mut self.seed, fields.len())],
        );
        let number = random(&mut self.seed, 3);
        let (value, mut changes) = match field.kind {
            _ if number == 0 => (None, vec![]),
            FieldKind::Number => (Some(Value::Number(number as f64 / 2.0)), vec![]),
            FieldKind::Checkbox => (Some(Value::Checked), vec![]),
            FieldKind::Choice | FieldKind::Choices => {
                let name = ["Done", "To do"][number - 1].to_owned();
                let options = content.pick_options(&tree, field, &name, true);
                let old = content.value(row, field.id);
                content.pick(field.id, old, &options[0], true)
            }
            _ => (Some(Value::Text(format!("text {number}"))), vec![]),
        };
        changes.push(Change::Value(row, field.id, value));
        block_on(databases.save(id, changes, vec![]))
    }

    /// Changes a field, a choice, or a view of the database.
    fn change_database(&mut self) -> Result<()> {
        let id = self.databases[0];
        let databases = DatabasesService::new(&self.someone());
        let pages = PagesService::new(&self.user);
        let (Ok(content), Ok(tree)) = (block_on(databases.load(id)), block_on(pages.tree())) else {
            return Ok(());
        };
        let fields: Vec<_> = content.fields().iter().skip(1).cloned().collect();
        let Some(field) = fields.get(random(&mut self.seed, fields.len().max(1))) else {
            return Ok(());
        };
        let view = content.views()[0].id;
        let changes = match random(&mut self.seed, 7) {
            0 => content.rename_field(field.id, ["Name", "Price", "Notes"][self.seed as usize % 3]),
            1 => content.remove_field(field.id),
            2 => {
                let kinds = [
                    FieldKind::Text,
                    FieldKind::Number,
                    FieldKind::Checkbox,
                    FieldKind::Choices,
                ];
                let kind = self.pick(&kinds);
                content.change_kind(&tree, field.id, kind).changes
            }
            3 => {
                content
                    .add_view([Layout::Table, Layout::Board][self.seed as usize % 2])
                    .1
            }
            4 => content.rename_view(view, ["Table", "All"][self.seed as usize % 2]),
            5 => match content.choices(field.id).first() {
                Some(choice) => content.remove_choice(choice.id),
                None => content.move_field(field.id, None),
            },
            _ => content.move_field(field.id, None),
        };
        block_on(databases.save(id, changes, vec![]))
    }

    /// Changes the blocks of a random page: a text, a new block, a removed block, a kind, or a move.
    fn edit_blocks(&mut self) -> Result<()> {
        let (id, db) = (self.page(), self.someone());
        let pages = PagesService::new(&db);
        let Ok(text) = block_on(pages.text(id)) else {
            return Ok(());
        };
        let blocks = text.blocks().to_vec();
        let some = |seed: &mut u64| {
            (!blocks.is_empty()).then(|| blocks[random(seed, blocks.len())].clone())
        };
        let (changed, removed) = match (random(&mut self.seed, 5), some(&mut self.seed)) {
            (0, Some(block)) => {
                let text = format!("{} {}", block.text(), self.word());
                (
                    vec![(Block::new(block.id(), text), before(&blocks, &block))],
                    vec![],
                )
            }
            (1, Some(block)) => (vec![], vec![block.id()]),
            (2, Some(block)) => {
                let kind = self.pick(&[
                    BlockKind::Quote,
                    BlockKind::BulletItem,
                    BlockKind::Paragraph,
                ]);
                let depth = (self.seed % 2) as u8;
                (
                    vec![(
                        block.clone().with_kind(kind, depth),
                        before(&blocks, &block),
                    )],
                    vec![],
                )
            }
            (3, Some(block)) => (vec![(block, None)], vec![]),
            (_, after) => {
                let block = Block::new(BlockId::new(), self.word());
                (vec![(block, after.map(|block| block.id()))], vec![])
            }
        };
        block_on(pages.save_blocks(id, changed, removed))
    }

    /// Whether the page `page` is there, also in the Trash.
    fn is_there(&self, page: PageId) -> Result<bool> {
        let pages = PagesService::new(&self.user);
        let trashed = block_on(pages.trashed(""))?;
        Ok(block_on(pages.tree())?.page(page).is_some()
            || trashed.iter().any(|row| row.page().id() == page))
    }

    /// One random edit through one of the services.
    pub(super) fn edit(&mut self) -> Result<()> {
        let (page, db) = (self.page(), self.someone());
        let pages = PagesService::new(&db);
        let title = self.pick(&["Plan", "Goals", "Notes"]);
        // An app opens, copies, or adds a page inside only a page that is there. These calls fail as a
        // database error for a page that went for ever.
        let there = self.is_there(page)?;
        match random(&mut self.seed, 23) {
            0 => block_on(pages.rename(page, title)),
            1 => block_on(pages.set_icon(page, self.pick(&[Some("🌱"), None]))),
            2..=5 => self.edit_blocks(),
            6 => block_on(pages.trash(vec![page])).map(drop),
            7 => block_on(pages.restore(vec![page])).map(drop),
            8 => block_on(pages.delete(page)).map(drop),
            9 => block_on(pages.set_favourites(vec![page], self.seed.is_multiple_of(2))).map(drop),
            10 => {
                let other = self.page();
                let parent = self.pick(&[None, Some(other)]);
                let tree_key = format!("{:08x}", self.seed % 4096);
                block_on(pages.set_places(vec![PagePlace {
                    id: page,
                    parent,
                    tree_key,
                }]))
            }
            11 if there => block_on(pages.create(Some(page))).map(|new| self.pages.push(new.id())),
            12 if there => {
                block_on(pages.duplicate(page)).map(|copy| self.pages.push(copy.page.id()))
            }
            // Only the time of the last open changes, which stays on this device.
            13 if there => block_on(PagesService::new(&self.user).open(page)).map(drop),
            11..=13 => Ok(()),
            14 => {
                let history = HistoryService::new(&db);
                let versions = block_on(history.list(page)).unwrap_or_default();
                match versions.iter().rev().find_map(|version| version.id()) {
                    Some(version) => block_on(history.restore(page, version)).map(drop),
                    None => Ok(()),
                }
            }
            15 => {
                block_on(AssetsService::new(&db).add_to_page(page, png(self.seed as u32 % 9 + 1)))
                    .map(drop)
            }
            16 => block_on(PeopleService::new(&self.user).set_my_name(title)),
            17 => self.set_value(),
            18 => self.change_database(),
            19 => self.add_row(),
            20 => match block_on(AssistantsService::new(&self.user).last_change()) {
                Ok(Some(change)) => block_on(AssistantsService::new(&self.user).undo(change)),
                _ => Ok(()),
            },
            // The user removes an item of the list of the changes that met, which syncs.
            21 => {
                let sync = SyncService::new(&self.user);
                let list = block_on(sync.conflicts())?;
                match list.is_empty() {
                    true => Ok(()),
                    false => {
                        let item = list[random(&mut self.seed, list.len())].id;
                        block_on(sync.forget_conflicts(vec![item]))
                    }
                }
            }
            // Settings stay on this device.
            _ => {
                let settings = SettingsService::new(&self.user);
                let choices = vec!["Light".to_owned(), "Dark".to_owned()];
                let setting = Setting {
                    name: "theme".into(),
                    value: "Light".into(),
                    choices,
                };
                block_on(settings.publish(vec![setting])).unwrap();
                block_on(settings.set("theme", title))
            }
        }
    }
}

/// The block before `block` in `blocks`.
fn before(blocks: &[Block], block: &Block) -> Option<BlockId> {
    let index = blocks.iter().position(|other| other.id() == block.id())?;
    index.checked_sub(1).map(|index| blocks[index].id())
}

/// The first bytes of a PNG picture of `width` × 2 pixels, which is enough for Mind.
pub(super) fn png(width: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&2u32.to_be_bytes());
    bytes
}

/// Gives `to` each picture of `from` that it does not have, as the receive gets them from the storage
/// before it takes the rows.
pub(super) fn pictures(from: &Connection, to: &Database) {
    let mut found = from.prepare("SELECT id, format, bytes FROM asset").unwrap();
    let found = found.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
    let all: Vec<(Vec<u8>, i64, Vec<u8>)> = found.unwrap().map(Result::unwrap).collect();
    block_on(to.write(move |db: &Connection| {
        for (id, format, bytes) in &all {
            let sql = "INSERT OR IGNORE INTO asset (id, format, bytes) VALUES (?1, ?2, ?3)";
            db.execute(sql, (id, format, bytes))?;
        }
        Ok(())
    }))
    .unwrap();
}

/// Random edits, as the user and as an assistant, through each service. Sync sends exactly the rows that
/// changed, each with its agreed version from before. A second device that takes them has the same data,
/// and nothing to send.
#[test]
fn random_edits_mark_exactly_the_rows_that_changed() {
    for seed in 0..16 {
        let (_folder, db, file) = open();
        let mut notes = Notes::new(&db, seed);
        notes.start();
        agree_all(&db);
        let before = copy(&file);
        let (_other_folder, other, other_file) = open();
        pictures(&file, &other);
        let first = rows(&before);
        block_on(other.write(move |db: &Connection| Ok(apply(db, &first)?))).unwrap();

        for _ in 0..40 {
            let result = notes.edit();
            // A refused edit, such as a page that went, changes nothing. A failed write is a bug.
            let failed = matches!(result, Err(Error::Database(_) | Error::DatabaseStopped));
            assert!(!failed, "seed {seed}: {result:?}");
        }
        let after = copy(&file);
        check(&db, &before, &after);

        let sent: Vec<Row> = all_unsent(&db)
            .into_iter()
            .map(|change| change.row)
            .collect();
        let (sent_here, sent_there) = (sent.clone(), sent);
        block_on(db.write(move |db: &Connection| Ok(mark_agreed(db, &sent_here)?))).unwrap();
        assert_eq!(all_unsent(&db), [], "seed {seed}");
        pictures(&file, &other);
        block_on(other.write(move |db: &Connection| Ok(apply(db, &sent_there)?))).unwrap();
        // The other device has its own person, which it did not send, and the pictures that went here.
        let mut there = copy(&other_file);
        let own = all_unsent(&other);
        assert_eq!(own.len(), 1, "seed {seed}: {own:?}");
        there.remove(&("person", own[0].row.key.clone()));
        there.retain(|key, _| key.0 != "asset" || after.contains_key(key));
        assert_eq!(there, after, "seed {seed}");
    }
}

/// A new text of a block comes with words that the other device knows. A received row that an upsert wrote
/// gave its conflict clause to the trigger of the search words, which then failed on a known word.
#[test]
fn a_new_text_with_known_words_comes_to_the_other_device() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Books", vec!["A Pattern Language".into()])).unwrap();
    agree_all(&db);
    let (_other_folder, other, other_file) = second(&file);
    let block = block_on(pages.text(page)).unwrap().blocks()[0].id();
    let changed = Block::new(block, "A Pattern Language by Alexander".into());
    block_on(pages.save_blocks(page, vec![(changed, None)], vec![])).unwrap();
    send(&db, &file, &other);
    assert_eq!(without_people(&other_file), without_people(&file));
}
