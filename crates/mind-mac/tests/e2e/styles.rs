//! What: This file is responsible for testing the styles of text. The test checks that each piece
//! of a styled note shows its style, that typed text gets the style before it, that undo gives back
//! a removed style, and that a copy keeps the styles.
//! Why: a note with bold, code, and links must look the same each time that it opens, and an
//! edit must not lose the styles of the text around it.
//! How: it saves a note with each style into a temporary database, opens it as the user does,
//! and reads the styles from the accessibility description of the row. It types, deletes, and
//! undoes with the keys. Then it duplicates the note from the menu of its row and opens the copy.

use std::{sync::Arc, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::{Colour, Document, InlineStyle, Mark, Marks, Span, Spans};

use crate::{
    row_menu::{DUPLICATE, menu_item},
    support::{TempFolder, click, label, open_app, type_keys, wait_until},
};

/// The text of the note. Each word has the style of its name.
const TEXT: &str = "bold italic underline struck code link red";

/// The styles of the words of `TEXT`, as the row describes them, after "bold" became "bolder".
const STYLES: &str = "bolder: bold; italic: italic; underline: underline; struck: strikethrough; \
                      code: code; link: link https://example.com; red: red text, yellow highlight";

/// The spans of `TEXT`: one for each word, with the style of its name.
fn spans() -> Spans {
    let mark = |mark| InlineStyle {
        marks: Marks::default().with(mark),
        ..InlineStyle::default()
    };
    let styles = [
        mark(Mark::Bold),
        mark(Mark::Italic),
        mark(Mark::Underline),
        mark(Mark::Strikethrough),
        mark(Mark::Code),
        InlineStyle {
            link: Some(Arc::from("https://example.com")),
            ..InlineStyle::default()
        },
        InlineStyle {
            colour: Colour::Red,
            highlight: Colour::Yellow,
            ..InlineStyle::default()
        },
    ];
    let words = TEXT.split(' ').scan(0, |start, word| {
        let range = *start..*start + word.len();
        *start = range.end + 1;
        Some(range)
    });
    Spans::from_spans(
        words
            .zip(styles)
            .map(|(range, style)| Span { range, style }),
    )
    .unwrap()
}

/// The description of the styles of block `block`, or `None` for plain text.
pub fn styles(block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .find(("block", block))
            .description()
            .map(str::to_owned)
    })
    .unwrap()
}

#[gpui_kit::test]
fn styled_text_shows_its_styles_through_typing_undo_and_a_copy(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let id = block_on(service.add("Styles", vec![TEXT.to_owned()])).unwrap();
    // The note gets its styles through the same save as the editor.
    let (_, document) = block_on(service.open(id)).unwrap();
    let block = document.blocks()[0].clone().with_spans(spans());
    let ids = vec![block.id()];
    block_on(service.save_changes(id, &Document::new(vec![block]), ids)).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });

    // Each word shows its style.
    let opened = STYLES.replacen("bolder", "bold", 1);
    assert_eq!(styles(0, window, cx).as_deref(), Some(opened.as_str()));

    // Text typed after the bold word is bold.
    click(("block", 0u32), window, cx);
    type_keys(&["cmd-left", "alt-right"], "er", window, cx);
    assert_eq!(styles(0, window, cx).as_deref(), Some(STYLES));

    // The removal of the bold word removes its style, and ⌘Z gives the word back in bold.
    cx.executor().advance_clock(Duration::from_secs(2));
    let selects_word = ["cmd-left"].into_iter().chain(["shift-right"; 6]);
    let keys: Vec<_> = selects_word.chain(["backspace"]).collect();
    let blocks = type_keys(&keys, "", window, cx);
    assert_eq!(blocks, [&TEXT["bold".len()..]]);
    let removed = STYLES.split_once("; ").unwrap().1;
    assert_eq!(styles(0, window, cx).as_deref(), Some(removed));
    let blocks = type_keys(&["cmd-z"], "", window, cx);
    assert_eq!(blocks, [TEXT.replacen("bold", "bolder", 1)]);
    assert_eq!(styles(0, window, cx).as_deref(), Some(STYLES));

    // The copy of the note has the same styles. The save comes before the copy.
    cx.executor().advance_clock(Duration::from_secs(1));
    menu_item(0, DUPLICATE, window, cx);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 1u32)).as_deref() == Some("Styles (1)")
    });
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Styles (1)")
            && window.try_find(("block", 0u32)).is_some()
    });
    assert_eq!(styles(0, window, cx).as_deref(), Some(STYLES));
}
