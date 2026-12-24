//! What: This file is responsible for the Markdown of a note. It turns the blocks of a note into
//! Markdown, turns Markdown into blocks, and gives a note the changes that somebody made in its
//! Markdown.
//! Why: an AI assistant reads and writes Markdown. It must be able to change one line of a note,
//! and the other blocks must keep their ids, their styles, and all their values.
//! How: `write` and `read` use one form, "Mind Markdown": CommonMark, the tables, the to-dos, and
//! the strikethrough of GitHub, and a few tags for the kinds that Markdown does not have. A tag
//! such as `<callout>` is alone on its line, with blank lines around it. `edit` reads the
//! Markdown of the old note and the new Markdown in the same way, and compares the two lists of
//! blocks. A block that is the same in both comes from the old note, thus a value that Markdown
//! cannot hold never goes away. `text` has the one form of a text that both sides use, and
//! `language` has the words of the languages of code.

mod edit;
mod language;
mod pairs;
mod read;
mod tables;
#[cfg(test)]
mod tests;
mod text;
mod write;

use mind_editor::{Block, BlockId, Document};

/// The Markdown of `blocks`, which are whole branches: each block with all its children. The
/// depths count from the first block. The Markdown of the first branches of a page is the start of the
/// Markdown of the page.
pub fn write(blocks: &[Block]) -> String {
    write::write(blocks)
}

/// The blocks of `markdown`, with new ids, from depth 0. A text with no block gives no blocks. A
/// picture has the size (0, 0), because Markdown does not have it: the caller fills it in.
pub fn read(markdown: &str) -> Vec<Block> {
    let drafts = read::read(markdown);
    let block = |draft: read::Draft| {
        Block::new(BlockId::new(), draft.text)
            .with_spans(draft.spans)
            .with_kind(draft.kind, draft.depth)
    };
    drafts.into_iter().map(block).collect()
}

/// The document `old` after its Markdown became `markdown`. A block that did not change stays
/// exactly as it is. A block that changed keeps its id, and the values that Markdown cannot hold.
/// `None` when `old` has a damaged structure, such as a table with rows of different lengths,
/// because then its Markdown does not show each block at its place.
pub fn edit(old: &Document, markdown: &str) -> Option<Document> {
    edit::edit(old, markdown)
}
