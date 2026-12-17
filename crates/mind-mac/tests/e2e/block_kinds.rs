//! What: This file is responsible for testing the kinds of blocks. The test checks that each block
//! shows the marker of its kind, that the caret goes past a divider, and that a copy of the note
//! keeps the kinds and the depths.
//! Why: a page of headings, lists, to-dos, and quotes must look the same each time that it
//! opens, and a copy must not turn its blocks into plain paragraphs.
//! How: it saves a note with each kind into a temporary database, opens it as the user does,
//! and reads the markers, their places, and the checkboxes. It types past the divider. Then it
//! duplicates the note from the menu of its row, opens the copy, and reads the database.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::{BlockKind, Document};

use crate::{
    row_menu::{DUPLICATE, menu_item},
    support::{TempFolder, click, label, open_app, type_keys, wait_until},
};

/// The blocks of the note: the text, the kind, and the depth of each.
const BLOCKS: [(&str, BlockKind, u8); 13] = [
    ("Heading one", BlockKind::Heading1, 0),
    ("Heading two", BlockKind::Heading2, 0),
    ("Heading three", BlockKind::Heading3, 0),
    ("Heading four", BlockKind::Heading4, 0),
    ("Bullet", BlockKind::BulletItem, 0),
    ("Nested bullet", BlockKind::BulletItem, 1),
    ("First step", BlockKind::NumberedItem, 0),
    ("Second step", BlockKind::NumberedItem, 0),
    ("Done", BlockKind::Todo { checked: true }, 0),
    ("Open", BlockKind::Todo { checked: false }, 0),
    ("Quoted", BlockKind::Quote, 0),
    ("", BlockKind::Divider, 0),
    ("After the line", BlockKind::Paragraph, 0),
];

/// The label of the marker of each block: the bullet, the number, the checkbox state, the
/// line of a quote, or `None` for no marker.
const MARKERS: [Option<&str>; 13] = [
    None,
    None,
    None,
    None,
    Some("•"),
    Some("◦"),
    Some("1."),
    Some("2."),
    Some("checked"),
    Some("unchecked"),
    Some("quote"),
    None,
    None,
];

/// Returns the marker of each block of the open note, as `MARKERS` names them.
fn markers(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Option<String>> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0..BLOCKS.len() as u32)
            .map(|block| {
                let marker = window.try_find(("block-marker", block))?;
                Some(match marker.checked() {
                    Some(true) => "checked".to_owned(),
                    Some(false) => "unchecked".to_owned(),
                    None => marker.label()?.to_owned(),
                })
            })
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn each_kind_shows_its_marker_and_a_copy_keeps_the_kinds(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let texts = BLOCKS.map(|(text, _, _)| text.to_owned()).to_vec();
    let id = block_on(service.add("Kinds", texts)).unwrap();
    // The note gets its kinds through the same save as the editor.
    let (_, document) = block_on(service.open(id)).unwrap();
    let blocks: Vec<_> = document
        .blocks()
        .iter()
        .zip(BLOCKS)
        .map(|(block, (_, kind, depth))| block.clone().with_kind(kind, depth))
        .collect();
    let ids = blocks.iter().map(|block| block.id()).collect();
    block_on(service.save_changes(id, &Document::new(blocks), ids)).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 12u32)).is_some()
    });

    // Each block shows the marker of its kind. The numbers count the numbered items.
    let expected: Vec<_> = MARKERS.map(|marker| marker.map(str::to_owned)).to_vec();
    assert_eq!(markers(window, cx), expected);
    cx.update_window(window, |_, window, _| {
        // The nested bullet is one indent, 24 px, to the right of the bullet before it.
        let x = |block: u32| window.find(("block-marker", block)).bounds().origin.x;
        assert_eq!(x(5) - x(4), gpui_kit::px(24.));
        // A heading 1 is taller than a paragraph: its line is 39 px, not 24 px.
        let height = |block: u32| window.find(("block", block)).bounds().size.height;
        assert!(height(0) > height(12) + gpui_kit::px(10.));
    })
    .unwrap();

    // → at the end of the quote goes past the divider, into the paragraph after it.
    click(("block", 10u32), window, cx);
    type_keys(&["cmd-right", "right"], "X", window, cx);
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("block", 11u32)).as_deref(), Some(""));
        assert_eq!(
            label(window, ("block", 12u32)).as_deref(),
            Some("XAfter the line")
        );
    })
    .unwrap();
    // ← at the start of the paragraph goes back past the divider, to the end of the quote.
    type_keys(&["cmd-left", "left"], "Y", window, cx);
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("block", 10u32)).as_deref(), Some("QuotedY"));
    })
    .unwrap();

    // The copy shows the same markers.
    menu_item(0, DUPLICATE, window, cx);
    wait_until(window, cx, |window| {
        label(window, ("page-row", 1u32)).as_deref() == Some("Kinds (1)")
    });
    click(("page-row", 1u32), window, cx);
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some("Kinds (1)")
            && window.try_find(("block", 12u32)).is_some()
    });
    assert_eq!(markers(window, cx), expected);

    // The database has the same kinds and depths in the copy, in the same order.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let pages = block_on(service.list()).unwrap();
    let (_, copy) = block_on(service.open(pages[1].id())).unwrap();
    let kinds: Vec<_> = copy
        .blocks()
        .iter()
        .map(|block| (block.kind(), block.depth()))
        .collect();
    let want: Vec<_> = BLOCKS.map(|(_, kind, depth)| (kind, depth)).to_vec();
    assert_eq!(kinds, want);
}
