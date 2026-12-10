//! What: the items of the list of the editor: the title, and each block with its selection,
//! its marked text, and the caret.
//! Why: the list asks for an item only when it comes on the screen, thus one function makes it.
//! How: methods of `EditorView` that the list calls through `cx.processor`. A block item is
//! a row: the space of its depth, the block handle, its marker, and its text in the style of
//! its kind, from `kinds`. A divider has no text, thus it draws only its line and takes no caret.

use gpui_kit::Div;

use super::{
    kinds::{KindStyle, divider},
    *,
};
use crate::{
    components::{OnClick, block_handle::block_handle, block_marker::block_marker},
    theme::BLOCK_INDENT,
};

/// The hover group of the item of a block. The block handle shows while the pointer is on it.
const BLOCK_GROUP: &str = "block-item";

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

    /// Makes the item of block `block` in `column`: the space of its depth, its marker, and
    /// its text with the selection and the caret.
    fn block_item(
        &self,
        block: usize,
        column: Div,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let document = self.note.read(cx).document();
        let data = &document.blocks()[block];
        let (kind, depth) = (data.kind(), data.depth());
        let style = KindStyle::of(kind);
        // One copy of the text for the frame. The text element and the label share it.
        let text = SharedString::from(data.text().to_owned());
        let number = match kind == BlockKind::NumberedItem {
            true => self
                .numbers
                .borrow_mut()
                .get_or_insert_with(|| document.list_numbers())[block],
            false => 0,
        };
        // Only a to-do gets the callback, thus the other blocks make no closure in each frame.
        let on_check = matches!(kind, BlockKind::Todo { .. }).then(|| {
            let view = cx.weak_entity();
            Rc::new(move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.toggle_check(block, cx));
            }) as OnClick
        });
        let view = cx.weak_entity();
        let on_add: OnClick = Rc::new(move |window, cx| {
            let _ = view.update(cx, |view, cx| view.add_below(block, window, cx));
        });
        let view = cx.weak_entity();
        let on_open: OnClick = Rc::new(move |window, cx| {
            let _ = view.update(cx, |view, cx| view.open_block_menu(block, window, cx));
        });
        let open = self
            .block_menu
            .as_ref()
            .is_some_and(|open| open.block == data.id());
        let handle = block_handle(
            block,
            style.line,
            BLOCK_GROUP.into(),
            open,
            on_add,
            on_open,
            palette,
        );
        let row = column
            .id(("block", block as u64))
            .flex()
            .mt(style.top)
            .mb(style.bottom)
            .py(BLOCK_PADDING_Y)
            .px(BLOCK_PADDING_X)
            .child(div().flex_none().w(BLOCK_INDENT * f32::from(depth)))
            .child(handle)
            .children(block_marker(
                block, kind, depth, number, style.line, palette, on_check,
            ));
        if !kind.has_text() {
            // shortcut: a click on a divider does nothing. Step 2.7 selects the block.
            return row
                .child(divider(palette))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .test_support()
                .aria_label(text)
                .into_any_element();
        }
        let checked = kind == BlockKind::Todo { checked: true };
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
        // `min_w_0` lets a long word wrap and not make the row wider.
        let body = style
            .apply(div().flex_1().min_w_0(), theme.fonts().heading)
            // As in Notion, a done to-do is grey and struck through.
            .when(checked, |this| {
                this.text_color(palette.content_tertiary).line_through()
            })
            .child(styled)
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
            });
        row.child(body)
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
            .test_support()
            .aria_label(text)
            .into_any_element()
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
            Some(block) => self.block_item(block, column, window, cx),
        };
        // The space above the title and the space after the last block are parts of the
        // items, not padding of the list. The list puts its padding inside the window edge, and
        // does not always draw a block that scrolls into it: the top block flickered.
        let last = self.note.read(cx).document().blocks().len();
        // The item has the side padding of the page, thus the pointer stays on the item, and
        // the block handle stays, while it moves to the handle.
        div()
            .id(("page-item", index as u64))
            .when(index > 0, |this| this.group(BLOCK_GROUP))
            .w_full()
            .px(PAGE_MIN_SIDE_PADDING)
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
