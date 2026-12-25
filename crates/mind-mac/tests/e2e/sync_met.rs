//! What: This file is responsible for testing the changes that met in the app: the dot of the sync icon, the
//! list in the Sync tab with the words of each change, the mark of a line with both versions of the same
//! words, the way to the page, the line, the Trash, and the other version, and the removal of items.
//! Why: the user did not see the merge. The app must tell what happened, on which page, and what the other
//! version was, also when the page or the line is gone since then.
//! How: two databases agree through the S3 server of the test program. Both change the same things while
//! they are offline. The other device sends first, then the app opens on the first database and merges, as a
//! Mac does after a time offline. The other device is the sync of the core, as the iPhone app will have it.

use std::{
    collections::HashSet,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, Window, test::TestWindowExt as _,
};
use mind_core::{
    Database, DropSpot, PageId, PagesService, SetupCode, SyncLoop, SyncService, SyncState,
    test_server::TestServer,
};
use mind_editor::{Block, BlockId};
use mind_mac::services::keychain::MemorySecrets;
use rusqlite::Connection;

use crate::support::{TempFolder, click, keys, label, open_app_with_secrets};

/// Runs rounds of sync on the database `file` until one ends with "Synced".
pub(crate) fn sync_once(file: std::path::PathBuf, code: &SetupCode) {
    let (tell, states) = mpsc::channel();
    let _run = SyncLoop::start(file, code.clone(), move |state| {
        let _ = tell.send(state);
    });
    loop {
        match states.recv_timeout(Duration::from_secs(10)) {
            Ok(SyncState::Synced) => return,
            Ok(SyncState::Failed { reason }) => panic!("sync stopped: {reason}"),
            Ok(_) => {}
            Err(error) => panic!("no state of sync: {error}"),
        }
    }
}

/// The notes of the app and of the other device, which agree through `server`, and the setup code.
pub(crate) struct Devices {
    pub(crate) app: TempFolder,
    pub(crate) other: TempFolder,
    pub(crate) code: SetupCode,
}

impl Devices {
    /// Two devices that agree on the pages that `make` puts in the app database first.
    pub(crate) fn new(server: &TestServer, make: impl FnOnce(&PagesService)) -> Self {
        let (app, other) = (TempFolder::new(), TempFolder::new());
        let code = SetupCode::new(server.storage());
        let mut make = Some(make);
        for (folder, first) in [(&app, true), (&other, false)] {
            let db = Database::open(folder.paths().database).unwrap();
            if let Some(make) = make.take() {
                make(&PagesService::new(&db));
            }
            block_on(SyncService::new(&db).check(&code, first)).unwrap();
            block_on(SyncService::new(&db).turn_on()).unwrap();
            drop(db);
            sync_once(folder.paths().database, &code);
        }
        // The app takes the person of the other device.
        sync_once(app.paths().database, &code);
        Self { app, other, code }
    }

    /// The pages service of the app database, or of the other device with `other`.
    pub(crate) fn pages(&self, other: bool) -> (Database, PagesService) {
        let folder = if other { &self.other } else { &self.app };
        let db = Database::open(folder.paths().database).unwrap();
        let pages = PagesService::new(&db);
        (db, pages)
    }

    /// The other device sends its changes, and then the app opens and merges them with its own.
    pub(crate) fn open_app(&self, cx: &mut TestAppContext) -> AnyWindowHandle {
        sync_once(self.other.paths().database, &self.code);
        let secrets = Arc::new(MemorySecrets::default());
        *secrets.code.lock().unwrap() = Some(self.code.text());
        cx.executor().allow_parking();
        let (window, _) = open_app_with_secrets(self.app.paths(), secrets, cx);
        window
    }
}

/// The id of the page with the title `title` in `pages`.
pub(crate) fn page(pages: &PagesService, title: &str) -> PageId {
    let tree = block_on(pages.tree()).unwrap();
    let found = tree.pages().iter().find(|page| page.title() == title);
    found.expect("the page is there").id()
}

/// Gives the line `at` of `page` the text `text`.
pub(crate) fn edit_line(pages: &PagesService, page: PageId, at: usize, text: &str) {
    let blocks = block_on(pages.text(page)).unwrap().blocks().to_vec();
    let before = at.checked_sub(1).map(|before| blocks[before].id());
    let block = Block::new(blocks[at].id(), text.into());
    block_on(pages.save_blocks(page, vec![(block, before)], vec![])).unwrap();
}

