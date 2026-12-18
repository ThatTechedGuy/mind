//! What: This file is responsible for the parts of the text of a code block. A part is a run of
//! at most `PART_LINES` lines, and each part is its own view.
//! Why: a long code block, such as the HTML of a large artifact, holds thousands of lines and
//! tokens. In one GPUI text, each key and each step of a scroll built the colours of all the
//! tokens again, laid out all the lines, and painted all the glyphs. In parts, a key changes only
//! the part of the caret, and a scroll draws only the parts near the window.
//! How: `split_lines` cuts the text at each `PART_LINES`th line break. The line break between
//! two parts is in neither part. `CodePartProps` holds the text of a part and its tokens, with
//! offsets from the start of the part, and the selection in it. `code_parts` gives each part its
//! props only when they changed. A part with new props draws its text, and GPUI measures it. A
//! part that keeps its props draws cached in a box of its height of the last frame, thus GPUI
//! draws it from the last frame. A part that was more than one window away from the window in
//! the last frame draws only an empty box of its height. A canvas in each part keeps its place
//! in the window. When the place shows that a box has the wrong height, or that an empty box
//! came into the window, the canvas asks for a frame that draws all again. A part puts its GPUI
//! text layout in its cell when it draws, and `BlockLayout` joins the cells.

use std::{cell::Cell, ops::Range, rc::Rc};

use gpui_kit::{
    App, AppContext as _, Bounds, Canvas, Context, Div, Entity, HighlightStyle, IntoElement,
    Pixels, Render, SharedString, Size, StyleRefinement, StyledText, Window, canvas,
    combine_highlights, div, point, prelude::*,
};
use mind_editor::code::{Token, TokenKind};

use super::text_layout::{BlockLayout, LayoutCell, LayoutPart, PlaceCell};
use crate::theme::token_colour;

/// The most lines in one part of a code block.
const PART_LINES: usize = 40;

/// All that one part of a code block shows.
#[derive(PartialEq)]
struct CodePartProps {
    /// The text of the part, with no line break at its ends.
    text: SharedString,
    /// The coloured pieces of the text, with offsets from the start of the part.
    tokens: Vec<(Range<usize>, TokenKind)>,
    /// The selection or the marked text in the part, with offsets from its start.
    over: Option<(Range<usize>, HighlightStyle)>,
    /// True for the colours of a dark page.
    dark: bool,
}

impl CodePartProps {
    /// The props of the part `range` of `text`, with the tokens `tokens` of all the text and
    /// `over` over all the text. A token or `over` that crosses an end of the part is cut.
    fn new(
        text: &str,
        range: Range<usize>,
        tokens: &[Token],
        over: Option<&(Range<usize>, HighlightStyle)>,
        dark: bool,
    ) -> Self {
        let clip = |piece: &Range<usize>| {
            let start = piece.start.max(range.start);
            let end = piece.end.min(range.end);
            (start < end).then(|| start - range.start..end - range.start)
        };
        // The tokens are in order with no overlap.
        let first = tokens.partition_point(|token| token.range.end <= range.start);
        let tokens = tokens[first..]
            .iter()
            .take_while(|token| token.range.start < range.end)
            .filter_map(|token| Some((clip(&token.range)?, token.kind)))
            .collect();
        let over = over.and_then(|(piece, style)| Some((clip(piece)?, *style)));
        Self {
            text: SharedString::from(text[range].to_owned()),
            tokens,
            over,
            dark,
        }
    }
}

/// The view of one part of a code block.
pub(super) struct CodePart {
    /// All that the part shows.
    props: CodePartProps,
    /// The cell of the text layout of the part, which the layout of the block reads.
    cell: LayoutCell,
    /// The place of the part in the window in the last frame that laid it out, or `None`
    /// before it.
    place: PlaceCell,
    /// The height of the box of a cached part, which `code_parts` sets, or `None` for a part
    /// that GPUI measures.
    boxed: Rc<Cell<Option<Pixels>>>,
}

impl CodePart {
    /// Makes the view of a part with `props`.
    fn new(props: CodePartProps) -> Self {
        Self {
            props,
            cell: LayoutCell::default(),
            place: PlaceCell::default(),
            boxed: Rc::default(),
        }
    }

    /// The props of the part.
    fn props(&self) -> &CodePartProps {
        &self.props
    }

    /// Gives the part `props`. The block view calls it while it draws, thus GPUI draws the
    /// part again in the same frame with no notify.
    fn set_props(&mut self, props: CodePartProps) {
        self.props = props;
    }

    /// The cell of the text layout of the part.
    fn cell(&self) -> &LayoutCell {
        &self.cell
    }

    /// The cell of the place of the part in the window.
    fn place(&self) -> &PlaceCell {
        &self.place
    }

    /// Sets the height of the box of the part when it draws cached, or `None` when GPUI
    /// measures it. A cell, thus the block view sets it with no write to the part.
    fn set_boxed(&self, height: Option<Pixels>) {
        self.boxed.set(height);
    }
}

