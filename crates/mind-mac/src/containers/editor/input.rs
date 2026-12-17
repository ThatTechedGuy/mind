//! What: This file is responsible for the text input of macOS for the editor. It handles typed
//! text, and the marked text of accents and other languages.
//! Why: macOS sends text and asks for ranges through one interface, in UTF-16 offsets.
//! How: the view sees the block of the caret as the text of the input, and changes the offsets
//! with `mind_editor::utf16`.

use std::ops::Range;

use gpui_kit::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, size};
use mind_editor::{Caret, Selection, utf16};

use super::{
    EditorView,
    text_layout::{caret_top, offset_at},
};
use crate::theme::CARET_WIDTH;

// The text input of macOS: typed text, and later the marked text of accents and other
// languages. The offsets are UTF-16 offsets in the block of the caret.
impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let (_, text) = self.caret_text(cx)?;
        let range = utf16::byte_offset(text, range.start)..utf16::byte_offset(text, range.end);
        *adjusted_range =
            Some(utf16::utf16_offset(text, range.start)..utf16::utf16_offset(text, range.end));
        Some(text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (caret, text) = self.caret_text(cx)?;
        // macOS sees only the block of the caret. A selection over many blocks is the caret.
        let selection = self
            .selection
            .filter(|selection| selection.anchor.block == caret.block)
            .unwrap_or(Selection::caret(caret));
        let (start, end) = selection.ordered();
        let utf16 = |caret: Caret| utf16::utf16_offset(text, caret.offset);
        Some(UTF16Selection {
            range: utf16(start)..utf16(end),
            reversed: selection.head < selection.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.marked.clone()?;
        let (_, text) = self.caret_text(cx)?;
        Some(utf16::utf16_offset(text, marked.start)..utf16::utf16_offset(text, marked.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text, false, None, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text, true, selected, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (caret, text) = self.caret_text(cx)?;
        let layout = self.layouts.borrow().get(&caret.block)?.clone();
        let top = caret_top(&layout, utf16::byte_offset(text, range.start), false);
        Some(Bounds::new(
            top,
            size(
                CARET_WIDTH.to_pixels(window.rem_size()),
                layout.line_height(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (caret, text) = self.caret_text(cx)?;
        let layout = self.layouts.borrow().get(&caret.block)?.clone();
        Some(utf16::utf16_offset(text, offset_at(&layout, point, text)))
    }
}
