//! What: the style commands, such as ⌘B and a pick in the colour menu: the toggle rule of a
//! mark, and the op of a selection.
//! Why: the Mac app and the iPhone app must give the same result for the same command, thus the
//! rule is here and a view only sends the command.
//! How: when all of the selected text has the mark, the command removes it. If not, the command
//! gives the mark to all of it. A colour pick gives all of the text that colour, and "default"
//! removes it. A link gives all of the text one address, or removes it. One `SetStyles` op
//! changes all the blocks of the selection, thus
//! one undo takes it back. With no selection, the command changes the style of the text that the
//! user types next. A code block shows no styles, thus a command does not change its text.

use std::{ops::Range, sync::Arc};

use crate::{
    Block, BlockKind, Caret, Colour, Document, InlineStyle, Mark, Marks, Op, Selection, Spans,
};

/// A pick in the colour menu: the text colour or the highlight that the selected text gets.
/// `Colour::Default` removes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The colour of the text.
    Text(Colour),
    /// The colour of the fill behind the text.
    Highlight(Colour),
}

/// True when block `block` can show styles: it has text, and it is not a code block.
fn can_style(block: &Block) -> bool {
    block.kind().has_text() && !matches!(block.kind(), BlockKind::Code { .. })
}

/// The index and the selected byte range of each block in `selection` that can show styles
/// and has selected text.
fn styled_ranges(
    document: &Document,
    selection: Selection,
) -> impl Iterator<Item = (usize, Range<usize>)> + '_ {
    let (start, end) = selection.ordered();
    let blocks = &document.blocks()[start.block..=end.block];
    (start.block..)
        .zip(blocks)
        .filter(|(_, block)| can_style(block))
        .filter_map(move |(index, block)| {
            selection
                .in_block(index, block.text().len())
                .filter(|range| !range.is_empty())
                .map(|range| (index, range))
        })
}

/// True when all of the text in `selection` that can show styles has `mark`.
pub fn has_mark(document: &Document, selection: Selection, mark: Mark) -> bool {
    styled_ranges(document, selection).all(|(index, range)| {
        let len = range.len();
        let spans = document.blocks()[index].spans().slice(range);
        // A slice has no plain span, thus its spans cover all of the range only when their
        // lengths add up to it.
        spans.iter().all(|span| span.style.marks.contains(mark))
            && spans.iter().map(|span| span.range.len()).sum::<usize>() == len
    })
}

/// The marks that all of the text in `selection` has, such as for the active buttons of a
/// toolbar. `None` when the selection has no text that can show styles.
pub fn active_marks(document: &Document, selection: Selection) -> Option<Marks> {
    styled_ranges(document, selection).next()?;
    Some(
        Mark::ALL
            .into_iter()
            .filter(|&mark| has_mark(document, selection, mark))
            .fold(Marks::default(), Marks::with),
    )
}

/// The op that removes `mark` from the text in `selection` when all of it has the mark, and
/// else gives the mark to all of it. `None` when the selection has no text that can show
/// styles, or the op would change nothing.
pub fn toggle_mark(document: &Document, selection: Selection, mark: Mark) -> Option<Op> {
    let add = !has_mark(document, selection, mark);
    restyle(document, selection, |style| InlineStyle {
        marks: match add {
            true => style.marks.with(mark),
            false => style.marks.without(mark),
        },
        ..style.clone()
    })
}

/// The op that gives the text in `selection` the colour of `paint`. `None` when the selection
/// has no text that can show styles, or the op would change nothing.
pub fn paint(document: &Document, selection: Selection, paint: Paint) -> Option<Op> {
    restyle(document, selection, |style| match paint {
        Paint::Text(colour) => InlineStyle {
            colour,
            ..style.clone()
        },
        Paint::Highlight(highlight) => InlineStyle {
            highlight,
            ..style.clone()
        },
    })
}

/// The link that all of the text in `selection` that can show styles has, such as to show its
/// address in the link field. `None` when a piece of the text has no link or another link.
pub fn link(document: &Document, selection: Selection) -> Option<Arc<str>> {
    let mut links = styled_ranges(document, selection).flat_map(|(index, range)| {
        let len = range.len();
        let spans = document.blocks()[index].spans().slice(range);
        // As in `has_mark`, a range with a plain piece has a gap in its spans.
        let covered = spans.iter().map(|span| span.range.len()).sum::<usize>() == len;
        let links: Vec<_> = spans.iter().map(|span| span.style.link.clone()).collect();
        links.into_iter().chain((!covered).then_some(None))
    });
    let first = links.next()??;
    links
        .all(|link| link.as_ref() == Some(&first))
        .then_some(first)
}

