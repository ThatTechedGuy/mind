//! What: This file is responsible for the questions that the editor asks the text layout of a
//! block. They are the caret nearest to a point, the place of a caret, and whether a soft wrap is
//! at an offset.
//! Why: a click, ↑ and ↓, ⌘← and ⌘→, and the text input of macOS all need them, and they need
//! only the layout, not the view.
//! How: functions of a GPUI `TextLayout` and the text of the block.

use std::collections::HashMap;

use gpui_kit::{Pixels, Point, TextLayout, point};
use mind_editor::{Block, Caret};

/// The offset in `text`, which has `layout`, of the character boundary nearest to `at`.
pub(super) fn offset_at(layout: &TextLayout, at: Point<Pixels>, text: &str) -> usize {
    // `Err` is a point outside the text, such as after the end of a line. It gives the nearest
    // offset also.
    let offset = layout
        .index_for_position(at)
        .unwrap_or_else(|nearest| nearest);
    text.floor_char_boundary(offset)
}

/// The caret nearest to `at` in `text`, which has `layout`, and its side of a soft wrap: true
/// when `at` is on the line that the wrap ends.
pub(super) fn caret_at(layout: &TextLayout, at: Point<Pixels>, text: &str) -> (usize, bool) {
    let offset = offset_at(layout, at, text);
    let upstream =
        wraps_at(layout, offset) && at.y < caret_top(layout, offset, true).y + layout.line_height();
    (offset, upstream)
}

/// Whether the text of `layout` wraps at `offset`: the end of one line on the screen and the
/// start of the next.
pub(super) fn wraps_at(layout: &TextLayout, offset: usize) -> bool {
    // The offsets of each line start at 0. The text of a code block has many lines, each after
    // a line break.
    let mut start = 0;
    layout.line_layouts().iter().any(|line| {
        let wraps = line.wrap_boundaries.iter().any(|wrap| {
            start + line.unwrapped_layout.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index == offset
        });
        start += line.len() + 1;
        wraps
    })
}

/// The caret at `x` on the first line of block `block`, or on its last line when `first` is
/// false. A block that is not on the screen has no layout: then its start or its end.
pub(super) fn edge_line_caret(
    layouts: &HashMap<usize, TextLayout>,
    block: usize,
    x: Pixels,
    first: bool,
    blocks: &[Block],
) -> (Caret, bool) {
    let text = blocks[block].text();
    let Some(layout) = layouts.get(&block) else {
        return (Caret::new(block, if first { 0 } else { text.len() }), false);
    };
    let bounds = layout.bounds();
    let half = layout.line_height() / 2.;
    let y = if first {
        bounds.top() + half
    } else {
        bounds.bottom() - half
    };
    let (offset, upstream) = caret_at(layout, point(x, y), text);
    (Caret::new(block, offset), upstream)
}

/// The top of the caret at byte `offset` of the text with `layout`, in window coordinates. At
/// a soft wrap, `upstream` puts it at the end of the upper line, else at the start of the
/// lower line.
pub(super) fn caret_top(layout: &TextLayout, offset: usize, upstream: bool) -> Point<Pixels> {
    // An empty text has no line, thus no position: the caret is at its start.
    let top = layout
        .position_for_index(offset)
        .unwrap_or_else(|| layout.bounds().origin);
    // The layout gives the end of the upper line.
    if !upstream && wraps_at(layout, offset) {
        point(layout.bounds().left(), top.y + layout.line_height())
    } else {
        top
    }
}
