//! The inline mark ranges of a text after an operation changes the text or a mark.

use std::ops::Range;

use crate::contract::inlines::{InlineMark, InlineMarkKind, InlineMarkRange};

/// Returns the mark ranges after a text of `text_length` bytes goes in at `byte_offset`.
///
/// A mark that contains the offset becomes longer. A mark that starts at the offset moves.
pub(super) fn lengthen_for_inserted_text(
    mark_ranges: &[InlineMarkRange],
    byte_offset: usize,
    text_length: usize,
) -> Vec<InlineMarkRange> {
    let move_offset = |offset: usize, moves: bool| {
        if moves { offset + text_length } else { offset }
    };
    mark_ranges
        .iter()
        .map(|mark_range| {
            let Range { start, end } = mark_range.byte_range();
            let start_moves = byte_offset <= start;
            let end_moves = byte_offset < end
                || (byte_offset == end && continues_into_text_after_it(mark_range.mark()));
            InlineMarkRange::new(
                move_offset(start, start_moves)..move_offset(end, end_moves),
                mark_range.mark().clone(),
            )
        })
        .collect()
}

/// Returns `true` if text that the user types at the end of the mark gets the mark.
///
/// In Notion, bold text continues, but text after a link is not in the link.
fn continues_into_text_after_it(mark: &InlineMark) -> bool {
    !matches!(mark, InlineMark::Link { .. } | InlineMark::PageLink { .. })
}

/// Returns the mark ranges after the bytes `deleted_range` go out of the text.
///
/// A mark loses its part in the range. A mark that is fully in the range goes away.
pub(super) fn shorten_for_deleted_text(
    mark_ranges: &[InlineMarkRange],
    deleted_range: &Range<usize>,
) -> Vec<InlineMarkRange> {
    let move_offset = |offset: usize| {
        if offset <= deleted_range.start {
            offset
        } else if offset >= deleted_range.end {
            offset - deleted_range.len()
        } else {
            deleted_range.start
        }
    };
    mark_ranges
        .iter()
        .filter_map(|mark_range| {
            let Range { start, end } = mark_range.byte_range();
            let kept_range = move_offset(start)..move_offset(end);
            let mark = mark_range.mark().clone();
            (!kept_range.is_empty()).then(|| InlineMarkRange::new(kept_range, mark))
        })
        .collect()
}

/// Returns the mark ranges after `byte_range` gets `mark`.
///
/// The range loses each different mark of the same kind, because a text has one link and
/// one colour. An equal mark that touches the range becomes one mark with it.
/// When an equal mark contains the range, the mark ranges do not change.
pub(super) fn add_mark_to_range(
    mark_ranges: &[InlineMarkRange],
    byte_range: &Range<usize>,
    mark: InlineMark,
) -> Vec<InlineMarkRange> {
    let has_mark_already = mark_ranges.iter().any(|mark_range| {
        let Range { start, end } = mark_range.byte_range();
        *mark_range.mark() == mark && start <= byte_range.start && byte_range.end <= end
    });
    if byte_range.is_empty() || has_mark_already {
        return mark_ranges.to_vec();
    }
    let mut added_range = byte_range.clone();
    let mut new_mark_ranges = Vec::with_capacity(mark_ranges.len() + 2);
    for mark_range in mark_ranges {
        let Range { start, end } = mark_range.byte_range();
        let touches_range = start <= byte_range.end && end >= byte_range.start;
        if *mark_range.mark() == mark && touches_range {
            added_range = added_range.start.min(start)..added_range.end.max(end);
        } else if mark_range.mark().kind() == mark.kind() {
            push_parts_outside_range(&mut new_mark_ranges, mark_range, byte_range);
        } else {
            new_mark_ranges.push(mark_range.clone());
        }
    }
    new_mark_ranges.push(InlineMarkRange::new(added_range, mark));
    new_mark_ranges
}

/// Returns the mark ranges after `byte_range` loses each mark of `mark_kind`.
pub(super) fn remove_mark_kind_from_range(
    mark_ranges: &[InlineMarkRange],
    byte_range: &Range<usize>,
    mark_kind: InlineMarkKind,
) -> Vec<InlineMarkRange> {
    if byte_range.is_empty() {
        return mark_ranges.to_vec();
    }
    let mut new_mark_ranges = Vec::with_capacity(mark_ranges.len() + 1);
    for mark_range in mark_ranges {
        if mark_range.mark().kind() == mark_kind {
            push_parts_outside_range(&mut new_mark_ranges, mark_range, byte_range);
        } else {
            new_mark_ranges.push(mark_range.clone());
        }
    }
    new_mark_ranges
}

