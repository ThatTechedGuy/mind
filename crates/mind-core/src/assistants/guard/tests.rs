//! What: This file is responsible for testing the guard of the changes of assistants.
//! Why: the user must be sure that an assistant writes only where, and when, the user lets it.
//! How: the tests change the database as an assistant, in each mode of the access, and look at the file.

use std::{collections::BTreeSet, env, fs, path::PathBuf};

use futures_executor::block_on;
use mind_editor::{Block, Document};
use rusqlite::Connection;
use uuid::Uuid;

use crate::{
    Access, AccessMode, AssistantsService, Database, DatabasesService, Error, FieldKind, PageId,
    PagePlace, PagesService, PickOption, Result,
};

fn open() -> (PathBuf, Database, Connection) {
    let folder = env::temp_dir().join(format!("mind-assistants-{}", Uuid::now_v7()));
    let db = Database::open(folder.join("mind.db")).unwrap();
    let file = Connection::open(folder.join("mind.db")).unwrap();
    (folder, db, file)
}

fn set(db: &Database, mode: AccessMode, pages: Option<&[PageId]>) {
    let pages = pages.map(|pages| pages.iter().copied().collect::<BTreeSet<_>>());
    let access = Access { mode, pages };
    let service = AssistantsService::new(db);
    block_on(service.set_access(access.clone())).unwrap();
    assert_eq!(block_on(service.access()).unwrap(), access);
}

#[track_caller]
fn outside<T: std::fmt::Debug>(answer: Result<T>) {
    assert!(
        matches!(answer, Err(Error::OutsideAllowedPages)),
        "{answer:?}"
    );
}

/// Assistants can write only in "Work". Each kind of change works there, also in a page deep inside
/// it, and fails in the other pages. A refused change leaves nothing, and the user can do all of it.
#[test]
fn an_assistant_writes_only_in_the_allowed_pages() {
    let (folder, db, file) = open();
    let user = PagesService::new(&db);
    let new = |parent| block_on(user.create(parent)).unwrap().id();
    let (work, home) = (new(None), new(None));
    let (plan, diary) = (new(Some(work)), new(Some(home)));
    let deep = new(Some(plan));
    set(&db, AccessMode::Free, Some(&[work]));
    let claude = db.by("Claude Code");
    let (pages, databases) = (PagesService::new(&claude), DatabasesService::new(&claude));
    let place = |id, parent| {
        vec![PagePlace {
            id,
            parent,
            tree_key: "00000009".into(),
        }]
    };
    let count = |table: &str| -> i64 {
        let sql = format!("SELECT count(*) FROM {table}");
        file.query_row(&sql, [], |row| row.get(0)).unwrap()
    };

    outside(block_on(pages.rename(home, "x")));
    outside(block_on(pages.rename(diary, "x")));
    outside(block_on(pages.set_icon(diary, Some("x"))));
    outside(block_on(pages.trash(vec![deep, diary])));
    outside(block_on(pages.set_favourites(vec![diary], true)));
    outside(block_on(pages.create(None)));
    outside(block_on(pages.create(Some(diary))));
    outside(block_on(databases.create(Some(home))));
    // A move out of the allowed pages, a move into them, and a move of the allowed page itself.
    outside(block_on(pages.set_places(place(deep, Some(home)))));
    outside(block_on(pages.set_places(place(deep, None))));
    outside(block_on(pages.set_places(place(diary, Some(work)))));
    outside(block_on(pages.set_places(place(work, Some(home)))));
    // A new text, and a save of the same text, which would give the page the name of the assistant.
    // The time of the page is an old one, thus the save is not in the same millisecond.
    file.execute("UPDATE page SET edited_at = 1 WHERE id = ?1", [diary.0])
        .unwrap();
    let (_, text) = block_on(user.open(diary)).unwrap();
    let id = text.blocks()[0].id();
    let new_text = Document::new(vec![Block::new(id, "x".into())]);
    for document in [&new_text, &text] {
        outside(block_on(pages.save_changes(diary, document, vec![id])));
    }
    assert_eq!((count("page"), count("assistant_change")), (5, 0));
    assert_eq!(block_on(user.trashed("")).unwrap().len(), 0);

    block_on(pages.rename(work, "Work")).unwrap();
    block_on(pages.rename(deep, "Deep")).unwrap();
    block_on(pages.set_places(place(deep, Some(work)))).unwrap();
    block_on(pages.create(Some(deep))).unwrap();
    block_on(pages.trash(vec![plan])).unwrap();
    block_on(pages.restore(vec![plan])).unwrap();
    // A database with a field, a choice, and a row. The choices go with the field.
    let table = block_on(databases.create(Some(work))).unwrap().id();
    block_on(databases.add_row(table, "Row", Vec::new()).1).unwrap();
    let mut content = block_on(databases.load(table)).unwrap();
    let (field, changes) = content.add_field(FieldKind::Choice);
    content.apply(changes.clone());
    block_on(databases.save(table, changes, Vec::new())).unwrap();
    let (_, changes) = content.pick(field, None, &PickOption::New("Done".into()), true);
    content.apply(changes.clone());
    block_on(databases.save(table, changes, Vec::new())).unwrap();
    let changes = content.remove_field(field);
    block_on(databases.save(table, changes, Vec::new())).unwrap();

    // The allowed page is deleted for ever. That does not open the other pages.
    block_on(user.trash(vec![work])).unwrap();
    block_on(user.delete(work)).unwrap();
    outside(block_on(pages.rename(home, "x")));
    block_on(user.rename(home, "Home")).unwrap();
    fs::remove_dir_all(folder).unwrap();
}

