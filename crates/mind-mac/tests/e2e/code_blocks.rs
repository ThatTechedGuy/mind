//! What: This file is responsible for testing code blocks. The test checks the language that the
//! text looks like, line breaks in the code, and the language that the user picks. Two more tests
//! check that the caret moves through the parts of a long code block.
//! Why: code must show the colours of its language with no work from the user. When the guess
//! is wrong, the pick must stay after ⌘Z and ⇧⌘Z, and after the app closes.
//! How: it saves a note with Rust code into a temporary database, opens it as the user does,
//! and reads the button of the language. It types "``` " and JSON with Enter in an empty
//! paragraph. Then it picks Shell in the menu of the button, undoes and redoes the pick, and
//! reads the database. The second test opens a code block of 45 lines, which draws in two parts,
//! and moves the caret up and down over the edge with the arrow keys. The caret goes two lines
//! past the edge each time, thus a part with a line too many or a line too few fails it. The
//! third test moves the caret down each line of a code block of 240 lines, whose far parts draw
//! their text only when they come near the window. Each part must know its place, else the
//! caret stops at the first part that seems far.

use std::{thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};
use mind_editor::{BlockKind, Document, code::Language};

use crate::support::{TempFolder, click, keys, label, open_app, wait_until};

/// The Rust code of the first block.
const RUST: &str = "fn main() {\n    let x = 1;\n}";

/// The JSON that the test types into the second block.
const JSON: &str = "{\"a\": 1,\n\"b\": 2}";

#[gpui_kit::test]
fn code_gets_its_language_and_keeps_a_picked_one(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Code", vec![RUST.to_owned(), String::new()])).unwrap();
    let (_, document) = block_on(service.open(id)).unwrap();
    let mut blocks = document.blocks().to_vec();
    blocks[0] = blocks[0]
        .clone()
        .with_kind(BlockKind::Code { language: None }, 0);
    let ids = blocks.iter().map(|block| block.id()).collect();
    block_on(service.save_changes(id, &Document::new(blocks), ids)).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    // The code block shows the language that its text looks like.
    wait_until(window, cx, |window| {
        label(window, ("code-language", 0u32)).as_deref() == Some("Rust")
    });

    // "``` " makes a code block. Enter adds a line, and the block stays one block.
    click(("block", 1u32), window, cx);
    keys(&["'``` ", "'{\"a\": 1,", "enter", "'\"b\": 2}"], window, cx);
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("block", 1u32)).as_deref(), Some(JSON));
        assert!(window.try_find(("block", 2u32)).is_none());
        assert_eq!(
            label(window, ("code-language", 1u32)).as_deref(),
            Some("JSON")
        );
    })
    .unwrap();

    // The menu of the button picks Shell, which shows with no scroll. Item 0 is "Auto-detect".
    let shell = 1 + Language::ALL
        .iter()
        .position(|language| *language == Language::Shell)
        .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.click(("code-language", 1u32), cx);
        window.render_frame(cx);
        window.within("popup-menu").click(shell, cx);
    })
    .unwrap();
    let language = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            label(window, ("code-language", 1u32))
        })
        .unwrap()
    };
    assert_eq!(language(cx).as_deref(), Some("Shell"));
    // ⌘Z takes the pick back, and ⇧⌘Z does it again.
    keys(&["cmd-z"], window, cx);
    assert_eq!(language(cx).as_deref(), Some("JSON"));
    keys(&["shift-cmd-z"], window, cx);
    assert_eq!(language(cx).as_deref(), Some("Shell"));

    // The database keeps the kinds and the line breaks.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let shell = Some(Language::Shell);
    let expected = [
        (RUST.to_owned(), BlockKind::Code { language: None }),
        (JSON.to_owned(), BlockKind::Code { language: shell }),
    ];
    // The app writes on its own database thread, thus a read straight after the close can come
    // before the write.
    let mut saved = Vec::new();
    for _ in 0..1000 {
        let (_, document) = block_on(service.open(id)).unwrap();
        saved = document
            .blocks()
            .iter()
            .map(|block| (block.text().to_owned(), block.kind()))
            .collect();
        if saved == expected {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(saved, expected);
}

/// Opens the app with a note that has one code block of `lines`, and opens the note.
fn open_code(lines: &[String], cx: &mut TestAppContext) -> (TempFolder, AnyWindowHandle) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Code", vec![lines.join("\n")])).unwrap();
    let (_, document) = block_on(service.open(id)).unwrap();
    let blocks = vec![
        document.blocks()[0]
            .clone()
            .with_kind(BlockKind::Code { language: None }, 0),
    ];
    let ids = blocks.iter().map(|block| block.id()).collect();
    block_on(service.save_changes(id, &Document::new(blocks), ids)).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    (folder, window)
}

/// Checks that the label of the code block is `lines`.
fn assert_code(lines: &[String], window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(label(window, ("block", 0u32)), Some(lines.join("\n")));
    })
    .unwrap();
}

/// A code block of 45 lines, "l1" to "l45". A part has at most 40 lines, thus it draws in
/// two parts.
#[gpui_kit::test]
fn the_caret_moves_over_the_edge_of_two_parts_of_code(cx: &mut TestAppContext) {
    let lines: Vec<String> = (1..=45).map(|line| format!("l{line}")).collect();
    let (_folder, window) = open_code(&lines, cx);

    // The caret goes to the end of line 45, in the second part. Six lines up is line 39, in the
    // first part, and two lines down is line 41, in the second part. Thus the caret crosses
    // the edge in each direction, and an empty line at the edge would catch it.
    click(("block", 0u32), window, cx);
    let up = ["up"; 6];
    let rest = ["'x", "down", "down", "'y"];
    let steps: Vec<&str> = ["cmd-down"].into_iter().chain(up).chain(rest).collect();
    keys(&steps, window, cx);
    let mut expected = lines.clone();
    expected[38].push('x');
    expected[40].push('y');
    assert_code(&expected, window, cx);
}

/// A code block of 240 lines, "l001" to "l240", in six parts. The parts far below the window
/// draw their text only when they come near it.
#[gpui_kit::test]
fn the_caret_goes_down_each_line_of_a_long_code_block(cx: &mut TestAppContext) {
    let lines: Vec<String> = (1..=240).map(|line| format!("l{line:03}")).collect();
    let (_folder, window) = open_code(&lines, cx);

    // From the end of the first line, ↓ goes to the end of each next line, also into a part
    // that was far from the window, and the window scrolls with the caret. A frame comes after
    // each key, as in the app.
    cx.update_window(window, |_, window, cx| {
        window.click_at(("block", 0u32), point(px(1.), px(1.)), cx);
    })
    .unwrap();
    keys(&["cmd-right"], window, cx);
    for _ in 0..239 {
        keys(&["down"], window, cx);
    }
    keys(&["'x"], window, cx);
    let mut expected = lines.clone();
    expected[239].push('x');
    assert_code(&expected, window, cx);
}
