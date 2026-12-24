//! What: This file is responsible for the items of the list of the editor. They are the title,
//! with the backlinks under it, and each block.
//! Why: the list asks for an item only when it comes on the screen, thus one function makes it.
//! How: methods of `EditorView` that the list calls through `cx.processor`. The item of a
//! block holds the `BlockView` of the block, which draws the row. The item makes the props of
//! the view from the document and the state of the editor, and gives them to the view only
//! when they changed. A mouse down in the space around the text column starts a drag that
//! selects blocks. A file that drops on the item of a block adds a picture. A move of the pointer
//! on an item tells the editor which table is under the pointer.

use std::cmp::Ordering;

use gpui_kit::{Div, ExternalPaths, Focusable as _};
use mind_editor::code::Language;

use super::{
    block_view::{BLOCK_GROUP, BlockProps, BlockView, Shared},
    text_runs::{Over, TextMarks},
    *,
};
use crate::theme::SPACE_NONE;

/// The text column in an item `width` wide, as `item` lays it out at the size of a rem `rem`:
/// the distance from the left edge of the item to the column, and the width of the column.
pub(super) fn text_column(width: Pixels, rem: Pixels) -> (Pixels, Pixels) {
    let side = PAGE_MIN_SIDE_PADDING.to_pixels(rem);
    let inner = width - side * 2.;
    let column = inner.min(PAGE_TEXT_WIDTH.to_pixels(rem));
    (side + (inner - column) / 2., column)
}

/// The space below item `item` in a list of `rows` rows after the title, inside the item: the
/// gap to the next row, or the space after the last row.
pub(super) fn space_below(item: usize, rows: usize) -> Rems {
    match item == rows {
        true => SPACE_2XL * 2.,
        false => BLOCK_GAP,
    }
}

impl EditorView {
    /// The view as a preview of an old version of the note: the notes that link to it now are not a part
    /// of that version.
    pub fn without_backlinks(mut self) -> Self {
        self.backlinks = None;
        self
    }

    /// The marked text or the selected text in block `block`, which has `len` bytes.
    pub(super) fn over(&self, block: usize, len: usize) -> Option<Over> {
        let in_caret_block = self.caret().is_some_and(|caret| caret.block == block);
        if let Some(marked) = self.marked.clone().filter(|_| in_caret_block) {
            return Some(Over::Marked(marked));
        }
        self.selection?.in_block(block, len).map(Over::Selected)
    }

    /// The matches of ⌘F and the links that do not work in block `block`, which has `spans`.
    pub(super) fn text_marks(&self, block: usize, spans: &Spans, cx: &App) -> TextMarks {
        TextMarks {
            found: self.found_in(block),
            gone: self.gone_links(spans, cx),
        }
    }

    /// The offset of the caret and its side of a soft wrap, when the caret is in block `block`
    /// and shows. A selection hides the caret, as in TextEdit.
    pub(super) fn caret_props(&self, block: usize, window: &Window) -> Option<(usize, bool)> {
        self.selection
            .filter(|selection| selection.is_empty() && self.focus.is_focused(window))
            .map(|selection| selection.head)
            .filter(|caret| caret.block == block)
            .map(|caret| (caret.offset, self.upstream))
    }

