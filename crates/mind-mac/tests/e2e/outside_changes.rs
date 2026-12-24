//! What: This file is responsible for testing the changes that another program makes while the app is
//! open. The tests look at the open note, the caret, the tree, the tabs, and the Undo bar.
//! Why: an assistant writes while the user types. No text can be lost, and the caret must not move.
//! How: a second `Database` on the same file is the other program, with the name of an assistant. The
//! clock of the test goes on until the app looks for changes, or until its save comes first.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, Window, test::TestWindowExt as _,
};
use mind_core::{Database, DatabasesService, DropSpot, FieldKind, PageId, PagesService};
use mind_editor::{Block, BlockId, BlockKind, Document};
use rusqlite::Connection;

use crate::{
    databases::{Sample, click_cell, open_database, saved},
    page_links,
    page_tree::wait_for_rows,
    support::{TempFolder, click, keys, label, open_app, wait_for_prompt, wait_until},
};

/// The time until the app looks for changes, until the save of a note, and until a new title goes to the
/// links.
const LOOK: Duration = Duration::from_millis(250);
const SAVE: Duration = Duration::from_millis(300);
const LINKS: Duration = Duration::from_secs(1);

/// The text of each block that shows.
fn texts(window: &Window) -> Vec<String> {
    let blocks = 0u32..20;
    blocks
        .map_while(|block| label(window, ("block", block)))
        .collect()
}

/// Waits until the database has `want` as the texts of the page `id`. The app runs during the wait, because a
/// merge comes after the answer to a save, and one more save comes after the merge.
fn wait_for_saved(
    service: &PagesService,
    id: PageId,
    want: &[&str],
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    wait_until(window, cx, |_| {
        let text = block_on(service.text(id)).unwrap();
        text.blocks()
            .iter()
            .map(Block::text)
            .eq(want.iter().copied())
    });
}

/// Makes a page with the text `lines`, opens it in the app, and returns the pages of the assistant.
fn open_page(
    folder: &TempFolder,
    lines: &[&str],
    cx: &mut TestAppContext,
) -> (PagesService, PageId, AnyWindowHandle) {
    let paths = folder.paths();
    let db = Database::open(&paths.database).unwrap();
    let lines = lines.iter().map(|line| (*line).to_owned()).collect();
    let id = block_on(PagesService::new(&db).add("Trip", lines)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| !texts(window).is_empty());
    (PagesService::new(&db.by("Claude Code")), id, window)
}

