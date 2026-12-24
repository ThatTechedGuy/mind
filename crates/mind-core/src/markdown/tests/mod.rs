//! What: This file is responsible for the tests with random notes and random Markdown.
//! Why: an edit by an AI assistant must never change or lose a block that it did not touch, and no
//! Markdown can stop the app or lose words.
//! How: `random` makes the notes. Each test names the seed of a page that fails, thus the same page
//! comes back in the next run. `cases` has the Markdown that an AI assistant writes, and `edits`
//! has edits of one page.

mod cases;
mod edits;
mod random;
mod tables;

use std::collections::HashSet;

use mind_editor::{Block, BlockId, BlockKind, Document, InlineStyle, Spans};

use super::text::Styled;
use super::{edit, read, write};
use random::Random;

/// The text and the styles of `block` as Markdown can hold them: only spaces go away.
fn normal(block: &Block) -> (String, Spans) {
    if block.kind().is_code() {
        let text = block.text().replace("\r\n", "\n").replace('\r', "\n");
        return (text, Spans::default());
    }
    let mut styled = Styled::default();
    let mut end = 0;
    for span in block.spans().iter() {
        styled.push(
            &block.text()[end..span.range.start],
            &InlineStyle::default(),
        );
        styled.push(&block.text()[span.range.clone()], &span.style);
        end = span.range.end;
    }
    styled.push(&block.text()[end..], &InlineStyle::default());
    let (text, spans) = styled.finish();
    let letters = |text: &str| text.split_whitespace().collect::<String>();
    assert_eq!(letters(&text), letters(block.text()));
    (text, spans)
}

/// An edit that changes nothing gives the same page, and the Markdown of the page stays the same
/// when Mind reads it and writes it again. An edit of one text changes only that text: the block
/// keeps its id and all the values of its kind, and the other blocks stay exactly the same.
#[test]
fn an_edit_changes_only_the_text_that_changed() {
    for seed in 0..4_000 {
        let mut random = Random(seed);
        let page = random.page();
        let old = Document::new(page.clone());
        let markdown = write(&page);
        assert_eq!(
            edit(&old, &markdown).as_ref(),
            Some(&old),
            "{seed}\n{markdown}"
        );
        assert_eq!(write(&read(&markdown)), markdown, "{seed}");

        // A part of the page from its start has the start of the Markdown.
        let end =
            (0..=page.len()).filter(|&at| page.get(at).is_none_or(|block| block.depth() == 0));
        let ends: Vec<usize> = end.collect();
        let start = write(&page[..ends[random.below(ends.len())]]);
        assert!(markdown.starts_with(&start), "{seed}\n{markdown}\n{start}");

        // The depths count from the first block, thus a branch alone has the same Markdown.
        let at = random.below(page.len());
        let branch = &page[at..old.children_end(at)];
        let top = branch[0].depth();
        let moved = branch.iter().cloned().map(|block| {
            let (kind, depth) = (block.kind(), block.depth() - top);
            block.with_kind(kind, depth)
        });
        assert_eq!(write(branch), write(&moved.collect::<Vec<_>>()), "{seed}");

        let at = random.below(page.len());
        let kind = page[at].kind();
        if !kind.has_text() && kind.artifact().is_none() {
            continue;
        }
        let typed = random.block(kind, page[at].depth());
        let mut copy = page.clone();
        copy[at] = typed.clone();
        let markdown = write(&copy);
        let new = edit(&old, &markdown).unwrap();
        let changed = &new.blocks()[at];
        assert_eq!(normal(changed), normal(&typed), "{seed}\n{markdown}");
        // When only spaces changed, the old text stays with its spaces.
        if normal(&page[at]).0 != normal(&typed).0 {
            assert_eq!(changed.text(), normal(&typed).0, "{seed}\n{markdown}");
        }
        copy[at] = Block::new(page[at].id(), changed.text().to_owned())
            .with_spans(changed.spans().clone())
            .with_kind(kind, page[at].depth());
        assert_eq!(new.blocks(), copy, "{seed}, block {at}\n{markdown}");
    }
}

/// After random moves, copies, and removals of branches, and with new blocks, the page has the
/// blocks of the new Markdown. No id is there twice, and the structure is valid.
#[test]
fn an_edit_of_the_structure_gives_the_blocks_of_the_new_markdown() {
    for seed in 0..3_000 {
        let mut random = Random(seed);
        let old = Document::new(random.page());
        let mut copy = old.blocks().to_vec();
        for _ in 0..1 + random.below(4) {
            let roots: Vec<usize> = (0..copy.len())
                .filter(|&at| copy[at].depth() == 0)
                .collect();
            let start = random.one(&roots);
            let end = Document::new(copy.clone()).children_end(start);
            let moved: Vec<Block> = match random.below(3) {
                0 => copy.drain(start..end).collect(),
                1 => copy[start..end].to_vec(),
                _ => {
                    let mut new = Vec::new();
                    random.branch(&mut new, 0);
                    new
                }
            };
            let to = roots.into_iter().rfind(|&at| at < start).unwrap_or(0);
            if random.below(4) > 0 || copy.is_empty() {
                copy.splice(to..to, moved);
            }
        }
        let markdown = write(&copy);
        let new = edit(&old, &markdown).unwrap();
        assert_eq!(write(new.blocks()), markdown, "{seed}");
        let ids: HashSet<BlockId> = new.blocks().iter().map(Block::id).collect();
        assert_eq!(ids.len(), copy.len(), "{seed}");
        check_structure(new.blocks(), &markdown);
    }
}

