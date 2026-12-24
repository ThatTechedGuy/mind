//! What: This file is responsible for the tests of Undo of a change of an assistant.
//! Why: Undo comes some minutes after the change. A wrong Undo removes what the user wrote since.
//! How: each test makes a change as an assistant, and often one as the user after it. Then it takes the
//! change of the assistant back, and compares the database with the state from before.

use std::{env, fs, path::PathBuf};

use futures_executor::block_on;
use mind_editor::{
    Block, BlockId, BlockKind, Document, InlineStyle, Mark, Marks, Span, Spans, merge,
};
use rusqlite::Connection;
use uuid::Uuid;

use crate::{
    AssistantsService, Change, ChangeId, Database, DatabasesService, FieldKind, Layout, PagePlace,
    PagesService, PickOption, Value,
};

pub(super) fn open() -> (PathBuf, Database, Connection) {
    let folder = env::temp_dir().join(format!("mind-undo-{}", Uuid::now_v7()));
    let db = Database::open(folder.join("mind.db")).unwrap();
    let file = Connection::open(folder.join("mind.db")).unwrap();
    (folder, db, file)
}

/// Takes the last change of the assistant back, as the user does.
pub(super) fn undo_last(db: &Database, file: &Connection) {
    let sql = "SELECT id FROM assistant_change ORDER BY id DESC LIMIT 1";
    let id = file.query_row(sql, [], |row| row.get(0)).unwrap();
    block_on(AssistantsService::new(db).undo(ChangeId(id))).unwrap();
}

pub(super) fn random(seed: &mut u64, n: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as usize % n
}

/// `document` with some random changes. Each new text has the word `word`.
fn change(document: &Document, seed: &mut u64, word: &str) -> Document {
    let mut blocks = document.blocks().to_vec();
    for _ in 0..1 + random(seed, 3) {
        let at = random(seed, blocks.len());
        match random(seed, 4) {
            0 if blocks.len() > 2 => drop(blocks.remove(at)),
            1 => {
                let block = blocks.remove(at);
                blocks.insert(random(seed, blocks.len() + 1), block);
            }
            2 => blocks.insert(at, Block::new(BlockId::new(), word.to_owned())),
            _ => {
                let old = &blocks[at];
                blocks[at] = Block::new(old.id(), format!("{} {word}", old.text()))
                    .with_kind(BlockKind::Quote, old.depth());
            }
        }
    }
    Document::new(blocks)
}

/// 150 random changes of an assistant to the text. Undo right after it gives exactly the old text.
/// After a change of the user in between, Undo gives the merge of the two: the words of the user stay.
#[test]
fn undo_gives_the_old_text_back_and_keeps_the_text_of_the_user() {
    let (folder, db, file) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let lines = (0..6).map(|n| format!("line {n}")).collect();
    let id = block_on(user.add("Plan", lines)).unwrap();
    let text = || block_on(user.open(id)).unwrap().1;
    let save = |pages: &PagesService, old: &Document, new: &Document| {
        let blocks = old.blocks().iter().chain(new.blocks());
        let ids = blocks.map(Block::id).collect();
        block_on(pages.save_changes(id, new, ids)).unwrap();
    };
    let mut seed = 5;
    for step in 0..150 {
        let before = text();
        let after = change(&before, &mut seed, "theirs");
        save(&claude, &before, &after);
        if before == after {
            continue;
        }
        if step % 2 == 0 {
            undo_last(&db, &file);
            assert_eq!(text(), before, "step {step}");
            continue;
        }
        let mine = change(&after, &mut seed, &format!("mine{step}"));
        save(&user, &after, &mine);
        undo_last(&db, &file);
        let words = |document: &Document| -> usize {
            let texts = document.blocks().iter().map(|block| block.text());
            texts
                .map(|text| text.matches(&format!("mine{step}")).count())
                .sum()
        };
        assert!(words(&text()) >= words(&mine), "step {step}");
        // The blocks that both changed can differ only in their place.
        assert_eq!(words(&merge(&after, &mine, &before)), words(&text()));
    }
    fs::remove_dir_all(folder).unwrap();
}

