//! What: This file is responsible for the change of a note from its new Markdown. It finds which
//! block of the old note each block of the new Markdown is.
//! Why: Markdown has no ids, no width of a picture, and no open state of a toggle. A new note from
//! the Markdown alone would lose them, and a sync would see each block as new.
//! How: the reader reads the Markdown of the old note (the shadow) and the new Markdown. Block i of
//! the shadow stands for block i of the old note. First the equal blocks match, and then those that
//! are equal but at another depth: see `pairs`. A new block that is still
//! alone takes the id of the old block after the last match, when no other block has it. The rows and
//! the cells of a table match by their place in it: see `tables`.

use mind_editor::{Block, BlockId, BlockKind, Document, Span, Spans};

use super::pairs::Pairs;
use super::read::{Draft, read};
use super::tables::match_tables;
use super::text::is_space;
use super::write::write;

/// The document `old` after its Markdown became `markdown`, or `None` for a damaged structure.
pub(super) fn edit(old: &Document, markdown: &str) -> Option<Document> {
    let blocks = old.blocks();
    let shadow = read(&write(blocks));
    let same_place = |(shadow, block): (&Draft, &Block)| shadow.depth == block.depth();
    if shadow.len() != blocks.len() || !shadow.iter().zip(blocks).all(same_place) {
        return None;
    }
    let mut new = read(markdown);
    if new.is_empty() {
        new.push(Draft::default());
    }
    let mut places = places(&shadow, &new);
    match_tables(&shadow, &new, &mut places);
    let block = |(draft, place): (Draft, Option<usize>)| match place {
        Some(at) => change(&blocks[at], &shadow[at], draft),
        None => Block::new(BlockId::new(), draft.text)
            .with_spans(draft.spans)
            .with_kind(draft.kind, draft.depth),
    };
    Some(Document::new(
        new.into_iter().zip(places).map(block).collect(),
    ))
}

/// The index of the block of `shadow` that each block of `new` is, or `None` for a new block.
fn places<'a>(shadow: &'a [Draft], new: &'a [Draft]) -> Vec<Option<usize>> {
    let mut places = Pairs::new(shadow.len(), new.len());
    for with_depth in [true, false] {
        let key = |draft: &'a Draft| {
            let depth = with_depth.then_some(draft.depth);
            Some((depth, draft.kind, &draft.text, &draft.spans))
        };
        let keys = |drafts: &'a [Draft]| drafts.iter().map(key).collect::<Vec<_>>();
        places.equal(&keys(shadow), &keys(new));
    }
    places.next();
    places.of_new
}

/// The block `old`, which Markdown shows as `shadow`, after its Markdown became `new`.
fn change(old: &Block, shadow: &Draft, new: Draft) -> Block {
    let kind = match shadow.kind == new.kind {
        true => old.kind(),
        false => keep_values(new.kind, old.kind()),
    };
    let same = (&shadow.text, &shadow.spans) == (&new.text, &new.spans);
    let keeps_text = kind.has_text() && !kind.is_code();
    if same && (kind == old.kind() || keeps_text) {
        return old.clone().with_kind(kind, new.depth);
    }
    let end = |c| c == '\n' || is_space(c);
    let trimmed = old.text().trim_start_matches(end);
    // Only the styles changed, thus the spaces at the ends stay.
    let (text, spans) = match keeps_text && trimmed.trim_end_matches(end) == new.text {
        true => {
            let start = old.text().len() - trimmed.len();
            let moved = new.spans.iter().map(|span| Span {
                range: span.range.start + start..span.range.end + start,
                style: span.style.clone(),
            });
            let spans = Spans::from_spans(moved).unwrap_or_default();
            (old.text().to_owned(), spans)
        }
        false => (new.text, new.spans),
    };
    Block::new(old.id(), text)
        .with_spans(spans)
        .with_kind(kind, new.depth)
}

/// The kind `new` with the values of `old` that Markdown cannot hold.
fn keep_values(new: BlockKind, old: BlockKind) -> BlockKind {
    match (new, old) {
        (BlockKind::Image(picture), BlockKind::Image(before)) if picture.asset == before.asset => {
            old
        }
        (BlockKind::Artifact(_), BlockKind::Artifact(_))
        | (BlockKind::Table(_), BlockKind::Table(_))
        | (BlockKind::TableCell { .. }, BlockKind::TableCell { .. })
        | (BlockKind::Tabs { .. }, BlockKind::Tabs { .. }) => old,
        _ => old.open().map_or(new, |open| new.with_open(open)),
    }
}
