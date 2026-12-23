//! What: This file is responsible for testing the Trash screen, and the removal of a page after 30 days.
//! Why: a page that is deleted for ever does not come back. Thus Mind must ask first, must delete only
//! what the user picked, and must keep a page for all of its 30 days.
//! How: the tests move a page with a page inside it, and a database with a row, to the Trash. They search
//! them, restore one, and delete the other, with the Trash also open in a second window. For the 30 days,
//! a second connection changes the times in the database. It also adds triggers that refuse a write.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, DatabasesService, PageId, PagesService};
use mind_mac::app::commands::NewWindow;
use rusqlite::Connection;

use crate::{
    page_drag::{Part, drag},
    page_tree::wait_for_rows,
    row_menu::{MOVE_TO_TRASH, menu_item},
    slow_writes::{close_alert, wait_for_database},
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// Waits until the Trash screen has exactly these rows, or this message in their place.
fn wait_for_trash(
    rows: &[&str],
    message: Option<&str>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    wait_until(window, cx, |window| {
        let shown: Vec<_> = (0u32..9)
            .map_while(|index| label(window, ("trash-row", index)))
            .collect();
        shown == rows && label(window, "trash-message").as_deref() == message
    });
}

/// The pages "Plan" with "Goals" inside it, and "Notes".
fn pages(folder: &TempFolder) -> (Database, PagesService, [PageId; 3], Connection) {
    let db = Database::open(folder.paths().database).unwrap();
    let service = PagesService::new(&db);
    let plan = block_on(service.add("Plan", Vec::new())).unwrap();
    let goals = block_on(service.create(Some(plan))).unwrap().id();
    block_on(service.rename(goals, "Goals")).unwrap();
    let notes = block_on(service.add("Notes", Vec::new())).unwrap();
    let file = Connection::open(folder.paths().database).unwrap();
    (db, service, [plan, goals, notes], file)
}

/// Asks to delete row `row`, and gives the answer `answer`.
fn delete(
    row: u32,
    question: &str,
    answer: &str,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    click(("trash-delete", row), window, cx);
    assert_eq!(cx.pending_prompt().unwrap().0, question);
    cx.simulate_prompt_answer(answer);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn pages_and_databases_leave_the_trash_whole(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (db, service, _, file) = pages(&folder);
    let databases = DatabasesService::new(&db);
    let tasks = block_on(databases.create(None)).unwrap().id();
    block_on(service.rename(tasks, "Tasks")).unwrap();
    block_on(databases.add_row(tasks, "Paint", Vec::new()).1).unwrap();
    cx.executor().allow_parking();
    let (first, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Notes", 0), ("Tasks", 0)], first, cx);
    cx.update_window(first, |_, window, cx| {
        window.dispatch_action(Box::new(NewWindow), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let second = *cx.windows().iter().find(|other| **other != first).unwrap();
    click("open-trash", second, cx);
    wait_for_trash(&[], Some("The Trash is empty."), second, cx);

    menu_item(0, MOVE_TO_TRASH, first, cx);
    wait_for_rows(&[("Notes", 0), ("Tasks", 0)], first, cx);
    menu_item(1, MOVE_TO_TRASH, first, cx);
    wait_for_rows(&[("Notes", 0)], first, cx);
    let (tasks_row, plan_row) = (
        "Tasks, 30 days left · 1 page inside it",
        "Plan, 30 days left · 1 page inside it",
    );
    click("open-trash", first, cx);
    for window in [first, second] {
        wait_for_trash(&[tasks_row, plan_row], None, window, cx);
    }

    // The search has the focus, and finds a page by the title of a page inside it.
    keys(&["'goals"], first, cx);
    let found = format!("{plan_row} · found “Goals”");
    wait_for_trash(&[&found], None, first, cx);
    keys(&["'zz"], first, cx);
    wait_for_trash(&[], Some("No results"), first, cx);
    keys(&["cmd-a", "backspace"], first, cx);
    wait_for_trash(&[tasks_row, plan_row], None, first, cx);

    // A page comes back with the page inside it, in both windows.
    click(("trash-restore", 1u32), first, cx);
    for window in [first, second] {
        wait_for_trash(&[tasks_row], None, window, cx);
        wait_for_rows(&[("Plan", 0), ("Notes", 0)], window, cx);
    }

    // Cancel keeps the database. The Undo bar still offers to bring it back, until it is deleted.
    let count = || -> i64 {
        file.query_row("SELECT count(*) FROM page", [], |row| row.get(0))
            .unwrap()
    };
    let question = "Delete “Tasks” and 1 page inside it for ever?";
    delete(0, question, "Cancel", first, cx);
    wait_for_trash(&[tasks_row], None, first, cx);
    assert_eq!(count(), 5);
    cx.update_window(first, |_, window, _| {
        assert!(window.try_find("undo-toast").is_some());
    })
    .unwrap();
    delete(0, question, "Delete for ever", first, cx);
    for window in [first, second] {
        wait_for_trash(&[], Some("The Trash is empty."), window, cx);
        wait_until(window, cx, |window| window.try_find("undo-toast").is_none());
    }
    assert_eq!(count(), 3);

    // Esc closes the screen.
    keys(&["escape"], first, cx);
    wait_until(first, cx, |window| window.try_find("trash").is_none());
}

#[gpui_kit::test]
fn a_page_goes_after_30_days_in_the_trash_and_not_before(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, service, [plan, _, notes], file) = pages(&folder);
    block_on(service.trash(vec![plan])).unwrap();
    block_on(service.trash(vec![notes])).unwrap();
    let days_ago = |title: &str, days: i64| {
        file.execute(
            "UPDATE page SET trashed_at = trashed_at - ?2 WHERE title = ?1",
            (title, days * 24 * 60 * 60 * 1000),
        )
        .unwrap();
    };
    days_ago("Plan", 30);
    days_ago("Goals", 30);
    days_ago("Notes", 29);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    click("open-trash", window, cx);
    wait_for_trash(&["Notes, 1 day left"], None, window, cx);

    // One day later, Mind is still open.
    days_ago("Notes", 1);
    cx.executor().advance_clock(Duration::from_secs(60 * 60));
    wait_for_trash(&[], Some("The Trash is empty."), window, cx);
    let left: i64 = file
        .query_row("SELECT count(*) FROM page", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[gpui_kit::test]
fn the_trash_tells_when_it_fails_and_keeps_its_pages(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, service, [.., notes], file) = pages(&folder);
    block_on(service.trash(vec![notes])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0)], window, cx);
    file.execute_batch("ALTER TABLE page RENAME COLUMN trashed_at TO away")
        .unwrap();
    click("open-trash", window, cx);
    close_alert("Mind could not load the Trash", cx);
    wait_for_trash(&[], Some("The Trash did not load."), window, cx);
    file.execute_batch("ALTER TABLE page RENAME COLUMN away TO trashed_at")
        .unwrap();
    click("trash-load-again", window, cx);
    let row = ["Notes, 30 days left"];
    wait_for_trash(&row, None, window, cx);

    file.execute_batch(
        "CREATE TRIGGER no_restore BEFORE UPDATE OF trashed_at ON page \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END; \
         CREATE TRIGGER no_delete BEFORE DELETE ON page \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    click(("trash-restore", 0u32), window, cx);
    close_alert("Mind could not take the note out of the Trash", cx);
    delete(0, "Delete “Notes” for ever?", "Delete for ever", window, cx);
    close_alert("Mind could not delete the page", cx);
    wait_for_trash(&row, None, window, cx);
    wait_for_rows(&[("Plan", 0)], window, cx);

    // The keys alone restore the page.
    file.execute_batch("DROP TRIGGER no_restore; DROP TRIGGER no_delete;")
        .unwrap();
    keys(&["tab", "enter"], window, cx);
    wait_for_rows(&[("Plan", 0), ("Notes", 0)], window, cx);
}

/// A restore that fails keeps the step of the Undo bar. A page that the user restored alone stays when
/// the page around it is deleted. Undo of its move then gives it back to the top level.
#[gpui_kit::test]
fn undo_works_after_a_failed_restore_and_after_a_delete(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, service, [_, goals, _], file) = pages(&folder);
    block_on(service.trash(vec![goals])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Notes", 0)], window, cx);
    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("Notes", 0)], window, cx);
    file.execute_batch(
        "CREATE TRIGGER no_restore BEFORE UPDATE OF trashed_at ON page \
         BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
    )
    .unwrap();
    click("open-trash", window, cx);
    let (plan_row, goals_row) = (
        "Plan, 30 days left · 1 page inside it",
        "Goals, 30 days left",
    );
    wait_for_trash(&[plan_row, goals_row], None, window, cx);
    click(("trash-restore", 0u32), window, cx);
    close_alert("Mind could not take the note out of the Trash", cx);
    file.execute_batch("DROP TRIGGER no_restore").unwrap();
    keys(&["escape"], window, cx);
    click("undo", window, cx);
    wait_for_rows(&[("Plan", 0), ("Notes", 0)], window, cx);

    menu_item(0, MOVE_TO_TRASH, window, cx);
    click("open-trash", window, cx);
    wait_for_trash(&[plan_row, goals_row], None, window, cx);
    click(("trash-restore", 1u32), window, cx);
    wait_for_trash(&["Plan, 30 days left"], None, window, cx);
    keys(&["escape"], window, cx);
    wait_for_rows(&[("Goals", 0), ("Notes", 0)], window, cx);
    drag(0, 1, Part::Middle, window, cx);
    wait_for_rows(&[("Notes", 0), ("Goals", 1)], window, cx);
    click("open-trash", window, cx);
    wait_for_trash(&["Plan, 30 days left"], None, window, cx);
    let question = "Delete “Plan” for ever?";
    delete(0, question, "Delete for ever", window, cx);
    wait_for_trash(&[], Some("The Trash is empty."), window, cx);
    keys(&["escape"], window, cx);
    click("undo", window, cx);
    wait_for_database(
        &file,
        "SELECT parent_id IS NULL FROM page WHERE title = 'Goals'",
    );
    wait_for_rows(&[("Goals", 0), ("Notes", 0)], window, cx);
}

/// The button with the focus goes away while its window is not in front. The keys then stay in the panel,
/// and do not go to the page under it.
#[gpui_kit::test]
fn the_trash_keeps_the_keys_when_its_row_goes_away(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (_, service, [_, _, notes], _) = pages(&folder);
    block_on(service.trash(vec![notes])).unwrap();
    cx.executor().allow_parking();
    let (first, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0)], first, cx);
    cx.update_window(first, |_, window, cx| {
        window.dispatch_action(Box::new(NewWindow), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let second = *cx.windows().iter().find(|other| **other != first).unwrap();
    wait_for_rows(&[("Plan", 0)], second, cx);
    click(("page-row", 0u32), second, cx);
    wait_until(second, cx, |window| window.try_find("page-title").is_some());
    for window in [second, first] {
        click("open-trash", window, cx);
        wait_for_trash(&["Notes, 30 days left"], None, window, cx);
    }
    keys(&["tab"], second, cx);
    click(("trash-restore", 0u32), first, cx);
    wait_for_trash(&[], Some("The Trash is empty."), second, cx);
    cx.update_window(second, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    for key in ["shift-tab", "tab"] {
        for _ in 0..20 {
            keys(&[key, "'x"], second, cx);
        }
    }
    keys(&["escape"], second, cx);
    wait_until(second, cx, |window| {
        window.try_find("trash").is_none() && label(window, "page-title").as_deref() == Some("Plan")
    });
}