/// The assistant changes the text or the kind of a block, and then the user changes the styles or the kind.
/// The styles are places in the text, thus Undo must move them with their words.
#[test]
fn undo_keeps_the_styles_and_the_kind_of_the_user() {
    let (folder, db, file) = open();
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let bold = InlineStyle {
        marks: Marks::default().with(Mark::Bold),
        ..InlineStyle::default()
    };
    // The bold words of the block.
    let words = |block: &Block| -> Vec<String> {
        let spans = block.spans().iter();
        spans
            .map(|span| block.text()[span.range.clone()].to_owned())
            .collect()
    };
    for (text, new, styled, left) in [
        (
            "one two three",
            "good one two three",
            &["two"][..],
            &["two"][..],
        ),
        (
            "one two three",
            "one two three four",
            &["one", "four"],
            &["one"],
        ),
        ("one two", "one two", &["two"], &["two"]),
    ] {
        let id = block_on(user.add("Plan", vec![text.into()])).unwrap();
        let open = || block_on(user.open(id)).unwrap().1;
        let old = open().blocks()[0].clone();
        let save = |pages: &PagesService, block: Block| {
            let ids = vec![block.id()];
            block_on(pages.save_changes(id, &Document::new(vec![block]), ids)).unwrap();
        };
        // A new kind with data takes the place of a kind with none.
        save(
            &claude,
            Block::new(old.id(), new.into()).with_kind(BlockKind::Quote, 0),
        );
        let spans = styled.iter().map(|word| {
            let start = new.find(word).unwrap();
            Span {
                range: start..start + word.len(),
                style: bold.clone(),
            }
        });
        let toggle = BlockKind::Toggle { open: true };
        let mine = Block::new(old.id(), new.into())
            .with_spans(Spans::from_spans(spans).unwrap())
            .with_kind(toggle, 0);
        save(&user, mine);
        undo_last(&db, &file);
        let block = open().blocks()[0].clone();
        assert_eq!((block.text(), block.kind()), (text, toggle));
        assert_eq!(words(&block), left);
    }
    fs::remove_dir_all(folder).unwrap();
}

/// One change of each other kind, and Undo of it. Undo does not touch what the user changed since: a
/// new title stays, and a page of the assistant goes to the Trash with the text of the user.
#[test]
fn undo_takes_back_only_what_the_assistant_left() {
    let (folder, db, file) = open();
    let claude = db.by("Claude Code");
    let (user, pages) = (PagesService::new(&db), PagesService::new(&claude));
    let work = block_on(user.add("Work", Vec::new())).unwrap();
    let plan = block_on(user.create(Some(work))).unwrap().id();
    block_on(user.set_favourites(vec![plan], true)).unwrap();
    let tree = || block_on(user.tree()).unwrap();
    let before = tree();

    let place = |parent| {
        vec![PagePlace {
            id: plan,
            parent,
            tree_key: "00000007".into(),
        }]
    };
    block_on(pages.rename(plan, "x")).unwrap();
    undo_last(&db, &file);
    assert_eq!(tree(), before);
    block_on(pages.set_icon(plan, Some("x"))).unwrap();
    undo_last(&db, &file);
    assert_eq!(tree(), before);
    block_on(pages.set_places(place(None))).unwrap();
    undo_last(&db, &file);
    assert_eq!(tree(), before);
    block_on(pages.set_favourites(vec![plan], false)).unwrap();
    undo_last(&db, &file);
    assert_eq!(tree(), before);
    block_on(pages.trash(vec![work])).unwrap();
    undo_last(&db, &file);
    assert_eq!(tree(), before);

    block_on(pages.rename(plan, "x")).unwrap();
    block_on(user.rename(plan, "Mine")).unwrap();
    undo_last(&db, &file);
    assert_eq!(tree().page(plan).unwrap().title(), "Mine");
    let made = block_on(pages.create(Some(work))).unwrap().id();
    block_on(user.rename(made, "Also mine")).unwrap();
    let marks = || {
        block_on(AssistantsService::new(&db).marks(made))
            .unwrap()
            .len()
    };
    assert_eq!(marks(), 1);
    undo_last(&db, &file);
    assert_eq!(marks(), 0);
    assert!(tree().page(made).is_none());
    let trashed = block_on(user.trashed("")).unwrap();
    assert_eq!(trashed[0].page().title(), "Also mine");
    // The page of the user goes out of the page of the assistant, and its own inside pages stay in it. The
    // page that the assistant put next to it goes with the first one.
    let made = block_on(pages.create(Some(work))).unwrap().id();
    let sql = "SELECT id FROM assistant_change ORDER BY id DESC LIMIT 1";
    let first = file.query_row(sql, [], |row| row.get(0)).unwrap();
    let theirs = block_on(pages.create(Some(made))).unwrap().id();
    let [mine, inner] =
        [made, theirs].map(|above| block_on(user.create(Some(above))).unwrap().id());
    let deep = block_on(user.create(Some(mine))).unwrap().id();
    block_on(AssistantsService::new(&db).undo(ChangeId(first))).unwrap();
    let now = tree();
    assert_eq!(now.children(Some(work)), [plan, mine, inner]);
    assert_eq!(now.children(Some(mine)), [deep]);
    assert!(now.page(made).is_none() && now.page(theirs).is_none());

    // The user moved the parent into the page since, thus the old place would make a loop.
    let other = block_on(user.create(None)).unwrap().id();
    block_on(pages.set_places(place(Some(other)))).unwrap();
    let into_plan = vec![PagePlace {
        id: work,
        parent: Some(plan),
        tree_key: "00000001".into(),
    }];
    block_on(user.set_places(into_plan)).unwrap();
    let moved = tree();
    let sql = "SELECT id FROM assistant_change ORDER BY id DESC LIMIT 1";
    let last = file.query_row(sql, [], |row| row.get(0)).unwrap();
    assert!(block_on(AssistantsService::new(&db).undo(ChangeId(last))).is_err());
    assert_eq!(tree(), moved);
    fs::remove_dir_all(folder).unwrap();
}

