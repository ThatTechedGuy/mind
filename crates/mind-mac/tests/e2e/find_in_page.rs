//! What: This file is responsible for testing ⌘F. The test finds text in blocks that show, in a
//! closed toggle, in a hidden tab, and in a cell of a table. It also checks the count, the keys, an
//! edit while the bar is open, a text with no match, and Esc.
//! Why: a match that the user cannot see is a match that the app lost. Enter must open the toggle or
//! the tab around it.
//! How: it saves a page with hidden blocks, opens it, and presses the keys. The label of the bar is
//! the count. Text typed after Esc goes in the place of the current match, thus it shows which match
//! was the current one, and that the text has the focus.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::{Block, BlockId, BlockKind, Document, Table};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The count in the find bar, or `None` when the bar is closed.
fn count(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    read("find-bar", window, cx)
}

/// The text of block `block`, or `None` when the block does not show.
fn text(block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    read(("block", block), window, cx)
}

fn read(
    id: impl Into<gpui_kit::ElementId>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Option<String> {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, id)
    })
    .unwrap()
}

#[gpui_kit::test]
fn command_f_goes_through_the_matches_and_opens_hidden_blocks(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Garden", Vec::new())).unwrap();
    let (_, old) = block_on(service.open(id)).unwrap();
    let block = |text: &str, kind, depth| {
        Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
    };
    let document = Document::new(vec![
        block("Rose and rosemary", BlockKind::Paragraph, 0),
        block("Closed", BlockKind::Toggle { open: false }, 0),
        block("A ROSE inside", BlockKind::Paragraph, 1),
        block("", BlockKind::Tabs { active: 0 }, 0),
        block("One", BlockKind::Tab, 1),
        block("first tab", BlockKind::Paragraph, 2),
        block("Two", BlockKind::Tab, 1),
        block("rose tab", BlockKind::Paragraph, 2),
        block("", BlockKind::Table(Table::NEW), 0),
        block("", BlockKind::TableRow, 1),
        block("cell rose", BlockKind::CELL, 2),
        block("The end", BlockKind::Paragraph, 0),
    ]);
    let blocks = document.blocks().iter().chain(old.blocks());
    let ids = blocks.map(Block::id).collect();
    block_on(service.save_changes(id, &document, ids)).unwrap();

    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    // With no page, ⌘F does nothing.
    keys(&["cmd-f"], window, cx);
    assert_eq!(count(window, cx), None);
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    assert_eq!(text(2, window, cx), None);
    assert_eq!(text(7, window, cx), None);

    // The page has no caret, thus the first match is the first one on the screen.
    keys(&["cmd-f"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some(""));
    keys(&["'rose"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 5"));
    keys(&["enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("2 of 5"));
    assert_eq!(text(2, window, cx), None);

    // The next match is in the closed toggle, and the one after it in the hidden tab.
    keys(&["enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("3 of 5"));
    assert_eq!(text(2, window, cx).as_deref(), Some("A ROSE inside"));
    keys(&["enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("4 of 5"));
    assert_eq!(text(7, window, cx).as_deref(), Some("rose tab"));
    assert_eq!(text(5, window, cx), None);

    // After the last match comes the first one, and ⇧Enter goes back. The buttons do the same.
    keys(&["enter", "enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 5"));
    keys(&["shift-enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("5 of 5"));
    click("find-next", window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 5"));
    click("find-previous", window, cx);
    click("find-previous", window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("4 of 5"));

    // Esc closes the bar, and the text has the focus with the match selected.
    keys(&["escape"], window, cx);
    assert_eq!(count(window, cx), None);
    keys(&["'Lily"], window, cx);
    assert_eq!(text(7, window, cx).as_deref(), Some("Lily tab"));

    // The search starts at the caret. An edit while the bar is open changes the count.
    keys(&["cmd-f", "'rose"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("4 of 4"));
    click(("block", 11u32), window, cx);
    keys(&["cmd-right", "' rose"], window, cx);
    assert_eq!(text(11, window, cx).as_deref(), Some("The end rose"));
    assert_eq!(count(window, cx).as_deref(), Some("1 of 5"));
    // Enter goes from the caret: to the first match after it, and ⇧Enter to the last before it.
    click(("block", 11u32), window, cx);
    keys(&["cmd-left", "cmd-f", "enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("5 of 5"));
    click(("block", 11u32), window, cx);
    keys(&["cmd-left", "cmd-f", "shift-enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("4 of 5"));

    // Typing does not open a toggle, because a part of a word can be in many of them. After a click,
    // Enter goes from the caret, and not to the hidden match.
    keys(&["escape"], window, cx);
    click(("block-marker", 1u32), window, cx);
    click(("block", 0u32), window, cx);
    keys(&["cmd-right", "cmd-f", "'rose"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("3 of 5"));
    click(("block", 11u32), window, cx);
    keys(&["cmd-left", "cmd-f", "enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("5 of 5"));
    assert_eq!(text(2, window, cx), None);
    // New text also starts at the caret, thus the bar and Enter have the same match.
    keys(&["enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 5"));
    click(("block", 11u32), window, cx);
    keys(&["cmd-left", "cmd-f", "'ros", "'e"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("5 of 5"));
    // "se" is in "Rose", and "se i" only in the toggle. After Esc, no text of "Rose" is selected.
    keys(&["escape"], window, cx);
    click(("block", 0u32), window, cx);
    keys(&["cmd-left", "cmd-f", "'se", "' i"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 1"));
    keys(&["escape", "'+"], window, cx);
    assert_eq!(text(0, window, cx).as_deref(), Some("Ro+se and rosemary"));
    keys(&["cmd-z", "cmd-f", "'inside"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 1"));
    assert_eq!(text(2, window, cx), None);
    keys(&["enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("1 of 1"));
    assert_eq!(text(2, window, cx).as_deref(), Some("A ROSE inside"));

    // A text that is not there. Enter does nothing, and Esc gives the focus back to the text.
    keys(&["cmd-f", "'xyz", "enter"], window, cx);
    assert_eq!(count(window, cx).as_deref(), Some("No results"));
    keys(&["escape", "'s"], window, cx);
    assert_eq!(count(window, cx), None);
    assert_eq!(text(2, window, cx).as_deref(), Some("A ROSE s"));
}