/// The user types in the middle block, and the text is not saved yet. The assistant writes a block above
/// it, a word in the same block, and a word below it. The page has all of it, the next key goes to the
/// place of the caret, and Undo changes nothing, because the user wrote in a line that the assistant changed. After a
/// change of another line, Undo takes only the change of the assistant back. The app finds the change first, or its
/// save comes first.
#[gpui_kit::test]
fn typing_and_a_change_of_an_assistant_both_stay(cx: &mut TestAppContext) {
    for time in [LOOK, SAVE] {
        let folder = TempFolder::new();
        let (claude, id, window) = open_page(&folder, &["one", "two", "three"], cx);
        let base = block_on(claude.open(id)).unwrap().1;
        click(("block", 1u32), window, cx);
        keys(&["cmd-right", "' typed"], window, cx);
        let mut blocks = base.blocks().to_vec();
        for (index, text) in [(1, "good two"), (2, "three more")] {
            blocks[index] = Block::new(blocks[index].id(), text.into());
        }
        blocks.insert(0, Block::new(BlockId::new(), "above".into()));
        block_on(claude.save_merged(id, base, Document::new(blocks))).unwrap();

        cx.executor().advance_clock(time);
        let both = ["above", "one", "good two typed", "three more"];
        wait_until(window, cx, |window| texts(window) == both);
        keys(&["'!"], window, cx);
        let typed = ["above", "one", "good two typed!", "three more"];
        wait_until(window, cx, |window| texts(window) == typed);
        cx.executor().advance_clock(SAVE);
        wait_for_saved(&claude, id, &typed, window, cx);

        cx.executor().advance_clock(LOOK);
        wait_until(window, cx, |window| {
            label(window, "undo-toast").as_deref() == Some("Claude Code changed “Trip”")
        });
        click("undo", window, cx);
        wait_until(window, cx, |_| true);
        wait_for_prompt(cx);
        let (title, detail) = cx.pending_prompt().unwrap();
        assert_eq!(title, "Mind could not undo the change");
        assert!(detail.contains("Nothing was taken back"), "{detail}");
        cx.simulate_prompt_answer("OK");
        wait_until(window, cx, |window| texts(window) == typed);
        wait_for_saved(&claude, id, &typed, window, cx);

        let base = block_on(claude.text(id)).unwrap();
        let mut blocks = base.blocks().to_vec();
        blocks[3] = Block::new(blocks[3].id(), "four".into());
        block_on(claude.save_merged(id, base, Document::new(blocks))).unwrap();
        click(("block", 2u32), window, cx);
        keys(&["cmd-right", "' now"], window, cx);
        cx.executor().advance_clock(time);
        let next = ["above", "one", "good two typed! now", "four"];
        wait_until(window, cx, |window| texts(window) == next);
        cx.executor().advance_clock(SAVE);
        wait_for_saved(&claude, id, &next, window, cx);
        cx.executor().advance_clock(LOOK);
        wait_until(window, cx, |window| label(window, "undo-toast").is_some());
        click("undo", window, cx);
        let undone = ["above", "one", "good two typed! now", "three more"];
        wait_until(window, cx, |window| texts(window) == undone);
        wait_for_saved(&claude, id, &undone, window, cx);
        // The save after Undo writes nothing over it.
        cx.executor().advance_clock(SAVE);
        cx.run_until_parked();
        wait_until(window, cx, |window| texts(window) == undone);
        cx.update_window(window, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
    }
}

/// The assistant changes a block. The user types in the same block and closes the tab at once, before the app
/// looks for changes. The text of both goes to the database, although no view shows the note.
#[gpui_kit::test]
fn text_typed_before_a_tab_closes_joins_a_change_of_an_assistant(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, id, window) = open_page(&folder, &["one", "two"], cx);
    click(("block", 1u32), window, cx);
    let base = block_on(claude.text(id)).unwrap();
    let mut blocks = base.blocks().to_vec();
    blocks[1] = Block::new(blocks[1].id(), "good two".into());
    block_on(claude.save_merged(id, base, Document::new(blocks))).unwrap();
    keys(&["cmd-right", "' typed"], window, cx);
    click(("close-tab", 0u32), window, cx);
    wait_until(window, cx, |window| texts(window).is_empty());
    wait_for_saved(&claude, id, &["one", "good two typed"], window, cx);
}

/// The user changes a value, and an assistant gives the field another type. ⌘Z must not write the old value,
/// which the new type does not show. A later change of the user has Undo.
#[gpui_kit::test]
fn undo_hides_no_value_after_an_assistant_changed_the_type(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Number], &[&["Dune", "5"]]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click_cell(0, 1, window, cx);
    keys(&["'7", "enter"], window, cx);
    assert_eq!(saved(&sample, window, cx), [["Dune", "7"]]);

    let claude = Database::open(folder.paths().database).unwrap();
    let claude = DatabasesService::new(&claude.by("Claude Code"));
    let (tree, content) = (block_on(sample.pages.tree()).unwrap(), sample.content());
    let field = content.fields()[1].id;
    let edit = content.change_kind(&tree, field, FieldKind::Text);
    block_on(claude.save(sample.id, edit.changes, Vec::new())).unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| label(window, "undo-toast").is_some());
    click_cell(0, 1, window, cx);
    keys(&["cmd-z"], window, cx);
    assert_eq!(saved(&sample, window, cx), [["Dune", "7"]]);
    keys(&["'seven", "enter", "cmd-z"], window, cx);
    assert_eq!(saved(&sample, window, cx), [["Dune", "7"]]);
}