impl Render for CodePart {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let props = &self.props;
        let colours = props.tokens.iter().map(|(range, kind)| {
            let style = HighlightStyle {
                color: Some(token_colour(*kind, props.dark).into()),
                ..HighlightStyle::default()
            };
            (range.clone(), style)
        });
        let highlights = combine_highlights(colours, props.over.clone());
        let styled = StyledText::new(props.text.clone()).with_highlights(highlights);
        *self.cell.borrow_mut() = styled.layout().clone();
        let boxed = self.boxed.clone();
        // A cached part has the height of the last frame. After a new width, its text can need
        // another height: then the next frame draws all again, with the new height.
        let wrong_box =
            move |text: Bounds<Pixels>| boxed.get().is_some_and(|h| h != text.size.height);
        let measure = keep_place(self.place.clone(), wrong_box);
        div()
            .relative()
            .w_full()
            .child(styled)
            .child(measure.absolute().size_full())
    }
}

/// A canvas over its parent that puts the place of the parent in `place` when it lays out, and
/// asks for a frame that draws all again when `wrong` is true for the place.
fn keep_place(place: PlaceCell, wrong: impl Fn(Bounds<Pixels>) -> bool + 'static) -> Canvas<()> {
    canvas(
        move |bounds, window, _| {
            place.set(Some(bounds));
            if wrong(bounds) {
                window.refresh();
            }
        },
        |_, _, _, _| {},
    )
}

/// The text `text` of a code block in parts of `PART_LINES` lines, with the colours `tokens`
/// and `over` over them, and the layout of all the parts, in a window of `window` size.
/// `parts` keeps the views of the parts from one render of the block to the next. A part gets
/// new props only when they changed, and then GPUI measures it. A part that keeps its props
/// draws cached at its height of the last frame, or as an empty box when it was far from the
/// window.
pub(super) fn code_parts(
    parts: &mut Vec<Entity<CodePart>>,
    text: &str,
    tokens: &[Token],
    over: Option<(Range<usize>, HighlightStyle)>,
    dark: bool,
    window: Size<Pixels>,
    cx: &mut App,
) -> (Div, BlockLayout) {
    let screen = Bounds::new(point(Pixels::ZERO, Pixels::ZERO), window);
    // The parts in one window height above and below the window draw their text.
    let near = Bounds::new(
        point(Pixels::ZERO, -window.height),
        Size::new(window.width, window.height * 3.),
    );
    let ranges = split_lines(text, PART_LINES);
    parts.truncate(ranges.len());
    let mut cells = Vec::with_capacity(ranges.len());
    let mut column = div().w_full();
    for (index, range) in ranges.into_iter().enumerate() {
        let start = range.start;
        let props = CodePartProps::new(text, range, tokens, over.as_ref(), dark);
        // The place of a part that keeps its props, from the last frame.
        let kept = match parts.get(index) {
            // A read first: an update that changes nothing still draws the part again.
            Some(part) if part.read(cx).props() == &props => part.read(cx).place().get(),
            Some(part) => {
                part.update(cx, |part, _| part.set_props(props));
                None
            }
            None => {
                parts.push(cx.new(|_| CodePart::new(props)));
                None
            }
        };
        let part = parts[index].clone();
        let (cell, place) = {
            let part = part.read(cx);
            (part.cell().clone(), part.place().clone())
        };
        let far = kept.filter(|kept| !kept.intersects(&near));
        let text = far.is_none();
        cells.push(LayoutPart::new(start, cell, place.clone(), text));
        part.read(cx).set_boxed(kept.map(|kept| kept.size.height));
        column = match (kept, far) {
            // shortcut: a jump of more than one window height shows an empty box for one
            // frame, and then the frame that draws all again; draw the box with text if users
            // see it.
            (_, Some(far)) => {
                let measure = keep_place(place, move |now| now.intersects(&screen));
                let empty = div().relative().w_full().h(far.size.height);
                column.child(empty.child(measure.absolute().size_full()))
            }
            (Some(kept), None) => {
                let style = StyleRefinement::default().w_full().h(kept.size.height);
                column.child(part.cached(style))
            }
            (None, None) => column.child(part),
        };
    }
    (column, BlockLayout::parts(cells))
}

/// The ranges of the parts of `text`: runs of at most `lines` lines. The line break between
/// two parts is in neither part. An empty text has one empty part.
pub(super) fn split_lines(text: &str, lines: usize) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let breaks = text.match_indices('\n').map(|(at, _)| at);
    for (number, at) in breaks.enumerate() {
        if (number + 1) % lines == 0 {
            parts.push(start..at);
            start = at + 1;
        }
    }
    parts.push(start..text.len());
    parts
}

#[cfg(test)]
mod tests {
    use super::split_lines;

    // A list of one range is what an empty text and a short text give.
    #[allow(clippy::single_range_in_vec_init)]
    #[test]
    fn parts_keep_each_line_and_skip_the_breaks_between_them() {
        assert_eq!(split_lines("", 2), [0..0]);
        assert_eq!(split_lines("a\nb", 2), [0..3]);
        // Two lines fill a part; the break after them is in neither part.
        assert_eq!(split_lines("a\nb\nc", 2), [0..3, 4..5]);
        // A last line break gives an empty last part, where the caret can be.
        assert_eq!(split_lines("a\nb\n", 2), [0..3, 4..4]);
        assert_eq!(split_lines("a\nb\nc\nd\ne", 2), [0..3, 4..7, 8..9]);
    }
}