/// The id of `page` as `hex()` of SQLite gives it.
fn hex(page: PageId) -> String {
    page.to_string().replace('-', "").to_uppercase()
}

/// The id of the line `at` of `page`.
fn line(pages: &PagesService, page: PageId, at: usize) -> BlockId {
    block_on(pages.text(page)).unwrap().blocks()[at].id()
}

/// Moves `page` into `parent`.
fn move_into(pages: &PagesService, page: PageId, parent: PageId) {
    let tree = block_on(pages.tree()).unwrap();
    let rows = tree.rows(&HashSet::new());
    let row = rows.into_iter().find(|row| row.id == parent).unwrap();
    let places = tree.places_after_drop(page, DropSpot::Inside(row)).unwrap();
    block_on(pages.set_places(places)).unwrap();
}

/// Draws frames until `done` is true, up to 10 seconds. The clock of the test goes on, thus the app sees
/// the changes of other programs, such as its own sync.
#[track_caller]
pub(crate) fn wait_for(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    done: impl Fn(&mut Window) -> bool,
) {
    for _ in 0..1000 {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
        let ready = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                done(window)
            })
            .unwrap();
        if ready {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let prompt = cx.has_pending_prompt();
    let shown = cx.update_window(window, |_, window, _| {
        let panels = ["settings", "trash", "page-history"].map(|id| window.try_find(id).is_some());
        let blocks: Vec<_> = (0u32..4)
            .map(|block| {
                (
                    label(window, ("block", block)),
                    label(window, ("change-bar", block as u64)),
                )
            })
            .collect();
        (
            label(window, "sync-icon"),
            items(window),
            panels,
            prompt,
            label(window, ("tab", 0u32)),
            blocks,
        )
    });
    panic!("the window did not get to the expected state in 10 seconds: {shown:?}");
}

/// The labels of the items of the list, the newest first.
pub(crate) fn items(window: &mut Window) -> Vec<String> {
    (0u32..20)
        .map_while(|index| label(window, ("met-item", index)))
        .collect()
}

/// The number of the items in the database of the app.
fn kept(devices: &Devices) -> i64 {
    let file = Connection::open(devices.app.paths().database).unwrap();
    file.query_row("SELECT count(*) FROM sync_conflict", [], |row| row.get(0))
        .unwrap()
}