/// The guard sees only the columns of `TABLES`. A new column must go there, or to the list here with the
/// reason that no assistant can use it to change the notes.
#[test]
fn the_guard_knows_each_column() {
    let not_a_change = [
        "page.created_by",
        // The time of the last open, and the title that the links still show.
        "page.opened_at",
        "page.links_title",
        "person.me",
        // What the app writes for the list of the settings.
        "setting.choices",
        "setting.asked",
    ];
    let (folder, _, file) = open();
    for table in super::TABLES {
        let sql = format!("SELECT name FROM pragma_table_info('{}')", table.name);
        let mut query = file.prepare(&sql).unwrap();
        let columns = query.query_map([], |row| row.get::<_, String>(0)).unwrap();
        for column in columns.map(|column| column.unwrap()) {
            let name = format!("{}.{column}", table.name);
            let known = table.columns.contains(&&*column);
            assert_ne!(known, not_a_change.contains(&&*name), "{name}");
        }
    }
    fs::remove_dir_all(folder).unwrap();
}

/// In "only read" and in "ask" with no yes, nothing changes. A yes allows one change of the assistant
/// that asked. An assistant cannot delete for ever, and cannot change its own access in any mode.
#[test]
fn the_core_checks_the_mode_and_a_yes_allows_one_change() {
    let (folder, db, file) = open();
    let page = block_on(PagesService::new(&db).create(None)).unwrap().id();
    let claude = db.by("Claude Code");
    let rename = |db: &Database| block_on(PagesService::new(db).rename(page, "Plan"));
    let title = || -> String {
        let sql = "SELECT title FROM page";
        file.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    set(&db, AccessMode::OnlyRead, None);
    assert!(matches!(rename(&claude), Err(Error::AssistantsOnlyRead)));
    assert_eq!(
        block_on(PagesService::new(&claude).list()).unwrap().len(),
        1
    );

    set(&db, AccessMode::Ask, None);
    assert!(matches!(rename(&claude), Err(Error::NotAllowedYet)));
    let ask_at = |made_at: i64, answer: Option<bool>| {
        let id = Uuid::now_v7();
        file.execute(
            "INSERT INTO assistant_request (id, author, summary, made_at, answer) \
             VALUES (?1, 'Claude Code', 'Rename', ?2, ?3)",
            (id, made_at, answer),
        )
        .unwrap();
        super::RequestId(id)
    };
    let ask = |answer| ask_at(super::now(), answer);
    // A yes is for the change of now.
    let old = claude.with_request(ask_at(super::now() - 300_001, Some(true)));
    assert!(matches!(rename(&old), Err(Error::NotAllowedYet)));
    for answer in [None, Some(false)] {
        let asked = claude.with_request(ask(answer));
        assert!(matches!(rename(&asked), Err(Error::NotAllowedYet)));
    }
    let yes = ask(Some(true));
    let other = db.by("Amp").with_request(yes);
    assert!(matches!(rename(&other), Err(Error::NotAllowedYet)));
    assert_eq!(title(), "");
    rename(&claude.with_request(yes)).unwrap();
    assert_eq!(title(), "Plan");
    assert!(matches!(
        rename(&claude.with_request(yes)),
        Err(Error::NotAllowedYet)
    ));

    set(&db, AccessMode::Free, None);
    block_on(PagesService::new(&claude).trash(vec![page])).unwrap();
    let deleted = block_on(PagesService::new(&claude).delete(page));
    assert!(matches!(deleted, Err(Error::OnlyTheUser)));
    let more = Access {
        mode: AccessMode::Free,
        pages: None,
    };
    let changed = block_on(AssistantsService::new(&claude).set_access(more));
    assert!(matches!(changed, Err(Error::OnlyTheUser)));
    // The trash and the rename are kept for Undo.
    let sql = "SELECT count(*) FROM assistant_change";
    let changes: i64 = file.query_row(sql, [], |row| row.get(0)).unwrap();
    assert_eq!(changes, 2);
    fs::remove_dir_all(folder).unwrap();
}