/// The assistant gives the open page a new title, makes a page inside it, and moves the open page to the
/// Trash. Each change shows in the sidebar, and the tab closes. Undo brings the page back.
#[gpui_kit::test]
fn the_tree_and_the_tabs_follow_an_assistant(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, id, window) = open_page(&folder, &["one"], cx);
    let row = |window: &Window, row: u32| label(window, ("page-row", row));
    block_on(claude.rename(id, "Holiday")).unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| {
        row(window, 0).as_deref() == Some("Holiday")
            && label(window, "page-title").as_deref() == Some("Holiday")
    });
    let other = block_on(claude.add("Plan", Vec::new())).unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| {
        row(window, 1).as_deref() == Some("Plan")
            && label(window, "undo-toast").as_deref() == Some("Claude Code changed “Plan”")
    });
    let tree = block_on(claude.tree()).unwrap();
    let into_holiday = DropSpot::Inside(tree.rows(&Default::default())[0]);
    let inside = tree.places_after_drop(other, into_holiday).unwrap();
    block_on(claude.set_places(inside)).unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| row(window, 1).is_none());

    block_on(claude.trash(vec![id])).unwrap();
    cx.executor().advance_clock(LOOK);
    wait_until(window, cx, |window| {
        row(window, 0).is_none()
            && texts(window).is_empty()
            && label(window, "undo-toast").as_deref() == Some("Claude Code changed 2 pages")
    });
    click("undo", window, cx);
    wait_until(window, cx, |window| {
        row(window, 0).as_deref() == Some("Holiday") && window.try_find("undo-toast").is_none()
    });
}

/// The user renames a page, and an open note links to it. Then the assistant changes the text of the link,
/// and the user takes that back. The app must not take its own new title for a change of the assistant:
/// no word comes two times, and the change stays away after Undo.
#[gpui_kit::test]
fn a_change_after_a_new_title_in_a_link_comes_one_time(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let (user, ids) = page_links::pages(&database, &[("Plan", ""), ("Trip", "See @")]);
    let claude = PagesService::new(&Database::open(&database).unwrap().by("Claude Code"));
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Trip", 0)], window, cx);
    page_links::open(1, "Trip", window, cx);
    page_links::rename("Goals", window, cx);
    cx.executor().advance_clock(LINKS);
    wait_until(window, cx, |window| texts(window) == ["See Goals"]);
    wait_for_saved(&user, ids[1], &["See Goals"], window, cx);
    cx.run_until_parked();

    let base = block_on(claude.text(ids[1])).unwrap();
    let mut new = base.clone();
    new.apply(&mind_editor::Op::InsertText {
        block: base.blocks()[0].id(),
        at: 0,
        text: "Read and s".into(),
        spans: Default::default(),
    });
    block_on(claude.save_merged(ids[1], base, new)).unwrap();
    cx.executor().advance_clock(LOOK);
    let changed = ["Read and sSee Goals"];
    wait_until(window, cx, |window| texts(window) == changed);
    wait_until(window, cx, |window| window.try_find("undo").is_some());
    click("undo", window, cx);
    wait_until(window, cx, |window| texts(window) == ["See Goals"]);
    for _ in 0..4 {
        cx.executor().advance_clock(LINKS);
        cx.run_until_parked();
    }
    assert_eq!(block_on(claude.preview(ids[1], 5)).unwrap(), ["See Goals"]);
    wait_until(window, cx, |window| texts(window) == ["See Goals"]);
}