/// The two devices change the same words of a line, the title of a page, a page that one device moves to the
/// Trash, a page that one device deletes, two pages that each device moves into the other, and the page of a
/// new page. The sync icon gets a dot, and its list tells each change in plain words. An item opens its page
/// at its line, where the line has a mark, and an edit of the line ends the mark and the item. An item of a
/// page in the Trash opens the Trash. A removed item goes from the list and the database.
#[gpui_kit::test]
fn the_list_tells_each_change_and_leads_to_its_place(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let devices = Devices::new(&server, |pages| {
        for (title, lines) in [
            ("Trip", vec!["Tea at 4", "the cat sat"]),
            ("Plan", vec![]),
            ("Old", vec!["Milk"]),
            ("Ideas", vec!["Bread"]),
            ("North", vec![]),
            ("South", vec![]),
            ("Home", vec![]),
        ] {
            let lines = lines.into_iter().map(Into::into).collect();
            block_on(pages.add(title, lines)).unwrap();
        }
    });
    let (db, other) = devices.pages(true);
    let trip = page(&other, "Trip");
    edit_line(&other, trip, 1, "the cast sat");
    block_on(other.rename(page(&other, "Plan"), "Plan B")).unwrap();
    block_on(other.trash(vec![page(&other, "Old")])).unwrap();
    let ideas = page(&other, "Ideas");
    block_on(other.trash(vec![ideas])).unwrap();
    block_on(other.delete(ideas)).unwrap();
    move_into(&other, page(&other, "North"), page(&other, "South"));
    let home = page(&other, "Home");
    block_on(other.trash(vec![home])).unwrap();
    block_on(other.delete(home)).unwrap();
    drop((other, db));
    // The changes of the app are newer, thus its title wins.
    thread::sleep(Duration::from_millis(20));
    let (db, pages) = devices.pages(false);
    edit_line(&pages, trip, 1, "the cart sat");
    let merged_line = line(&pages, trip, 1);
    block_on(pages.rename(page(&pages, "Plan"), "Plan A")).unwrap();
    edit_line(&pages, page(&pages, "Old"), 0, "Milk and honey");
    edit_line(&pages, ideas, 0, "Bread and jam");
    move_into(&pages, page(&pages, "South"), page(&pages, "North"));
    let inside = block_on(pages.create(Some(home))).unwrap().id();
    block_on(pages.rename(inside, "Inside")).unwrap();
    drop((pages, db));

    let window = devices.open_app(cx);
    wait_for(window, cx, |window| {
        label(window, "sync-icon")
            .is_some_and(|tip| tip.ends_with("6 changes met: click to see them."))
    });
    click("sync-icon", window, cx);
    wait_for(window, cx, |window| items(window).len() == 6);
    let mut shown = cx
        .update_window(window, |_, window, _| items(window))
        .unwrap();
    shown.sort();
    let history = "The page of the other device is in the page history.";
    let mut want = [
        format!(
            "Both devices changed the same words in “Trip”., Both versions are in the line. {history}"
        ),
        "Both devices renamed “Plan A”., The newest title stays. The older one was “Plan B”.".to_owned(),
        "“Old” went to the Trash with the new changes., One device moved it to the Trash, and the other \
         device changed it. It stays in the Trash."
            .to_owned(),
        "“Ideas” came back., One device deleted it, and the other device changed it.".to_owned(),
        "“South” went back to its old place., Each device moved a page into the other page. The move that \
         came first stays."
            .to_owned(),
        "“Inside” moved to the top level., The page that it was in was deleted."
            .to_owned(),
    ];
    want.sort();
    assert_eq!(shown, want);

    let at = |prefix: &str, window: &mut Window| {
        let found = items(window)
            .iter()
            .position(|item| item.starts_with(prefix));
        found.expect("the item is in the list") as u32
    };
    let old = cx
        .update_window(window, |_, window, _| at("“Old”", window))
        .unwrap();
    click(("met-item", old), window, cx);
    wait_for(window, cx, |window| window.try_find("trash").is_some());
    click("trash-close", window, cx);

    click("sync-icon", window, cx);
    wait_for(window, cx, |window| items(window).len() == 6);
    let plan = cx
        .update_window(window, |_, window, _| at("Both devices renamed", window))
        .unwrap();
    click(("met-remove", plan), window, cx);
    wait_for(window, cx, |window| items(window).len() == 5);
    assert_eq!(kept(&devices), 5);
    let same = cx
        .update_window(window, |_, window, _| {
            at("Both devices changed the same", window)
        })
        .unwrap();
    click(("met-item", same), window, cx);
    let mark = "Both versions of the same words are in this line";
    wait_for(window, cx, |window| {
        window.try_find("settings").is_none()
            && label(window, ("change-bar", 1u64)).as_deref() == Some(mark)
    });
    assert_eq!(label_of_tab(window, cx).as_deref(), Some("Trip"));

    // The caret is at the end of the marked line. Enter adds a line after it, and Backspace takes that line
    // away: the words of the marked line stay, and so does its mark. A typed word ends it.
    keys(&["enter"], window, cx);
    wait_for(window, cx, |window| {
        label(window, ("block", 2u32)).as_deref() == Some("")
    });
    keys(&["backspace"], window, cx);
    wait_for(window, cx, |window| {
        label(window, ("block", 2u32)).is_none()
            && label(window, ("change-bar", 1u64)).as_deref() == Some(mark)
    });
    assert_eq!(kept(&devices), 5);
    keys(&["' now"], window, cx);
    wait_for(window, cx, |window| {
        label(window, ("change-bar", 1u64)).is_none()
    });
    let file = Connection::open(devices.app.paths().database).unwrap();
    let text = || -> String {
        let sql = "SELECT text FROM block WHERE id = ?1";
        file.query_row(sql, [merged_line.uuid().as_bytes()], |row| row.get(0))
            .unwrap()
    };
    wait_for(window, cx, |_| text().ends_with(" now"));
    wait_for(window, cx, |_| kept(&devices) == 4);
    click("sync-icon", window, cx);
    wait_for(window, cx, |window| items(window).len() == 4);
    let tip = cx
        .update_window(window, |_, window, _| label(window, "sync-icon"))
        .unwrap();
    assert!(tip.unwrap().ends_with("4 changes met: click to see them."));
}

/// The title of the active tab.
fn label_of_tab(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, ("tab", 0u32))
    })
    .unwrap()
}