/// Checks that no block is more than one level deeper than the block before it, that each tab is in
/// a tabs block, and that a table has only rows of one length with cells.
fn check_structure(blocks: &[Block], markdown: &str) {
    let mut parents: Vec<BlockKind> = Vec::new();
    let mut cells: Vec<usize> = Vec::new();
    for block in blocks {
        let depth = usize::from(block.depth());
        assert!(depth <= parents.len(), "a jump of the depth in\n{markdown}");
        parents.truncate(depth);
        let valid = match (parents.last(), block.kind()) {
            (Some(BlockKind::Table(_)), kind) => kind == BlockKind::TableRow,
            (Some(BlockKind::TableRow), kind) => kind.is_cell(),
            (Some(BlockKind::TableCell { .. }), _) => false,
            (Some(BlockKind::Tabs { .. }), kind) => kind == BlockKind::Tab,
            (_, BlockKind::TableRow | BlockKind::TableCell { .. } | BlockKind::Tab) => false,
            _ => true,
        };
        assert!(valid, "{:?} at a wrong place in\n{markdown}", block.kind());
        match block.kind() {
            BlockKind::Table(_) => cells.clear(),
            BlockKind::TableRow => cells.push(0),
            BlockKind::TableCell { .. } => *cells.last_mut().unwrap() += 1,
            _ => {}
        }
        assert!(
            cells.iter().rev().skip(1).all(|row| *row == cells[0]),
            "{markdown}"
        );
        parents.push(block.kind());
    }
}

/// Random Markdown never stops the reader, and each word of it is in the text of a block or in the
/// address of a link. The Markdown of the blocks gives the same blocks again.
#[test]
fn random_markdown_keeps_its_words() {
    const SIGNS: [&str; 74] = [
        "\n",
        "\n",
        "\n",
        "\n\n",
        "\n\n",
        " ",
        " ",
        "  ",
        "    ",
        "\t",
        "# ",
        "- ",
        "* ",
        "+ ",
        "1. ",
        "7) ",
        "> ",
        ">",
        "- [ ] ",
        "- [x] ",
        "---",
        "===",
        "***",
        "**",
        "*",
        "_",
        "__",
        "~~",
        "~",
        "`",
        "``",
        "```",
        "\n```\n",
        "~~~\n",
        "|",
        " | ",
        "\n|---|---|\n",
        "\n|-|\n",
        "[",
        "]",
        "](",
        ")",
        "(",
        "![",
        "<",
        ">",
        "&",
        "\\",
        "\\\n",
        ":",
        "]: ",
        "\"",
        "'",
        "!",
        "<br>",
        "<u>",
        "</u>",
        "<b>",
        "</b>",
        "<code>",
        "</code>",
        "<!--",
        "-->",
        "<div>",
        "<callout>",
        "</callout>",
        "<toggle>",
        "</toggle>",
        "<tabs>",
        "</tabs>",
        "<tab>",
        "</tab>",
        "<inside>",
        "</inside>",
    ];
    for seed in 0..20_000 {
        let mut random = Random(seed);
        let mut markdown = String::new();
        let mut words = Vec::new();
        for at in 0..random.below(40) {
            match random.below(3) {
                0 => {
                    let word = format!("w{at}x");
                    markdown.push_str(&word);
                    // Mind has no place for the words after a fence, such as a file name.
                    let line = markdown.lines().last().unwrap();
                    if !line.contains("```") && !line.contains("~~~") {
                        words.push(word);
                    }
                }
                _ => markdown.push_str(random.one(&SIGNS)),
            }
        }
        let blocks = read(&markdown);
        check_structure(&blocks, &markdown);
        let mut found = String::new();
        for block in &blocks {
            found.push_str(block.text());
            for span in block.spans().iter() {
                found.push_str(span.style.link.as_deref().unwrap_or_default());
            }
        }
        for word in words {
            assert!(
                found.contains(&word),
                "{seed}: no {word} of\n{markdown}\nin {blocks:#?}"
            );
        }
        let again = write(&blocks);
        assert_eq!(write(&read(&again)), again, "{seed}\n{markdown}");

        // The same Markdown can take the place of all the text of a page.
        let new = edit(&Document::new(random.page()), &markdown).unwrap();
        check_structure(new.blocks(), &markdown);
        if !blocks.is_empty() {
            assert_eq!(write(new.blocks()), again, "{seed}\n{markdown}");
        }
    }
}
