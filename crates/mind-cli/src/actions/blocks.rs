//! What: This file is responsible for the actions on the blocks of a page: list, read, add, edit, move, and
//! remove.
//! Why: in a long page, an assistant can work on one block and does not need the Markdown of all of it.
//! How: a block goes with its children, as in the app. An action takes the branch out of the list of the
//! blocks or puts one into it, and `texts::save` saves the page. A place that a kind does not allow, such as
//! a paragraph between two rows of a table, is an error.

use std::ops::Range;

use mind_core::{PageId, markdown};
use mind_editor::{Block, BlockId, Document, merge};
use serde_json::{Value, json};

use super::{
    args::Args,
    pages::{LIMIT, range},
    question::{quoted, text_change},
    text::MARKDOWN,
    texts::{edited, open, save},
};
use crate::mind::{Failure, Mind, Result, title};

/// The place of the block `id` with its children.
fn branch(text: &Document, id: BlockId) -> Result<Range<usize>> {
    let at = text.index_of(id);
    let at = at.ok_or_else(|| Failure::new("the page has no block with this id"))?;
    Ok(at..text.children_end(at))
}

/// `blocks` with the first one at the depth `depth`, and the others as deep below it as they are now.
fn at_depth(blocks: Vec<Block>, depth: u8) -> Result<Vec<Block>> {
    let first = blocks.first().map_or(0, Block::depth);
    let blocks = blocks.into_iter().map(|block| {
        let (kind, below) = (block.kind(), block.depth() - first);
        let depth = depth.checked_add(below);
        depth.map(|depth| block.with_kind(kind, depth))
    });
    let blocks: Option<Vec<Block>> = blocks.collect();
    blocks.ok_or_else(|| Failure::new("the block is too deep there"))
}

/// Whether each block of `text` is at a place that its parent allows. A paragraph cannot be between two rows of a
/// table, and a row cannot be outside of one.
fn is_whole(text: &Document) -> bool {
    // A merge repairs the places, and here it has no other change. `edit` finds the rows with too many cells.
    merge(text, text, text) == *text && markdown::edit(text, "").is_some()
}

/// Puts `new` into `blocks` at the place that the arguments tell: before a block, after it, or as its last
/// child. With no place, it goes to the end of the page. Also returns the place for a question, such as
/// "before “a” in".
fn put(args: &Args, mut blocks: Vec<Block>, new: Vec<Block>) -> Result<(Document, String)> {
    let place = |name: &str| args.block(name);
    let text = Document::new(blocks.clone());
    let depth = |at: &Range<usize>| text.blocks()[at.start].depth();
    let near = |word: &str, at: &Range<usize>| {
        format!(
            "{word} {} in",
            quoted(markdown::write(&text.blocks()[at.clone()]))
        )
    };
    let (at, depth, place) = match (place("before")?, place("after")?, place("inside")?) {
        (None, None, None) => (blocks.len(), 0, "to the end of".to_owned()),
        (Some(next), None, None) => {
            let next = branch(&text, next)?;
            (next.start, depth(&next), near("before", &next))
        }
        (None, Some(last), None) => {
            let last = branch(&text, last)?;
            (last.end, depth(&last), near("after", &last))
        }
        (None, None, Some(parent)) => {
            let parent = branch(&text, parent)?;
            (
                parent.end,
                depth(&parent).saturating_add(1),
                near("into", &parent),
            )
        }
        _ => {
            return Err(Failure::new(
                "give only one of “before”, “after”, and “inside”",
            ));
        }
    };
    blocks.splice(at..at, at_depth(new, depth)?);
    let new = Document::new(blocks);
    match is_whole(&new) {
        true => Ok((new, place)),
        false => Err(Failure::new("a block of this kind cannot go there")),
    }
}

pub fn list(mind: &Mind, args: &Args) -> Result<Value> {
    let (_, text) = open(mind, args.need_page("page")?)?;
    let count = text.blocks().len();
    let blocks = text.blocks()[range(args, count, LIMIT)]
        .iter()
        .map(|block| {
            json!({
                "id": block.id().uuid().to_string(),
                "kind": block.kind().name(),
                "depth": block.depth(),
                "text": block.text(),
            })
        });
    Ok(json!({ "total": count, "blocks": blocks.collect::<Vec<_>>() }))
}

