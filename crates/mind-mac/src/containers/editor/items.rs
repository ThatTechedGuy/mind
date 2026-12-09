//! What: the items of the list of the editor: the title, and each block with its selection,
//! its marked text, and the caret.
//! Why: the list asks for an item only when it comes on the screen, thus one function makes it.
//! How: methods of `EditorView` that the list calls through `cx.processor`.

use super::*;

impl EditorView {
    /// The highlight of block `block`, which has `len` bytes: the underline of the marked text,
    /// or else the selected text on `selection`, the colour of the selection.
    pub(super) fn highlight(
        &self,
        block: usize,
        len: usize,
        selection: Rgba,
        border: Pixels,
    ) -> Option<(Range<usize>, HighlightStyle)> {
        let in_caret_block = self.caret().is_some_and(|caret| caret.block == block);
        if let Some(marked) = self.marked.clone().filter(|_| in_caret_block) {
            let underline = UnderlineStyle {
                thickness: border,
                ..UnderlineStyle::default()
            };
            return Some((
                marked,
                HighlightStyle {
                    underline: Some(underline),
                    ..HighlightStyle::default()
                },
            ));
        }
        let range = self.selection?.in_block(block, len)?;
        (!range.is_empty()).then(|| {
            (
                range,
                HighlightStyle {
                    background_color: Some(selection.into()),
                    ..HighlightStyle::default()
                },
            )
        })
    }

    /// Makes item `index` of the list. The list calls it only for the items on the screen.
    pub(super) fn item(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        // The item fills the width of the list, and its content is in the centre, as wide as
        // the text column. `min_w_0` lets a long word wrap and not make the column wider.
        let column = div().flex_1().min_w_0().max_w(PAGE_TEXT_WIDTH);
        let content = match index.checked_sub(1) {
            None => column
                .id("page-title")
                .pb(TITLE_GAP)
                .px(BLOCK_PADDING_X)
                .font_family(Theme::global(cx).fonts().heading)
                .text_size(TEXT_TITLE)
                .line_height(LINE_TITLE)
                .font_weight(WEIGHT_BOLD)
                .child(self.title.clone())
                .test_support()
                // The tests read the title from the label. An empty label means no title.
                .aria_label(self.title.read(cx).value())
                .into_any_element(),
            Some(block) => {
                // One copy of the text for the frame. The text element and the label share it.
                let text = SharedString::from(
                    self.note.read(cx).document().blocks()[block]
                        .text()
                        .to_owned(),
                );
                let palette = Theme::global(cx).palette();
                let styled = StyledText::new(text.clone()).with_highlights(self.highlight(
                    block,
                    text.len(),
                    palette.text_selection,
                    BORDER.to_pixels(window.rem_size()),
                ));
                let layout = styled.layout().clone();
                self.layouts.borrow_mut().insert(block, layout.clone());
                // A selection hides the caret, as in TextEdit.
                let caret = self
                    .selection
                    .filter(|selection| selection.is_empty() && self.focus.is_focused(window))
                    .map(|selection| selection.head)
                    .filter(|caret| caret.block == block);
                let upstream = self.upstream;
                let color = palette.content_primary;
                column
                    .id(("block", block as u64))
                    .py(BLOCK_PADDING_Y)
                    .px(BLOCK_PADDING_X)
                    // An empty paragraph still gets the height of one line.
                    .min_h(LINE_BODY)
                    .child(styled)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            // The space below the last block must not also get the click.
                            cx.stop_propagation();
                            this.click(block, event, window, cx);
                        }),
                    )
                    .on_mouse_move(
                        cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                            if event.dragging() && this.focus.is_focused(window) {
                                this.drag(block, event.position, cx);
                            }
                        }),
                    )
                    // The caret paints after the text has its layout of this frame.
                    .when_some(caret, |this, caret| {
                        this.child(
                            canvas(
                                |_, _, _| {},
                                move |_, (), window, _| {
                                    let top = caret_top(&layout, caret.offset, upstream);
                                    let width = CARET_WIDTH.to_pixels(window.rem_size());
                                    let size = size(width, layout.line_height());
                                    window.paint_quad(fill(Bounds::new(top, size), color));
                                },
                            )
                            .absolute()
                            .size_0(),
                        )
                    })
                    .test_support()
                    .aria_label(text)
                    .into_any_element()
            }
        };
        // The space above the title and the space after the last block are parts of the
        // items, not padding of the list. The list puts its padding inside the window edge, and
        // does not always draw a block that scrolls into it: the top block flickered.
        let last = self.note.read(cx).document().blocks().len();
        div()
            .id(("page-item", index as u64))
            .w_full()
            .flex()
            .justify_center()
            .when(index == 0, |this| this.pt(PAGE_TITLE_TOP))
            .when(index > 0, |this| this.pb(BLOCK_GAP))
            // Space after the last block, thus it does not touch the bottom of the window. As
            // in TextEdit, a click in it puts the caret at the end of the note.
            .when(index == last && last > 0, |this| {
                this.pb(SPACE_2XL * 2.).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        let end = Caret::document_end(this.note.read(cx).document());
                        this.move_to(end, false, false, cx);
                        window.focus(&this.focus, cx);
                    }),
                )
            })
            .child(content)
            .test_support()
            .into_any_element()
    }
}