    /// All that the row of block `block` shows in this frame.
    fn block_props(&self, block: usize, window: &mut Window, cx: &mut Context<Self>) -> BlockProps {
        let (id, kind, text) = {
            let data = &self.note.read(cx).document().blocks()[block];
            (
                data.id(),
                data.kind(),
                SharedString::from(data.text().to_owned()),
            )
        };
        let picture = self.picture_props(id, kind, cx);
        let artifact = self.artifact_props((id, kind, &text), window, cx);
        let document = self.note.read(cx).document();
        let data = &document.blocks()[block];
        let kind = data.kind();
        let number = match kind == BlockKind::NumberedItem {
            true => self
                .numbers
                .borrow_mut()
                .get_or_insert_with(|| document.list_numbers())[block],
            false => 0,
        };
        let caret = self.caret_props(block, window);
        let language = match kind {
            BlockKind::Code { language } => Some(language),
            // The code of an artifact has the colours of HTML.
            BlockKind::Artifact(values) => (!values.page).then_some(Some(Language::Html)),
            BlockKind::Paragraph
            | BlockKind::Heading1
            | BlockKind::Heading2
            | BlockKind::Heading3
            | BlockKind::Heading4
            | BlockKind::BulletItem
            | BlockKind::NumberedItem
            | BlockKind::Todo { .. }
            | BlockKind::Quote
            | BlockKind::Divider
            | BlockKind::Toggle { .. }
            | BlockKind::ToggleHeading1 { .. }
            | BlockKind::ToggleHeading2 { .. }
            | BlockKind::ToggleHeading3 { .. }
            | BlockKind::ToggleHeading4 { .. }
            | BlockKind::Callout { .. }
            | BlockKind::Tabs { .. }
            | BlockKind::Tab
            | BlockKind::Image(_)
            | BlockKind::Table(_)
            | BlockKind::TableRow
            | BlockKind::TableCell { .. } => None,
        };
        let code = language.map(|language| Shared(self.code_colours(data, language)));
        // The height of a code block above the top of the list, in whole window heights. It
        // changes only once for each window height of a scroll, thus the row draws again
        // only then.
        let item = self.shown.borrow().item(block);
        let above = match (code.is_some(), item.cmp(&self.top.item_ix)) {
            (false, _) | (true, Ordering::Greater) => Pixels::ZERO,
            (true, Ordering::Equal) => {
                let window = window.viewport_size().height;
                window * (self.top.offset_in_item / window).floor()
            }
            (true, Ordering::Less) => Pixels::MAX,
        };
        BlockProps {
            block,
            id: data.id(),
            text,
            spans: data.spans().clone(),
            kind,
            depth: data.depth(),
            number,
            menu_open: self
                .block_menu
                .as_ref()
                .is_some_and(|open| open.block == data.id()),
            dragged: self
                .block_drag
                .as_ref()
                .is_some_and(|drag| drag.moves(block))
                || (self.table_drag.as_ref()).is_some_and(|drag| drag.moves(data.id())),
            selected: self
                .selected_blocks
                .as_ref()
                .is_some_and(|range| range.contains(&block)),
            over: self.over(block, data.text().len()),
            marks: self.text_marks(block, data.spans(), cx),
            caret,
            hand: self.links.hand(block),
            styles: self.block_styles(data).map(Shared),
            code,
            above,
            tabs: self.tabs_props(block, cx),
            picture,
            artifact,
            table: self.table_row_props(block, window, cx),
            changed_by: self.changed_by(block, cx),
            rem_size: window.rem_size(),
        }
    }

    /// Makes the item of block `block` in `column`: the view of the block, which gets its
    /// props of this frame. The view draws again only when its props changed. The block that
    /// fills the window draws there, thus its item is empty.
    fn block_item(
        &self,
        block: usize,
        column: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.is_full(block, cx) {
            return column.into_any_element();
        }
        column
            .child(self.row_view(block, window, cx))
            .into_any_element()
    }