/// The item of the same words opens the version of the other device in the page history, and Restore gives the
/// page that text and ends the item. When the line of another item goes, and then its page, the item tells
/// it, and a click on it opens nothing. "Remove all" asks first, and Cancel keeps the list.
#[gpui_kit::test]
fn the_other_version_restores_and_the_list_tells_what_is_gone(cx: &mut TestAppContext) {
    let server = TestServer::start();
    let devices = Devices::new(&server, |pages| {
        for title in ["Trip", "Plan"] {
            let lines = vec!["Tea at 4".into(), "the cat sat".into()];
            block_on(pages.add(title, lines)).unwrap();
        }
    });
    let (db, other) = devices.pages(true);
    let (trip, plan) = (page(&other, "Trip"), page(&other, "Plan"));
    edit_line(&other, trip, 0, "Green tea at 4");
    for page in [trip, plan] {
        edit_line(&other, page, 1, "the cast sat");
    }
    drop((other, db));
    let (db, pages) = devices.pages(false);
    for page in [trip, plan] {
        edit_line(&pages, page, 1, "the cart sat");
    }
    drop((pages, db));

    let window = devices.open_app(cx);
    wait_for(window, cx, |window| {
        label(window, "sync-icon").is_some_and(|tip| tip.contains("2 changes met"))
    });
    click("sync-icon", window, cx);
    wait_for(window, cx, |window| items(window).len() == 2);
    let file = Connection::open(devices.app.paths().database).unwrap();
    let page_of_item = |index: u32| -> String {
        let sql = "SELECT hex(page_id) FROM sync_conflict ORDER BY made_at DESC, id DESC LIMIT 1 OFFSET ?1";
        file.query_row(sql, [index], |row| row.get(0)).unwrap()
    };
    let index_of_trip = (0u32..2)
        .find(|&index| page_of_item(index) == hex(trip))
        .unwrap();
    click(("met-version", index_of_trip), window, cx);
    wait_for(window, cx, |window| {
        window.try_find("page-history").is_some()
            && (0u32..4).any(|row| {
                label(window, ("version", row)).is_some_and(|row| row.ends_with("Another device"))
            })
    });
    click("version-restore", window, cx);
    let texts = |page: PageId| -> Vec<String> {
        let mut rows = file
            .prepare("SELECT text FROM block WHERE hex(page_id) = ?1 ORDER BY order_key")
            .unwrap();
        rows.query_map([hex(page)], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    wait_for(window, cx, |_| {
        texts(trip) == ["Green tea at 4", "the cast sat"]
    });
    wait_for(window, cx, |_| kept(&devices) == 1);
    click("sync-icon", window, cx);
    let history = "The page of the other device is in the page history.";
    wait_for(window, cx, |window| {
        items(window)
            == [format!(
                "Both devices changed the same words in “Plan”., Both versions are in the line. {history}"
            )]
    });

    // Another program removes the line, and then the page.
    let (db, pages) = devices.pages(false);
    let blocks = block_on(pages.text(plan)).unwrap().blocks().to_vec();
    block_on(pages.save_blocks(plan, vec![], vec![blocks[1].id()])).unwrap();
    wait_for(window, cx, |window| {
        items(window)
            == [format!(
                "Both devices changed the same words in “Plan”., The line is gone now. {history}"
            )]
    });
    block_on(pages.trash(vec![plan])).unwrap();
    block_on(pages.delete(plan)).unwrap();
    drop((pages, db));
    let gone = "Both devices changed the same words in a deleted page., The line is gone now.";
    wait_for(window, cx, |window| items(window) == [gone]);
    let has_version = |window: &mut Window| window.try_find(("met-version", 0u32)).is_some();
    assert!(
        !cx.update_window(window, |_, window, _| has_version(window))
            .unwrap()
    );
    click(("met-item", 0u32), window, cx);
    wait_for(window, cx, |window| items(window) == [gone]);

    click("met-remove-all", window, cx);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    wait_for(window, cx, |window| items(window).len() == 1);
    click("met-remove-all", window, cx);
    cx.simulate_prompt_answer("Remove All");
    wait_for(window, cx, |window| window.try_find("met-list").is_none());
    assert_eq!(kept(&devices), 0);
    let tip = cx
        .update_window(window, |_, window, _| label(window, "sync-icon"))
        .unwrap();
    assert_eq!(tip.as_deref(), Some("Synced"));
}
