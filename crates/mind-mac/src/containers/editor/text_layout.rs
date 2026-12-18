//! What: This file is responsible for the text layout of a block, and for the questions that the
//! editor asks it. They are the caret nearest to a point, the place of a caret, and whether a soft
//! wrap is at an offset.
//! Why: a click, ↑ and ↓, ⌘← and ⌘→, and the text input of macOS all need them, and they need
//! only the layout, not the view. A long code block draws its lines in parts, one GPUI text for
//! each part, thus a key draws one part again. The questions must not see the parts.
//! How: `BlockLayout` holds the GPUI `TextLayout` of each part, with the offset of the part in
//! the text of the block and its place in the window. A block that is not code has one part. A
//! part ends before a line break, and the next part starts after it. Each question finds its
//! part, asks the GPUI layout of the part, and adds the offset of the part. A part puts its
//! layout in its cell when it draws, thus the layout of a part that GPUI draws from the last
//! frame stays. A part far from the window draws no text in this frame: as for a block that is
//! not on the screen, it gives its start and no place of a caret.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui_kit::{Bounds, Pixels, Point, TextLayout, point};
use mind_editor::{Block, Caret};

/// The cell where a part of a block puts its GPUI text layout when it draws.
pub(super) type LayoutCell = Rc<RefCell<TextLayout>>;

/// The cell where a part of a block puts its place in the window when it lays out.
pub(super) type PlaceCell = Rc<Cell<Option<Bounds<Pixels>>>>;

/// One part of the text of a block.
pub(super) struct LayoutPart {
    /// The byte offset of the part in the text of the block.
    start: usize,
    /// The GPUI text layout of the part.
    cell: LayoutCell,
    /// The place of the part in the window, or `None` when the text layout gives it.
    place: Option<PlaceCell>,
    /// True when the part draws its text in this frame, thus its text layout is of this frame.
    text: bool,
}

impl LayoutPart {
    /// The part at byte `start` with the text layout `cell` and the place `place`. `text` is
    /// true when the part draws its text in this frame.
    pub fn new(start: usize, cell: LayoutCell, place: PlaceCell, text: bool) -> Self {
        Self {
            start,
            cell,
            place: Some(place),
            text,
        }
    }

    /// The place of the part in the window: the bounds of its text, or the place of its empty
    /// box when it draws no text in this frame.
    fn bounds(&self) -> Bounds<Pixels> {
        match (self.text, self.place.as_ref().and_then(|place| place.get())) {
            (false, Some(place)) => place,
            _ => self.cell.borrow().bounds(),
        }
    }

    /// The text layout of the part, or `None` when the part draws no text in this frame.
    fn layout(&self) -> Option<TextLayout> {
        self.text.then(|| self.cell.borrow().clone())
    }
}

/// The text layout of one block: the layout of each part of its text, in the order of the text.
#[derive(Clone)]
pub(super) struct BlockLayout(Rc<[LayoutPart]>);

impl BlockLayout {
    /// The layout of a block that draws its text in one GPUI text.
    pub fn one(layout: TextLayout) -> Self {
        let part = LayoutPart {
            start: 0,
            cell: Rc::new(RefCell::new(layout)),
            place: None,
            text: true,
        };
        Self(Rc::new([part]))
    }

    /// The layout of a block that draws its text in `parts`. There is at least one part, and
    /// the first part starts at 0.
    pub fn parts(parts: Vec<LayoutPart>) -> Self {
        debug_assert_eq!(parts.first().map(|part| part.start), Some(0));
        Self(parts.into())
    }

    /// The part that holds byte `offset`. An offset at a line break between two parts is the
    /// end of the first part.
    fn part_at(&self, offset: usize) -> &LayoutPart {
        let index = self.0.partition_point(|part| part.start <= offset);
        &self.0[index.saturating_sub(1)]
    }

    /// The part at the height `y`: the first part that ends below `y`, or else the last part.
    fn part_at_y(&self, y: Pixels) -> &LayoutPart {
        self.0
            .iter()
            .find(|part| part.bounds().bottom() > y)
            .unwrap_or_else(|| &self.0[self.0.len() - 1])
    }

    /// The bounds of all the text, in window coordinates.
    pub fn bounds(&self) -> Bounds<Pixels> {
        let first = self.0[0].bounds();
        first.union(&self.0[self.0.len() - 1].bounds())
    }

    /// The height of one line. Each part laid out its text at least once.
    pub fn line_height(&self) -> Pixels {
        self.0[0].cell.borrow().line_height()
    }

    /// The byte offset of the character at `position`, as `TextLayout::index_for_position`
    /// gives it: `Err` holds the nearest offset when the point is not on a character. A part
    /// with no text in this frame gives its start.
    pub fn index_for_position(&self, position: Point<Pixels>) -> Result<usize, usize> {
        let part = self.part_at_y(position.y);
        let Some(layout) = part.layout() else {
            return Err(part.start);
        };
        layout
            .index_for_position(position)
            .map(|index| part.start + index)
            .map_err(|index| part.start + index)
    }

    /// The top left of the character at byte `offset`, or `None` when the text has no line
    /// there, or when its part draws no text in this frame.
    pub fn position_for_index(&self, offset: usize) -> Option<Point<Pixels>> {
        let part = self.part_at(offset);
        part.layout()?.position_for_index(offset - part.start)
    }

    /// Whether the text wraps at `offset`: the end of one line on the screen and the start of
    /// the next.
    pub fn wraps_at(&self, offset: usize) -> bool {
        let part = self.part_at(offset);
        let Some(layout) = part.layout() else {
            return false;
        };
        let offset = offset - part.start;
        // The offsets of each line start at 0. The text of a code block has many lines, each
        // after a line break.
        let mut start = 0;
        layout.line_layouts().iter().any(|line| {
            let wraps = line.wrap_boundaries.iter().any(|wrap| {
                start + line.unwrapped_layout.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index
                    == offset
            });
            start += line.len() + 1;
            wraps
        })
    }
}

/// The offset in `text`, which has `layout`, of the character boundary nearest to `at`.
pub(super) fn offset_at(layout: &BlockLayout, at: Point<Pixels>, text: &str) -> usize {
    // `Err` is a point outside the text, such as after the end of a line. It gives the nearest
    // offset also.
    let offset = layout
        .index_for_position(at)
        .unwrap_or_else(|nearest| nearest);
    text.floor_char_boundary(offset)
}

/// The caret nearest to `at` in `text`, which has `layout`, and its side of a soft wrap: true
/// when `at` is on the line that the wrap ends.
pub(super) fn caret_at(layout: &BlockLayout, at: Point<Pixels>, text: &str) -> (usize, bool) {
    let offset = offset_at(layout, at, text);
    let upstream =
        layout.wraps_at(offset) && at.y < caret_top(layout, offset, true).y + layout.line_height();
    (offset, upstream)
}

/// The caret at `x` on the first line of block `block`, or on its last line when `first` is
/// false. A block that is not on the screen has no layout: then its start or its end.
pub(super) fn edge_line_caret(
    layouts: &HashMap<usize, BlockLayout>,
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
pub(super) fn caret_top(layout: &BlockLayout, offset: usize, upstream: bool) -> Point<Pixels> {
    // An empty text has no line, thus no position: the caret is at the start of its part.
    let top = layout
        .position_for_index(offset)
        .unwrap_or_else(|| layout.part_at(offset).bounds().origin);
    // The layout gives the end of the upper line.
    if !upstream && layout.wraps_at(offset) {
        point(layout.bounds().left(), top.y + layout.line_height())
    } else {
        top
    }
}
