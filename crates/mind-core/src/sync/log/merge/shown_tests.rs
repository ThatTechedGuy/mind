//! What: This file is responsible for the tests of what the list of the changes that met shows after a real
//! merge: the page, the line, the other version, and the value that lost, as they are now.
//! Why: the user reads the list long after the merge. A page can have a new title, go to the Trash, or be
//! deleted, and a line can go. The list must tell the truth of now in plain words.
//! How: two devices merge as in `tests`, and the second device, which merged, reads its list after each
//! later change. The first device, and a device that joins later, read the same list.

use futures_executor::block_on;
use mind_editor::Colour;
use uuid::Uuid;

use super::tests::{change_time, database, delete, edit, exchange, met, with_lines};
use crate::{
    DatabasesService, FieldKind, HistoryService, Met, PagePlace, PagesService, SyncService, Value,
    sync::{
        log::tests::{Device, Log, device, two_devices},
        test_server::TestServer,
    },
};

/// The words of the newest item of the list on `device`.
fn words(device: &Device) -> (String, String) {
    let met = met(device);
    (met[0].summary.clone(), met[0].detail.clone())
}

/// The same words in a line: the item tells the line, the page, and the other version, and changes when the
/// line goes, the page gets a new title, goes to the Trash, and is deleted for ever.
#[test]
fn the_list_tells_the_line_and_the_page_as_they_are_now() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "the cat sat"]);
    edit(&devices[0], page, 1, Some("the cart sat"));
    edit(&devices[1], page, 1, Some("the cast sat"));
    exchange(&devices, &mut syncers);
    let merged = &met(&devices[1])[0];
    assert_eq!((merged.met, merged.line_here), (Met::Merged, true));
    assert!(merged.version.is_some());
    let history = " The page of the other device is in the page history.";
    assert_eq!(
        words(&devices[1]),
        (
            "Both devices changed the same words in “Trip”.".to_owned(),
            format!("Both versions are in the line.{history}")
        )
    );

    edit(&devices[1], page, 1, None);
    let pages = PagesService::new(&devices[1].db);
    block_on(pages.rename(page, "Plan")).unwrap();
    let line_gone = &met(&devices[1])[0];
    assert_eq!((line_gone.line_here, line_gone.page), (false, Some(page)));
    assert_eq!(
        words(&devices[1]),
        (
            "Both devices changed the same words in “Plan”.".to_owned(),
            format!("The line is gone now.{history}")
        )
    );

    block_on(pages.trash(vec![page])).unwrap();
    assert!(met(&devices[1])[0].trashed);
    delete(&devices[1], page);
    let gone = &met(&devices[1])[0];
    assert_eq!((gone.title.as_deref(), gone.version), (None, None));
    assert_eq!(
        words(&devices[1]),
        (
            "Both devices changed the same words in a deleted page.".to_owned(),
            "The line is gone now.".to_owned()
        )
    );
}

/// The value that lost shows in words: the title of the old parent page, then "a deleted page" when that page
/// goes, and the name of a choice in place of its id. A choice tells the database that it is in.
#[test]
fn the_older_value_shows_in_words() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, trip) = two_devices(&log);
    let pages = |at: usize| PagesService::new(&devices[at].db);
    let plan = block_on(pages(0).add("Plan", vec![])).unwrap();
    let ideas = block_on(pages(0).add("Ideas", vec![])).unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    let move_into = |at: usize, parent| {
        let place = PagePlace {
            id: trip,
            parent: Some(parent),
            tree_key: "00000001".into(),
        };
        block_on(pages(at).set_places(vec![place])).unwrap();
    };
    move_into(0, plan);
    move_into(1, ideas);
    change_time(&devices[1], "page", &[trip.0], true);
    exchange(&devices, &mut syncers);
    let older = "The newest place stays. The older one was in";
    assert_eq!(
        words(&devices[1]),
        (
            "Both devices moved “Trip”.".to_owned(),
            format!("{older} “Plan”.")
        )
    );
    delete(&devices[1], plan);
    assert_eq!(words(&devices[1]).1, format!("{older} a deleted page."));

    let (id, _, row) = database(&devices, &mut syncers);
    let databases = |at: usize| DatabasesService::new(&devices[at].db);
    let content = block_on(databases(0).load(id)).unwrap();
    let (status, changes) = content.add_field(FieldKind::Choice);
    block_on(databases(0).save(id, changes, vec![])).unwrap();
    let content = block_on(databases(0).load(id)).unwrap();
    let tree = block_on(pages(0).tree()).unwrap();
    let field = content.field(status).unwrap().clone();
    let choose = |name: &str| {
        let (value, changes) = content.read_new(&tree, &field, name).unwrap();
        block_on(databases(0).save(id, changes, vec![])).unwrap();
        let Some(Value::Choices(ids)) = value else {
            panic!("{name} is no choice")
        };
        ids[0]
    };
    let (done, later) = (choose("Done"), choose("Later"));
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    let set = |at: usize, choice| {
        let change = crate::Change::Value(row, status, Some(Value::Choices(vec![choice])));
        block_on(databases(at).save(id, vec![change], vec![])).unwrap();
    };
    set(0, done);
    set(1, later);
    change_time(
        &devices[1],
        "field_value",
        &[Uuid::from(status), row.0],
        true,
    );
    exchange(&devices, &mut syncers);
    let (summary, detail) = words(&devices[1]);
    assert!(
        summary.starts_with("Both devices changed the field “"),
        "{summary}"
    );
    assert!(summary.ends_with("” of “Row”."), "{summary}");
    assert_eq!(detail, "The newest value stays. The older one was “Done”.");

    let rename = |at: usize, name: &str| {
        let content = block_on(databases(at).load(id)).unwrap();
        let changes = content.edit_choice(done, name, Colour::Default);
        block_on(databases(at).save(id, changes, vec![])).unwrap();
    };
    rename(0, "Finished");
    rename(1, "Complete");
    change_time(&devices[1], "database_choice", &[done.into()], true);
    exchange(&devices, &mut syncers);
    let renamed = &met(&devices[1])[0];
    assert_eq!(renamed.page, Some(id));
    assert_eq!(
        (renamed.summary.as_str(), renamed.detail.as_str()),
        (
            "Both devices renamed the choice “Complete” in “Untitled”.",
            "The newest name stays. The older one was “Finished”."
        )
    );
}

