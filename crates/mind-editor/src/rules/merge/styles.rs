//! What: This file is responsible for the merge of the styles when both sides changed one block.
//! Why: the user can make a word bold while an assistant writes in the same block. The bold must stay
//! on its word, and the new text must stay also.
//! How: some parts of the old text are in both sides. `share` gives each of these parts the same styles
//! in both. Then `merge` can take the text from each side, and it always has the styles of both.

use std::{mem, ops::Range};

use super::difference;
use crate::{Block, Span, Spans};

/// `mine` and `theirs`, each with the new styles of both in the parts of the text of `base` that both
/// have. When both changed the style of a character, the style of `mine` stays.
pub(super) fn share(base: &Block, mine: &Block, theirs: &Block) -> [Block; 2] {
    let changes = [mine, theirs].map(|side| difference(base.text(), side.text()));
    let [(first, _), (second, _)] = match changes[0].0.start <= changes[1].0.start {
        true => [&changes[0], &changes[1]],
        false => [&changes[1], &changes[0]],
    };
    let parts = [
        0..first.start,
        first.end..second.start,
        first.end.max(second.end)..base.text().len(),
    ];
    let mut spans = [mine.spans().clone(), theirs.spans().clone()];
    for part in parts.into_iter().filter(|part| part.start < part.end) {
        // The place of the part in each side.
        let places = changes
            .each_ref()
            .map(|(old, new)| match part.end <= old.start {
                true => part.clone(),
                false => part.start - old.end + new.end..part.end - old.end + new.end,
            });
        let both = merge_spans(
            &base.spans().slice(part.clone()),
            &mine.spans().slice(places[0].clone()),
            &theirs.spans().slice(places[1].clone()),
            part.len(),
        );
        for (spans, place) in spans.iter_mut().zip(places) {
            spans.remove(place.clone());
            spans.insert(place.start, place.len(), &both);
        }
    }
    let [my_spans, their_spans] = spans;
    [
        mine.clone().with_spans(my_spans),
        theirs.clone().with_spans(their_spans),
    ]
}

/// The styles of both sides for `len` bytes of one text.
fn merge_spans(base: &Spans, mine: &Spans, theirs: &Spans, len: usize) -> Spans {
    let all = [base, mine, theirs];
    let ends = all.iter().flat_map(|spans| spans.iter());
    let ends = ends.flat_map(|span| [span.range.start, span.range.end]);
    let mut ends: Vec<usize> = ends.chain([len]).collect();
    ends.sort_unstable();
    let mut start = 0;
    let spans = ends.into_iter().map(|end| {
        let range: Range<usize> = mem::replace(&mut start, end)..end;
        let [base, mine, theirs] = all.map(|spans| spans.style_before(end));
        let style = if mine == base { theirs } else { mine };
        Span { range, style }
    });
    Spans::from_spans(spans).expect("the ends are in their order")
}
