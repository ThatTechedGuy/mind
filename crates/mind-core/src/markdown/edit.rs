//! What: This file is responsible for the change of a note from its new Markdown. It finds which
//! block of the old note each block of the new Markdown is.
//! Why: Markdown has no ids, no width of a picture, and no open state of a toggle. A new note from
//! the Markdown alone would lose them, and a sync would see each block as new.
//! How: the reader reads the Markdown of the old note (the shadow) and the new Markdown. Block i of
//! the shadow stands for block i of the old note. A table with its rows and cells is one unit. First the
//! equal units match, and then those that are equal but at another depth. A changed unit is the old one at its
//! place between two that match: see `pairs`. `tables` finds the cells of a changed table.

use mind_editor::{Block, BlockId, BlockKind, Document, Span, Spans};

use super::pairs::Pairs;
use super::read::{Draft, read};
use super::tables::match_table;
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
    let places = places(&shadow, &new);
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

/// The blocks of `drafts`, with each table as one unit, and the place of the first block of each unit.
fn units(drafts: &[Draft]) -> (Vec<&[Draft]>, Vec<usize>) {
    let is_part = |draft: &Draft| draft.kind == BlockKind::TableRow || draft.kind.is_cell();
    let units: Vec<_> = drafts.chunk_by(|_, next| is_part(next)).collect();
    let starts = units.iter().scan(0, |next, unit| {
        let start = *next;
        *next += unit.len();
        Some(start)
    });
    let starts = starts.collect();
    (units, starts)
}

/// The index of the block of `shadow` that each block of `new` is, or `None` for a new block.
fn places<'a>(shadow: &'a [Draft], new: &'a [Draft]) -> Vec<Option<usize>> {
    let ((old_units, old_starts), (new_units, new_starts)) = (units(shadow), units(new));
    let mut pairs = Pairs::new(old_units.len(), new_units.len());
    for with_depth in [true, false] {
        let key = |draft: &'a Draft| {
            let depth = with_depth.then_some(draft.depth);
            (depth, draft.kind, &draft.text, &draft.spans)
        };
        let keys = |units: &[&'a [Draft]]| -> Vec<Vec<_>> {
            let units = units.iter();
            units.map(|unit| unit.iter().map(key).collect()).collect()
        };
        pairs.equal(&keys(&old_units), &keys(&new_units));
    }
    pairs.between(usize::MAX);
    let mut places = vec![None; new.len()];
    for (at, old) in pairs.of_new.into_iter().enumerate() {
        let Some(old) = old else { continue };
        let (old, new) = (
            (old_units[old], old_starts[old]),
            (new_units[at], new_starts[at]),
        );
        places[new.1] = Some(old.1);
        if new.0[0].kind.table().is_some() {
            match_table(old, new, &mut places);
        }
    }
    places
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