/// Adds the part of a mark before `byte_range` and its part after `byte_range`.
fn push_parts_outside_range(
    new_mark_ranges: &mut Vec<InlineMarkRange>,
    mark_range: &InlineMarkRange,
    byte_range: &Range<usize>,
) {
    let Range { start, end } = mark_range.byte_range();
    let part_before = start..end.min(byte_range.start);
    let part_after = start.max(byte_range.end)..end;
    for part in [part_before, part_after] {
        if !part.is_empty() {
            new_mark_ranges.push(InlineMarkRange::new(part, mark_range.mark().clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::content_colours::ContentColour;

    fn bold(byte_range: Range<usize>) -> InlineMarkRange {
        InlineMarkRange::new(byte_range, InlineMark::Bold)
    }

    fn link(byte_range: Range<usize>, url: &str) -> InlineMarkRange {
        let url = String::from(url);
        InlineMarkRange::new(byte_range, InlineMark::Link { url })
    }

    #[test]
    fn inserted_text_lengthens_the_mark_that_contains_it_and_moves_the_marks_after_it() {
        let mark_ranges = [bold(2..6), bold(8..9)];
        assert_eq!(
            lengthen_for_inserted_text(&mark_ranges, 4, 3),
            [bold(2..9), bold(11..12)]
        );
        // Text at the start of a mark is not in the mark.
        assert_eq!(
            lengthen_for_inserted_text(&mark_ranges, 2, 3),
            [bold(5..9), bold(11..12)]
        );
        // Text at the end of a bold mark gets the mark.
        assert_eq!(
            lengthen_for_inserted_text(&mark_ranges, 9, 3),
            [bold(2..6), bold(8..12)]
        );
        assert_eq!(lengthen_for_inserted_text(&mark_ranges, 10, 3), mark_ranges);
    }

    #[test]
    fn text_at_the_end_of_a_mark_gets_the_mark_but_not_a_link() {
        let mark_ranges = [bold(2..6), link(2..6, "https://example.com")];
        assert_eq!(
            lengthen_for_inserted_text(&mark_ranges, 6, 1),
            [bold(2..7), link(2..6, "https://example.com")]
        );
    }

    #[test]
    fn deleted_text_shortens_and_removes_marks() {
        let mark_ranges = [bold(0..4), bold(4..6), bold(5..9), bold(10..12)];
        assert_eq!(
            shorten_for_deleted_text(&mark_ranges, &(3..7)),
            [bold(0..3), bold(3..5), bold(6..8)]
        );
    }

    #[test]
    fn added_mark_joins_equal_marks_and_cuts_different_marks_of_its_kind() {
        let mark_ranges = [bold(0..3), bold(8..10), link(4..9, "a")];
        assert_eq!(
            add_mark_to_range(&mark_ranges, &(3..5), InlineMark::Bold),
            [bold(8..10), link(4..9, "a"), bold(0..5)]
        );
        let url = String::from("b");
        assert_eq!(
            add_mark_to_range(&mark_ranges, &(5..7), InlineMark::Link { url }),
            [
                bold(0..3),
                bold(8..10),
                link(4..5, "a"),
                link(7..9, "a"),
                link(5..7, "b")
            ]
        );
        assert_eq!(
            add_mark_to_range(&mark_ranges, &(5..5), InlineMark::Italic),
            mark_ranges
        );
        // A range in an equal mark keeps the marks and their order.
        assert_eq!(
            add_mark_to_range(&mark_ranges, &(8..9), InlineMark::Bold),
            mark_ranges
        );
    }

    #[test]
    fn removed_mark_kind_keeps_the_parts_outside_the_range_and_the_other_kinds() {
        let red = InlineMarkRange::new(1..5, InlineMark::TextColour(ContentColour::Red));
        let mark_ranges = [bold(0..10), red.clone(), bold(12..14)];
        assert_eq!(
            remove_mark_kind_from_range(&mark_ranges, &(3..13), InlineMarkKind::Bold),
            [bold(0..3), red, bold(13..14)]
        );
        assert_eq!(
            remove_mark_kind_from_range(&mark_ranges, &(4..4), InlineMarkKind::Bold),
            mark_ranges
        );
    }
}