/// The op that gives the text in `selection` the link `link`, or removes its link when `link`
/// is `None`. `None` when the selection has no text that can show styles, or the op would
/// change nothing.
pub fn set_link(document: &Document, selection: Selection, link: Option<Arc<str>>) -> Option<Op> {
    restyle(document, selection, |style| InlineStyle {
        link: link.clone(),
        ..style.clone()
    })
}

/// The op that gives each piece of text in `selection` that can show styles the style that
/// `change` makes from its style. `None` when it would change nothing.
fn restyle(
    document: &Document,
    selection: Selection,
    change: impl Fn(&InlineStyle) -> InlineStyle,
) -> Option<Op> {
    let changed: Vec<_> = styled_ranges(document, selection).collect();
    let first = changed.first()?.0;
    let blocks = &document.blocks()[first..=changed.last()?.0];
    let mut from: Vec<_> = blocks.iter().map(|block| block.spans().clone()).collect();
    let mut to = from.clone();
    for (index, range) in changed {
        to[index - first].restyle(range, &change);
    }
    // The op holds only the blocks from the first to the last that change, thus the save
    // writes fewer rows, such as for a colour pick after ⌘A that changes only the two ends.
    let differ = |(old, new): (&Spans, &Spans)| old != new;
    let start = from.iter().zip(&to).position(differ)?;
    let end = from.len() - from.iter().zip(&to).rev().position(differ)?;
    from.truncate(end);
    to.truncate(end);
    Some(Op::SetStyles {
        block: blocks[start].id(),
        from: from.split_off(start),
        to: to.split_off(start),
    })
}

/// The style that text typed at `caret` gets: the style of the character before it, but not
/// its link. Plain in a block that shows no styles, such as code, thus a style that a code
/// block keeps from before it became code does not go to new text.
pub fn typed_style(document: &Document, caret: Caret) -> InlineStyle {
    let block = &document.blocks()[caret.block];
    match can_style(block) {
        true => block.spans().style_before(caret.offset).typed(),
        false => InlineStyle::default(),
    }
}

/// The style of the text that the user types next at `caret` after the command of `mark`,
/// with no selection. `typed` is the style that a command before this one set, or else the
/// style that typed text gets now. `None` in a code block.
pub fn toggle_typed(
    document: &Document,
    caret: Caret,
    typed: Option<&InlineStyle>,
    mark: Mark,
) -> Option<InlineStyle> {
    if !can_style(&document.blocks()[caret.block]) {
        return None;
    }
    let style = typed
        .cloned()
        .unwrap_or_else(|| typed_style(document, caret));
    let marks = match style.marks.contains(mark) {
        true => style.marks.without(mark),
        false => style.marks.with(mark),
    };
    Some(InlineStyle { marks, ..style })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockId, Span};

    /// A colour pick holds only the blocks that change, and text typed in code is plain, also
    /// in a style that the block kept from before it became code.
    #[test]
    fn a_colour_pick_holds_only_changed_blocks_and_code_types_plain_text() {
        let style = |marks: Marks, colour| InlineStyle {
            marks,
            colour,
            ..InlineStyle::default()
        };
        let block = |text: &str, kind, spans: Vec<Span>| {
            Block::new(BlockId::new(), text.to_owned())
                .with_spans(Spans::from_spans(spans).unwrap())
                .with_kind(kind, 0)
        };
        let bold = style(Marks::default().with(Mark::Bold), Colour::Default);
        let red = |range| Span {
            range,
            style: style(Marks::default(), Colour::Red),
        };
        let code = BlockKind::Code { language: None };
        let document = Document::new(vec![
            block("red", BlockKind::Paragraph, vec![red(0..3)]),
            block(
                "abc",
                code,
                vec![Span {
                    range: 0..3,
                    style: bold.clone(),
                }],
            ),
            block("plain", BlockKind::Paragraph, vec![]),
        ]);
        let all = Selection {
            anchor: Caret::new(0, 0),
            head: Caret::new(2, 5),
        };
        let op = paint(&document, all, Paint::Text(Colour::Red));
        let changed = document.blocks()[2].id();
        assert!(
            matches!(&op, Some(Op::SetStyles { block, to, .. }) if *block == changed && to.len() == 1),
            "{op:?}"
        );
        assert_eq!(
            typed_style(&document, Caret::new(1, 2)),
            InlineStyle::default()
        );
        assert_eq!(typed_style(&document, Caret::new(0, 2)), red(0..1).style);
    }
}
