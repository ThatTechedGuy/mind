//! What: the style commands, such as ⌘B: the toggle rule of a mark, and the op of a selection.
//! Why: the Mac app and the iPhone app must give the same result for the same command, thus the
//! rule is here and a view only sends the command.
//! How: when all of the selected text has the mark, the command removes it. If not, the command
//! gives the mark to all of it. One `SetStyles` op changes all the blocks of the selection, thus
//! one undo takes it back. With no selection, the command changes the style of the text that the
//! user types next. A code block shows no styles, thus a command does not change its text.

use std::ops::Range;

use crate::{Block, BlockKind, Caret, Document, InlineStyle, Mark, Marks, Op, Selection};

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
    let change = |style: &InlineStyle| InlineStyle {
        marks: match add {
            true => style.marks.with(mark),
            false => style.marks.without(mark),
        },
        ..style.clone()
    };
    let changed: Vec<_> = styled_ranges(document, selection).collect();
    let first = changed.first()?.0;
    let blocks = &document.blocks()[first..=changed.last()?.0];
    let from: Vec<_> = blocks.iter().map(|block| block.spans().clone()).collect();
    let mut to = from.clone();
    for (index, range) in changed {
        to[index - first].restyle(range, change);
    }
    (from != to).then(|| Op::SetStyles {
        block: blocks[0].id(),
        from,
        to,
    })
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
    let block = &document.blocks()[caret.block];
    if !can_style(block) {
        return None;
    }
    let style = typed
        .cloned()
        .unwrap_or_else(|| block.spans().style_before(caret.offset).typed());
    let marks = match style.marks.contains(mark) {
        true => style.marks.without(mark),
        false => style.marks.with(mark),
    };
    Some(InlineStyle { marks, ..style })
}