/// Changes of a database: a removed field comes back with its choices, its values, and its place. A
/// new field goes, but it stays when the user gave it a value since.
#[test]
fn undo_gives_a_database_its_fields_and_values_back() {
    let (folder, db, file) = open();
    let claude = db.by("Claude Code");
    let (user, databases) = (DatabasesService::new(&db), DatabasesService::new(&claude));
    let id = block_on(user.create(None)).unwrap().id();
    let row = block_on(user.add_row(id, "Row", Vec::new()).1)
        .unwrap()
        .id();
    let load = || block_on(user.load(id)).unwrap();
    let save = |service: &DatabasesService, changes: Vec<Change>| {
        block_on(service.save(id, changes, Vec::new())).unwrap();
    };
    let mut content = load();
    let (number, changes) = content.add_field(FieldKind::Number);
    content.apply(changes.clone());
    save(&user, changes);
    let (status, changes) = content.add_field(FieldKind::Choice);
    content.apply(changes.clone());
    save(&user, changes);
    let done = PickOption::New("Done".into());
    let (value, mut changes) = content.pick(status, None, &done, true);
    changes.push(Change::Value(row, status, value));
    changes.push(Change::Value(row, number, Some(Value::Number(0.1 + 0.2))));
    save(&user, changes);

    let before = load();
    save(&databases, before.remove_field(status));
    assert_ne!(load(), before);
    undo_last(&db, &file);
    assert_eq!(load(), before);
    save(&databases, before.rename_field(number, "Cost"));
    undo_last(&db, &file);
    assert_eq!(load(), before);
    let new_value = Change::Value(row, number, Some(Value::Number(7.0)));
    save(
        &databases,
        vec![new_value, Change::Value(row, status, None)],
    );
    undo_last(&db, &file);
    assert_eq!(load(), before);
    let (_, changes) = before.add_field(FieldKind::Text);
    save(&databases, changes);
    undo_last(&db, &file);
    assert_eq!(load(), before);

    // The user gives the new view another name, thus it stays with the field for its columns.
    let mut changes = before.add_status();
    let (view, new_view) = before.add_view(Layout::Board);
    changes.extend(new_view);
    save(&databases, changes.clone());
    undo_last(&db, &file);
    assert_eq!(load(), before);
    save(&databases, changes);
    save(&user, load().rename_view(view, "Mine"));
    let mine = load();
    undo_last(&db, &file);
    assert_eq!(load(), mine);
    save(&user, mine.remove_view(view));
    let field = mine.fields().last().unwrap();
    assert_eq!(field.name, "Status");
    save(&user, load().remove_field(field.id));

    // A link to pages has one more column than the other types.
    let (link, changes) = before.add_field(FieldKind::Relation(id));
    save(&user, changes);
    let pages = Some(Value::Pages(vec![row]));
    save(&user, vec![Change::Value(row, link, pages)]);
    let before = load();
    let tree = block_on(PagesService::new(&db).tree()).unwrap();
    save(
        &databases,
        before.change_kind(&tree, link, FieldKind::Text).changes,
    );
    assert_eq!(load().value(row, link), Some(&Value::Text("Row".into())));
    undo_last(&db, &file);
    assert_eq!(load(), before);

    // The user writes a value that only the new type can have. The field keeps that type, and all its values
    // stay on the screen. The other changes go back.
    save(
        &databases,
        before.change_kind(&tree, number, FieldKind::Text).changes,
    );
    let words = Some(Value::Text("about six".into()));
    save(&user, vec![Change::Value(row, number, words.clone())]);
    let changed = load();
    undo_last(&db, &file);
    assert_eq!(load(), changed);
    let field = Change::Field(number, before.field(number).cloned());
    let value = Change::Value(row, number, before.value(row, number).cloned());
    save(&user, vec![field, value]);
    assert_eq!(load(), before);

    // The user gives the field one more type, uses the many choices, or links to a row of the new database.
    // Each cell still shows its value after Undo.
    let other = block_on(user.create(None)).unwrap().id();
    let there = block_on(user.add_row(other, "There", Vec::new()).1);
    let there = Some(Value::Pages(vec![there.unwrap().id()]));
    let tree = block_on(PagesService::new(&db).tree()).unwrap();
    let kind = |field, kind| load().change_kind(&tree, field, kind).changes;
    save(&databases, kind(number, FieldKind::Text));
    save(&user, kind(number, FieldKind::Link));
    let changed = load();
    undo_last(&db, &file);
    assert_eq!(load(), changed);
    save(&databases, kind(status, FieldKind::Choices));
    let (both, mut changes) = load().pick(
        status,
        load().value(row, status),
        &PickOption::New("Soon".into()),
        false,
    );
    changes.push(Change::Value(row, status, both));
    save(&user, changes);
    let changed = load();
    undo_last(&db, &file);
    assert_eq!(load(), changed);
    save(&databases, kind(link, FieldKind::Relation(other)));
    save(&user, vec![Change::Value(row, link, there)]);
    let changed = load();
    undo_last(&db, &file);
    assert_eq!(load(), changed);

    // The user gives another row the value that the assistant left in the first one.
    let (state, changes) = load().add_field(FieldKind::Text);
    save(&user, changes);
    let text = |text: &str| Some(Value::Text(text.into()));
    save(&user, vec![Change::Value(row, state, text("Done"))]);
    let second = block_on(user.add_row(id, "Second", Vec::new()).1);
    let second = second.unwrap().id();
    save(&databases, kind(state, FieldKind::Choice));
    let same = load().value(row, state).cloned();
    save(&user, vec![Change::Value(second, state, same)]);
    let changed = load();
    undo_last(&db, &file);
    assert_eq!(load(), changed);

    // The field has one choice now, and the old value has two.
    save(&user, kind(state, FieldKind::Choices));
    let old = load().value(row, state).cloned();
    let two = load().pick(state, old.as_ref(), &PickOption::New("Soon".into()), false);
    save(&user, two.1);
    save(&user, vec![Change::Value(row, state, two.0)]);
    save(&databases, vec![Change::Value(row, state, old)]);
    save(&user, kind(state, FieldKind::Choice));
    let changed = load();
    undo_last(&db, &file);
    assert_eq!(load(), changed);

    // The user gives the field another type, which the old value does not fit.
    let (day, changes) = load().add_field(FieldKind::Text);
    save(&user, changes);
    save(&user, vec![Change::Value(row, day, text("hello"))]);
    save(
        &databases,
        vec![Change::Value(row, day, text("2026-12-24"))],
    );
    save(&user, kind(day, FieldKind::Date));
    let changed = load();
    assert!(changed.value(row, day).is_some());
    undo_last(&db, &file);
    assert_eq!(load(), changed);

    let before = load();
    let (note, changes) = before.add_field(FieldKind::Text);
    save(&databases, changes);
    let mine = Value::Text("mine".into());
    save(&user, vec![Change::Value(row, note, Some(mine.clone()))]);
    undo_last(&db, &file);
    assert_eq!(load().value(row, note), Some(&mine));
    fs::remove_dir_all(folder).unwrap();
}