pub fn read(mind: &Mind, args: &Args) -> Result<Value> {
    let (_, text) = open(mind, args.need_page("page")?)?;
    let branch = branch(&text, block_id(args)?)?;
    Ok(json!({ MARKDOWN: markdown::write(&text.blocks()[branch]) }))
}

/// The argument `block`, which the table says is there.
fn block_id(args: &Args) -> Result<BlockId> {
    Ok(args.block("block")?.expect("`Args::new` checks it"))
}

/// The answer of an action that gives the blocks `ids` to the page `page`.
fn saved(
    mind: &Mind,
    page: PageId,
    summary: &str,
    lost: &str,
    (old, new): (Document, Document),
    ids: Vec<String>,
) -> Result<Value> {
    let mut answer = save(mind, page, summary, lost, old, new)?;
    answer["blocks"] = ids.into();
    Ok(answer)
}

/// The ids of the blocks of `blocks` with no parent in it.
fn tops(blocks: &[Block]) -> Vec<String> {
    let first = blocks.first().map_or(0, Block::depth);
    let tops = blocks.iter().filter(|block| block.depth() == first);
    tops.map(|block| block.id().uuid().to_string()).collect()
}

pub fn add(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, old) = open(mind, args.need_page("page")?)?;
    let new = markdown::read(args.need("text"));
    if new.is_empty() {
        return Err(Failure::new("“text” has no block"));
    }
    let ids = tops(&new);
    let (text, place) = put(args, old.blocks().to_vec(), new)?;
    let name = quoted(title(&page));
    let summary = format!("Add {} {place} {name}", quoted(args.need("text")));
    saved(mind, page.id(), &summary, "", (old, text), ids)
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, old) = open(mind, args.need_page("page")?)?;
    let branch = branch(&old, block_id(args)?)?;
    let mut blocks = old.blocks().to_vec();
    let depth = blocks[branch.start].depth();
    let part = Document::new(at_depth(blocks[branch.clone()].to_vec(), 0)?);
    let new = edited(&part, args.need("text"))?.blocks().to_vec();
    let ids = tops(&new);
    let was = markdown::write(part.blocks());
    let change = text_change(&was, &markdown::write(&new));
    blocks.splice(branch, at_depth(new, depth)?);
    let new = Document::new(blocks);
    // The new kind of the block can be wrong for its parent, such as a paragraph for a row of a table.
    if !is_whole(&new) {
        return Err(Failure::new("a block of this kind cannot go there"));
    }
    let name = quoted(title(&page));
    let summary = format!("{change} in {name}");
    saved(mind, page.id(), &summary, &was, (old, new), ids)
}

pub fn move_to(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, old) = open(mind, args.need_page("page")?)?;
    let branch = branch(&old, block_id(args)?)?;
    let mut blocks = old.blocks().to_vec();
    let moved: Vec<Block> = blocks.drain(branch).collect();
    let (ids, was) = (tops(&moved), quoted(markdown::write(&moved)));
    // A place next to a block that moves also is not there now.
    let (new, place) = put(args, blocks, moved)?;
    let summary = format!("Move {was} {place} {}", quoted(title(&page)));
    saved(mind, page.id(), &summary, "", (old, new), ids)
}

pub fn remove(mind: &Mind, args: &Args) -> Result<Value> {
    let (page, old) = open(mind, args.need_page("page")?)?;
    let branch = branch(&old, block_id(args)?)?;
    let mut blocks = old.blocks().to_vec();
    let gone: Vec<Block> = blocks.drain(branch).collect();
    if blocks.is_empty() {
        // Each page has at least one paragraph.
        blocks.push(Block::new(BlockId::new(), String::new()));
    }
    let new = Document::new(blocks);
    // Such as the only cell of a row of a table.
    if !is_whole(&new) {
        return Err(Failure::new(
            "this block is a part of its parent. Edit the parent",
        ));
    }
    let was = markdown::write(&gone);
    let summary = format!("Remove {} from {}", quoted(&was), quoted(title(&page)));
    save(mind, page.id(), &summary, &was, old, new)
}