/// A page that comes back for its own edit and for the edit of a line in it is one item. A restore of the version
/// of the other device, or of a version from before the merge, ends its item in the same write. A page in the
/// Trash offers no other version, because its history does not open.
#[test]
fn a_change_shows_one_time_and_a_restore_of_its_version_ends_it() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "the cat sat"]);
    block_on(PagesService::new(&devices[1].db).rename(page, "Plan")).unwrap();
    edit(&devices[1], page, 0, Some("Green tea at 4"));
    delete(&devices[0], page);
    exchange(&devices, &mut syncers);
    let back = met(&devices[1]);
    let pages_back = back
        .iter()
        .filter(|item| (item.met, item.table.as_str()) == (Met::CameBack, "page"));
    assert_eq!(pages_back.count(), 1, "{back:?}");
    let ids = back.iter().map(|item| item.id).collect();
    block_on(SyncService::new(&devices[1].db).forget_conflicts(ids)).unwrap();

    edit(&devices[0], page, 1, Some("the cart sat"));
    edit(&devices[1], page, 1, Some("the cast sat"));
    exchange(&devices, &mut syncers);
    let merged = met(&devices[1]).remove(0);
    let version = merged.version.expect("the other version is in the history");
    let pages = PagesService::new(&devices[1].db);
    block_on(pages.trash(vec![page])).unwrap();
    let trashed = met(&devices[1]).remove(0);
    assert_eq!(trashed.version, None);
    assert!(
        !trashed.detail.contains("page history"),
        "{}",
        trashed.detail
    );
    block_on(pages.restore(vec![page])).unwrap();
    let history = HistoryService::new(&devices[1].db);
    block_on(history.restore(page, version)).unwrap();
    assert_eq!(met(&devices[1]), []);

    // A restore of the version of this device, from before the merge, also takes the merged text away.
    edit(&devices[1], page, 0, Some("Green tea at 5"));
    edit(&devices[0], page, 1, Some("the big cast sat"));
    edit(&devices[1], page, 1, Some("the cast sat up"));
    exchange(&devices, &mut syncers);
    let newer = met(&devices[1]);
    assert_eq!(newer.len(), 1, "{newer:?}");
    let versions = block_on(history.list(page)).unwrap();
    let other = versions
        .iter()
        .position(|own| own.id() == newer[0].version)
        .unwrap();
    let own = versions[other + 1].id().unwrap();
    block_on(history.restore(page, own)).unwrap();
    assert_eq!(met(&devices[1]), []);
}

/// The device that did not merge shows the same item and the same line, but no other version, because old
/// versions do not sync. A device that joins later from the full copy gets the list. A removal on a device
/// that did not merge goes from all of them.
#[test]
fn each_device_shows_the_list_and_a_removal_goes_from_all() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "the cat sat"]);
    edit(&devices[0], page, 1, Some("the cart sat"));
    edit(&devices[1], page, 1, Some("the cast sat"));
    syncers[1].copy_every(1);
    exchange(&devices, &mut syncers);
    syncers[1].wait_copy().unwrap();
    let (merged, copied) = (met(&devices[1]), met(&devices[0]));
    assert_eq!(
        (merged.len(), copied.len()),
        (1, 1),
        "{merged:?} {copied:?}"
    );
    let (merged, copied) = (&merged[0], &copied[0]);
    assert!(merged.version.is_some());
    assert_eq!(
        (copied.id, copied.met, copied.block, copied.line_here),
        (merged.id, Met::Merged, merged.block, true)
    );
    assert_eq!((&copied.summary, copied.version), (&merged.summary, None));
    assert_eq!(copied.detail, "Both versions are in the line.");

    let joining = device();
    let mut joiner = log.syncer(&joining);
    joiner.round().unwrap();
    assert_eq!(
        joining
            .file
            .query_row("SELECT copy FROM sync_log", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(met(&joining), std::slice::from_ref(copied));

    block_on(SyncService::new(&devices[0].db).forget_conflicts(vec![copied.id])).unwrap();
    assert_eq!(syncers[0].round().unwrap().sent, 1);
    syncers[1].round().unwrap();
    joiner.round().unwrap();
    assert_eq!((met(&devices[1]), met(&joining)), (vec![], vec![]));

    // A restore of a version from before the merge, on the device that did not merge, ends the item there and
    // on the device that merged.
    edit(&devices[0], page, 0, Some("Tea at 5"));
    edit(&devices[1], page, 0, Some("Tea at 6"));
    exchange(&devices, &mut syncers);
    assert_eq!((met(&devices[0]).len(), met(&devices[1]).len()), (1, 1));
    let history = HistoryService::new(&devices[0].db);
    let versions = block_on(history.list(page)).unwrap();
    let oldest = versions
        .iter()
        .rev()
        .find_map(|version| version.id())
        .unwrap();
    block_on(history.restore(page, oldest)).unwrap();
    assert_eq!(met(&devices[0]), []);
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    assert_eq!(met(&devices[1]), []);
}