/// The user removes a block, and another program keeps the file busy, thus that save waits. The user takes
/// the removal back and types in the next block, which the other program changes also. The block that came
/// back must stay.
#[gpui_kit::test]
fn a_block_that_comes_back_during_a_save_stays(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, id, window) = open_page(&folder, &["one", "two", "three"], cx);
    let other = Connection::open(folder.paths().database).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    click(("block", 1u32), window, cx);
    keys(&["escape", "backspace"], window, cx);
    wait_until(window, cx, |window| texts(window) == ["one", "three"]);
    cx.executor().advance_clock(SAVE);
    cx.run_until_parked();
    keys(&["cmd-z"], window, cx);
    wait_until(window, cx, |window| {
        texts(window) == ["one", "two", "three"]
    });
    click(("block", 2u32), window, cx);
    keys(&["cmd-right", "' typed"], window, cx);
    cx.executor().advance_clock(SAVE);
    cx.run_until_parked();
    other
        .execute("UPDATE block SET kind = 1 WHERE text = 'three'", [])
        .unwrap();
    other.execute_batch("COMMIT").unwrap();
    // Each save that the database refuses is followed by the next one.
    for _ in 0..20 {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(10));
        cx.executor().advance_clock(SAVE);
    }
    let all = ["one", "two", "three typed"];
    wait_for_saved(&claude, id, &all, window, cx);
    wait_until(window, cx, |window| texts(window) == all);
    let kind = block_on(claude.text(id)).unwrap().blocks()[2].kind();
    assert_eq!(kind, BlockKind::Heading1);
}

/// The assistant makes a divider of the block with the caret, before or during the typing. A divider shows no text,
/// thus the typed text goes to a block that shows it.
#[gpui_kit::test]
fn typed_text_does_not_go_into_a_divider(cx: &mut TestAppContext) {
    for (is_typing, want) in [(false, ["typed!one", ""]), (true, ["one", "two typed!"])] {
        let folder = TempFolder::new();
        let (claude, id, window) = open_page(&folder, &["one", "two"], cx);
        click(("block", 1u32), window, cx);
        keys(&["cmd-right"], window, cx);
        if is_typing {
            keys(&["' typed"], window, cx);
        }
        let base = block_on(claude.text(id)).unwrap();
        let mut blocks = base.blocks().to_vec();
        blocks[1] = Block::new(blocks[1].id(), String::new()).with_kind(BlockKind::Divider, 0);
        block_on(claude.save_merged(id, base, Document::new(blocks))).unwrap();
        cx.executor().advance_clock(LOOK);
        cx.run_until_parked();
        wait_until(window, cx, |window| label(window, "undo-toast").is_some());
        keys(&[if is_typing { "'!" } else { "'typed!" }], window, cx);
        cx.executor().advance_clock(SAVE);
        let mut want = want.to_vec();
        if is_typing {
            want.push("");
        }
        wait_for_saved(&claude, id, &want, window, cx);
        cx.update_window(window, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
    }
}

/// The assistant gives the blocks a new order again and again, with more than one move each time. The next
/// key always goes to the block of the caret.
#[gpui_kit::test]
fn the_caret_stays_in_its_block_when_an_assistant_moves_blocks(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (claude, id, window) = open_page(&folder, &["a", "b", "c", "d", "e", "f"], cx);
    click(("block", 2u32), window, cx);
    keys(&["cmd-right"], window, cx);
    let orders = [
        [5, 4, 3, 2, 1, 0],
        [1, 0, 3, 2, 5, 4],
        [2, 4, 0, 5, 1, 3],
        [3, 5, 1, 4, 0, 2],
        [4, 0, 5, 2, 3, 1],
        [0, 3, 1, 5, 2, 4],
    ];
    for order in orders {
        let base = block_on(claude.text(id)).unwrap();
        let blocks = order.map(|index| base.blocks()[index].clone()).to_vec();
        let mut want: Vec<_> = blocks.iter().map(|block| block.text().to_owned()).collect();
        block_on(claude.save_merged(id, base, Document::new(blocks))).unwrap();
        cx.executor().advance_clock(LOOK);
        wait_until(window, cx, |window| texts(window) == want);
        keys(&["'!"], window, cx);
        let block = want.iter_mut().find(|text| text.starts_with('c')).unwrap();
        block.push('!');
        wait_until(window, cx, |window| texts(window) == want);
        cx.executor().advance_clock(SAVE);
        let want: Vec<_> = want.iter().map(String::as_str).collect();
        wait_for_saved(&claude, id, &want, window, cx);
        cx.run_until_parked();
    }
}
