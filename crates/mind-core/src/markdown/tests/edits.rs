//! What: This file is responsible for the tests of `edit` on pages that a person wrote by hand.
//! Why: Markdown does not show the id of a block, the width of a picture, or the open state of a
//! toggle. An edit by an AI assistant must keep them, or a page loses them with no message.
//! How: each test makes a page, changes its Markdown as an AI assistant does, and looks at the
//! blocks of the new page.

use mind_editor::{
    Artifact, AssetId, Block, BlockId, BlockKind, Colour, Document, InlineStyle, Mark, Marks,
    Picture, Spans, Table,
};
use uuid::Uuid;

use super::super::{edit, write};

/// A new block with the plain text `text`.
fn block(text: &str, kind: BlockKind, depth: u8) -> Block {
    Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
}

/// An edit keeps the ids and the values that Markdown cannot hold, also when a block moves, changes
/// its depth, or gets another text.
#[test]
fn an_edit_keeps_what_markdown_cannot_hold() {
    let picture = Picture {
        asset: Some(AssetId::from_uuid(Uuid::from_u128(1))),
        width: 300,
        size: (600, 400),
    };
    let artifact = Artifact {
        page: true,
        internet: true,
        height: 90,
    };
    let table = Table {
        header_row: false,
        header_column: true,
        widths: [50; Table::COLUMNS],
    };
    let fill = Colour::Red;
    let old = Document::new(vec![
        block("Intro ", BlockKind::Paragraph, 0),
        block("Closed", BlockKind::Toggle { open: false }, 0),
        block("", BlockKind::Image(picture), 1),
        block("<p>", BlockKind::Artifact(artifact), 0),
        block("", BlockKind::Table(table), 0),
        block("", BlockKind::TableRow, 1),
        block("A", BlockKind::TableCell { fill }, 2),
        block("End", BlockKind::Paragraph, 0),
    ]);
    let markdown = write(old.blocks());
    // What the assistant replaces, each time the first place.
    let edited = |changes: &[(&str, &str)]| {
        let mut markdown = markdown.clone();
        for (from, to) in changes {
            assert!(markdown.contains(from), "no {from}");
            markdown = markdown.replacen(from, to, 1);
        }
        edit(&old, &markdown).unwrap()
    };
    let place = |block: &Block| old.blocks().iter().position(|it| it.id() == block.id());

    // Each block gets another text. Only the style of the first one changes, thus it keeps the
    // space at its end.
    let new = edited(&[
        ("Intro", "**Intro**"),
        ("Closed", "# Shut"),
        ("<p>", "<h1>"),
        ("| A |", "| B |"),
        ("End", "- End"),
    ]);
    let bold = InlineStyle {
        marks: Marks::default().with(Mark::Bold),
        ..InlineStyle::default()
    };
    let same_id = |at: usize, text: &str, kind| {
        Block::new(old.blocks()[at].id(), text.to_owned()).with_kind(kind, old.blocks()[at].depth())
    };
    let expected = vec![
        same_id(0, "Intro ", BlockKind::Paragraph).with_spans(Spans::whole(5, bold)),
        same_id(1, "Shut", BlockKind::ToggleHeading1 { open: false }),
        old.blocks()[2].clone(),
        same_id(3, "<h1>", BlockKind::Artifact(artifact)),
        old.blocks()[4].clone(),
        old.blocks()[5].clone(),
        same_id(6, "B", BlockKind::TableCell { fill }),
        same_id(7, "End", BlockKind::BulletItem),
    ];
    assert_eq!(new.blocks(), expected);

    // A new callout goes around all the blocks but the last, which moves to the top.
    let new = edited(&[
        ("Intro", "End\n\n<callout>\n\nNew\n\nIntro"),
        ("\n\nEnd\n", "\n\n</callout>\n"),
    ]);
    let places: Vec<Option<usize>> = new.blocks().iter().map(place).collect();
    let expected = [7, 9, 0, 1, 2, 3, 4, 5, 6].map(|at| Some(at).filter(|&at| at < 8));
    assert_eq!(places, expected);
    assert_eq!(new.blocks()[4].kind(), BlockKind::Image(picture));
    assert_eq!(new.blocks()[4].depth(), 2);

    // A page always has a block.
    let new = edit(&old, "").unwrap();
    assert_eq!(new.blocks().len(), 1);
    assert_eq!(new.blocks()[0].kind(), BlockKind::Paragraph);
    assert_eq!(new.blocks()[0].text(), "");
}

/// A page with a damaged structure gives no edit, and its Markdown still has each text.
#[test]
fn a_damaged_page_gives_no_edit() {
    let table = BlockKind::Table(Table::NEW);
    let short_row = vec![
        block("", table, 0),
        block("", BlockKind::TableRow, 1),
        block("one", BlockKind::CELL, 2),
        block("", BlockKind::TableRow, 1),
        block("two", BlockKind::CELL, 2),
        block("three", BlockKind::CELL, 2),
    ];
    let no_row = vec![block("", table, 0), block("one", BlockKind::Paragraph, 1)];
    let jump = vec![
        block("one", BlockKind::Paragraph, 0),
        block("two", BlockKind::Paragraph, 2),
    ];
    let line_in_tabs = vec![
        block("", BlockKind::Tabs { active: 0 }, 0),
        block("one", BlockKind::Paragraph, 1),
    ];
    for page in [short_row, no_row, jump, line_in_tabs] {
        let markdown = write(&page);
        for block in &page {
            assert!(markdown.contains(block.text()), "{markdown}");
        }
        assert_eq!(edit(&Document::new(page), &markdown), None, "{markdown}");
    }
}