    /// The view of block `block`, with its props of this frame.
    pub(super) fn row_view(
        &self,
        block: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<BlockView> {
        let props = self.block_props(block, window, cx);
        let id = props.id;
        let existing = self.rows.borrow().get(&id).cloned();
        let row = match existing {
            Some(row) => {
                // A read first: an update of a view that does not change counts as a write,
                // and GPUI would draw the row again.
                if row.read(cx).props() != &props {
                    row.update(cx, |row, _| row.set_props(props));
                }
                row
            }
            None => {
                let (editor, editor_id) = (cx.weak_entity(), cx.entity_id());
                let (layouts, caret) = (self.layouts.clone(), self.caret_place.clone());
                let focus = self.focus.clone();
                let row =
                    cx.new(|_| BlockView::new(props, editor, editor_id, focus, (layouts, caret)));
                self.rows.borrow_mut().insert(id, row.clone());
                row
            }
        };
        // A row that GPUI draws from the last frame keeps the layouts of that frame, which are
        // still correct. A row that renders again puts its new layouts in place of these.
        let mut layouts = self.layouts.borrow_mut();
        for (block, layout) in row.read(cx).layouts() {
            layouts.insert(block, layout.clone());
        }
        drop(layouts);
        row
    }

    /// Makes item `index` of the list. The list calls it only for the items on the screen.
    pub(super) fn item(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.artifacts.pages.note_item();
        // The item fills the width of the list, and its content is in the centre, as wide as
        // the text column. `min_w_0` lets a long word wrap and not make the column wider.
        let column = div().flex_1().min_w_0().max_w(PAGE_TEXT_WIDTH);
        let block = self.shown.borrow().block(index);
        let content = match block {
            None => {
                let title = div()
                    .id("page-title")
                    .pb(TITLE_GAP)
                    .px(BLOCK_PADDING_X)
                    .font_family(Theme::global(cx).fonts().heading)
                    .text_size(TEXT_TITLE)
                    .line_height(LINE_TITLE)
                    .font_weight(WEIGHT_BOLD)
                    // The box is necessary: with two views next to each other, GPUI drew the second
                    // one below its place, and the first block covered the backlinks.
                    .child(div().child(self.title.clone()))
                    .children(self.backlinks.clone())
                    .test_support()
                    // The tests read the title from the label. An empty label means no title.
                    .aria_label(self.title.read(cx).value());
                match &self.under_title {
                    None => column.child(title).into_any_element(),
                    Some((view, focus)) => {
                        let focus = focus.clone();
                        // Tab in the title goes to the part under it.
                        let title = div().child(title).capture_action(
                            move |_: &IndentInline, window: &mut Window, cx: &mut App| {
                                cx.stop_propagation();
                                window.focus(&focus, cx);
                            },
                        );
                        // The part sends a key that goes above its first line up to here.
                        let title_input = self.title.focus_handle(cx);
                        let (up, back) = (title_input.clone(), title_input);
                        let part = div()
                            .pb(TITLE_GAP)
                            .on_action(move |_: &MoveUp, window: &mut Window, cx: &mut App| {
                                window.focus(&up, cx);
                            })
                            .on_action(
                                move |_: &OutdentInline, window: &mut Window, cx: &mut App| {
                                    window.focus(&back, cx);
                                },
                            )
                            .child(view.clone());
                        column.child(title).child(part).into_any_element()
                    }
                }
            }
            Some(block) => self.block_item(block, column, window, cx),
        };
        // The space above the title and the space after the last block are parts of the
        // items, not padding of the list. The list puts its padding inside the window edge, and
        // does not always draw a block that scrolls into it: the top block flickered.
        let rows = self.shown.borrow().len();
        // Two rows of a table meet, thus the lines of their cells make one grid.
        let document = self.note.read(cx).document();
        let table_row = |item| {
            let block = self.shown.borrow().block(item);
            block.is_some_and(|block| document.blocks()[block].kind() == BlockKind::TableRow)
        };
        let below = match table_row(index) && table_row(index + 1) {
            true => SPACE_NONE,
            false => space_below(index, rows),
        };
        // The item has the side padding of the page, thus the pointer stays on the item, and
        // the block handle stays, while it moves to the handle.
        div()
            .id(("page-item", index as u64))
            .when(index > 0, |this| this.group(BLOCK_GROUP))
            .w_full()
            .px(PAGE_MIN_SIDE_PADDING)
            .flex()
            .justify_center()
            .when(index == 0, |this| {
                // A preview in a panel has less room.
                this.pt(match self.backlinks {
                    Some(_) => PAGE_TITLE_TOP,
                    None => SPACE_2XL,
                })
            })
            // The table under the pointer shows its handles and its `+` bars.
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                this.hover_table(block, None, cx);
            }))
            // The space after the last block keeps it from the bottom of the window.
            .when(index > 0, |this| this.pb(below))
            // As in Notion, a mouse down in the space around the text of a block starts a drag
            // that selects blocks. As in TextEdit, a click in the space after the last block
            // also puts the caret at the end of the note.
            .when_some(block, |this, block| {
                this.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.start_margin_drag(block, window, cx);
                        if index == rows {
                            let end = Caret::document_end(this.note.read(cx).document());
                            this.move_to(end, false, false, cx);
                        }
                    }),
                )
                // A file from Finder that drops on a block adds a picture after it.
                .on_drop(cx.listener(move |this, paths: &ExternalPaths, _, cx| {
                    this.drop_files(block, paths, cx);
                }))
            })
            .child(content)
            .test_support()
            .into_any_element()
    }
}
