//! What: This file is responsible for the change of a note from its new Markdown. It finds which
//! block of the old note each block of the new Markdown is.
//! Why: Markdown has no ids, no width of a picture, and no open state of a toggle. A new note from
//! the Markdown alone would lose them, and a sync would see each block as new.
//! How: the reader reads the Markdown of the old note (the shadow) and the new Markdown. Block i of
//! the shadow stands for block i of the old note. First the equal blocks at the start and at the
//! end match, then the other equal blocks, and then those that are equal but at another depth. A
//! map from each block to its places makes this fast on a long page. A new block that is still
//! alone takes the id of the old block after the last match, when no other block has it. The rows and
//! the cells of a table match by their place in it: see `tables`.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use mind_editor::{Block, BlockId, BlockKind, Document, Span, Spans};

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
fn places(shadow: &[Draft], new: &[Draft]) -> Vec<Option<usize>> {
    let equal = |(a, b): &(&Draft, &Draft)| a == b;
    let start = shadow.iter().zip(new).take_while(equal).count();
    let rest = shadow[start..].iter().rev().zip(new[start..].iter().rev());
    let end = rest.take_while(equal).count();
    let middle = start..new.len() - end;
    let mut places: Vec<Option<usize>> = (0..new.len())
        .map(|at| match middle.contains(&at) {
            true => None,
            false if at < start => Some(at),
            false => Some(at + shadow.len() - new.len()),
        })
        .collect();
    let mut free = vec![false; shadow.len()];
    free[start..shadow.len() - end].fill(true);
    match_equal(
        shadow,
        new,
        &mut places,
        &mut free,
        middle.clone(),
        |draft| (Some(draft.depth), draft.kind, &draft.text, &draft.spans),
    );
    match_equal(
        shadow,
        new,
        &mut places,
        &mut free,
        middle.clone(),
        |draft| (None, draft.kind, &draft.text, &draft.spans),
    );
    let mut next = middle.start;
    for at in middle {
        if places[at].is_none() && free.get(next) == Some(&true) {
            free[next] = false;
            places[at] = Some(next);
        }
        next = places[at].map_or(next, |place| place + 1);
    }
    places
}

/// What must be equal in two blocks that match: the depth, when it counts, the kind, the text, and
/// the styles.
type Key<'a> = (Option<u8>, BlockKind, &'a String, &'a Spans);

/// Gives each block of `middle` that has no place the place of a free block with the same `key`:
/// the next one after the last match, or else the first one.
fn match_equal<'a>(
    shadow: &'a [Draft],
    new: &'a [Draft],
    places: &mut [Option<usize>],
    free: &mut [bool],
    middle: Range<usize>,
    key: impl Fn(&'a Draft) -> Key<'a>,
) {
    let mut waiting: HashMap<Key, BTreeSet<usize>> = HashMap::new();
    for (at, draft) in shadow.iter().enumerate().filter(|(at, _)| free[*at]) {
        waiting.entry(key(draft)).or_default().insert(at);
    }
    // The blocks before `middle` are at the same place in both lists.
    let mut next = middle.start;
    for at in middle {
        if places[at].is_none()
            && let Some(equal) = waiting.get_mut(&key(&new[at]))
            && let Some(&found) = equal.range(next..).next().or(equal.first())
        {
            equal.remove(&found);
            free[found] = false;
            places[at] = Some(found);
        }
        next = places[at].map_or(next, |place| place + 1);
    }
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
