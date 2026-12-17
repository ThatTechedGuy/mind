//! What: This file is responsible for testing the style keys ⌘B, ⌘I, and ⌘U on selected text and on
//! the text typed next, with undo and the save.
//! Why: a style key must give the same result each time: it adds the mark, or it removes the
//! mark when all of the selected text has it. One ⌘Z must take back one key, also over many
//! blocks, and the database must keep the styles.
//! How: it opens a note of three blocks as the user does, selects text with the keys, and
//! presses the style keys. It reads the styles from the accessibility description of each row,
//! and then reads the saved spans from the database.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::{InlineStyle, Mark, Marks, Span, Spans};

use crate::{
    styles::styles,
    support::{TempFolder, click, open_app, type_keys, wait_until},
};

#[gpui_kit::test]
fn style_keys_toggle_marks_undo_as_one_and_save(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let texts = ["one two three", "four", "five"].map(str::to_owned);
    let id = block_on(service.add("Keys", texts.to_vec())).unwrap();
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
    let all_styles = |cx: &mut TestAppContext| -> Vec<Option<String>> {
        (0..3).map(|block| styles(block, window, cx)).collect()
    };

    // ⌘B makes the selected word bold, and ⌘B again makes it plain.
    click(("block", 0u32), window, cx);
    let select_one = ["cmd-left", "shift-right", "shift-right", "shift-right"];
    type_keys(&[&select_one[..], &["cmd-b"]].concat(), "", window, cx);
    assert_eq!(styles(0, window, cx).as_deref(), Some("one: bold"));
    type_keys(&["cmd-b"], "", window, cx);
    assert_eq!(styles(0, window, cx), None);

    // A selection that is half bold becomes all bold.
    type_keys(&["cmd-b"], "", window, cx);
    let mut select_two = vec!["cmd-left"];
    select_two.extend(["shift-right"; 7]);
    select_two.push("cmd-b");
    type_keys(&select_two, "", window, cx);
    assert_eq!(styles(0, window, cx).as_deref(), Some("one two: bold"));

    // ⌘I over three blocks changes all three, and one ⌘Z takes all of it back.
    cx.executor().advance_clock(Duration::from_secs(2));
    type_keys(&["cmd-a", "cmd-i"], "", window, cx);
    let italic = |text: &str| Some(format!("{text}: italic"));
    assert_eq!(
        all_styles(cx),
        [
            Some("one two: bold, italic;  three: italic".to_owned()),
            italic("four"),
            italic("five"),
        ]
    );
    type_keys(&["cmd-z"], "", window, cx);
    assert_eq!(
        all_styles(cx),
        [Some("one two: bold".to_owned()), None, None]
    );

    // Text typed after ⌘U with no selection is underlined.
    let blocks = type_keys(&["cmd-down", "cmd-u"], "!", window, cx);
    assert_eq!(blocks, ["one two three", "four", "five!"]);
    assert_eq!(styles(2, window, cx).as_deref(), Some("!: underline"));

    // After 1 s, the database has the styles.
    cx.executor().advance_clock(Duration::from_secs(1));
    let mark = |range, mark| Span {
        range,
        style: InlineStyle {
            marks: Marks::default().with(mark),
            ..InlineStyle::default()
        },
    };
    let expected = [
        Spans::from_spans([mark(0..7, Mark::Bold)]).unwrap(),
        Spans::default(),
        Spans::from_spans([mark(4..5, Mark::Underline)]).unwrap(),
    ];
    for _ in 0..1000 {
        let (_, document) = block_on(service.open(id)).unwrap();
        let saved: Vec<_> = document
            .blocks()
            .iter()
            .map(|b| b.spans().clone())
            .collect();
        if saved == expected {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the database does not have the styles");
}
