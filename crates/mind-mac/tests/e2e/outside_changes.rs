//! What: This file is responsible for testing the changes that another program makes while the app is
//! open. The tests look at the open note, the caret, the tree, the tabs, and the Undo bar.
//! Why: an assistant writes while the user types. No text can be lost, and the caret must not move.
//! How: a second `Database` on the same file is the other program, with the name of an assistant. The
//! clock of the test goes on until the app looks for changes, or until its save comes first.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, Window, test::TestWindowExt as _,
};
use mind_core::{Database, DropSpot, PageId, PagesService};
use mind_editor::{Block, BlockId, Document};

use crate::support::{TempFolder, click, keys, label, open_app, wait_for_saved, wait_until};

/// The time until the app looks for changes, and the time until the save of a note.
const LOOK: Duration = Duration::from_millis(250);
const SAVE: Duration = Duration::from_millis(300);

/// The text of each block that shows.
fn texts(window: &Window) -> Vec<String> {
    let blocks = 0u32..20;
    blocks
        .map_while(|block| label(window, ("block", block)))
        .collect()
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
/// place of the caret, and Undo takes only the change of the assistant back. The app finds the change
/// first, or its save comes first.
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
        wait_for_saved(&claude, id, &typed);

        cx.executor().advance_clock(LOOK);
        wait_until(window, cx, |window| {
            label(window, "undo-toast").as_deref() == Some("Claude Code changed “Trip”")
        });
        click("undo", window, cx);
        let undone = ["one", "two typed!", "three"];
        wait_until(window, cx, |window| texts(window) == undone);
        wait_for_saved(&claude, id, &undone);
        // The save after Undo writes nothing over it.
        cx.executor().advance_clock(SAVE);
        cx.run_until_parked();
        wait_until(window, cx, |window| texts(window) == undone);
        cx.update_window(window, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
    }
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
