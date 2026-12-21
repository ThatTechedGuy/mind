//! What: This file is responsible for the selection of whole blocks in the editor. It also has the
//! actions that change all the selected blocks. ⇧⌘↑ and ⇧⌘↓ move them. Backspace removes them.
//! Why: as in Notion, the user selects many blocks with the keyboard or with a drag in the
//! page margin, and then changes all of them with one action.
//! How: the view keeps a `BlockSelection` and no caret while blocks are selected. Esc selects
//! the block of the caret, and Esc again ends the selection. ⇧↑ and ⇧↓ move its head. A
//! mouse down in the space around the text column starts a margin drag, and each move selects
//! from the block of the mouse down to the block under the pointer. Tab, ⇧Tab, Turn into, and
//! a drag of a handle read `selected_range`. Each action is one undo group, because GPUI ends
//! the action after the event. A move keeps the same blocks selected at their new place. A
//! new caret ends the selection.

use mind_editor::{BlockSelection, outline};

use super::*;

impl EditorView {
    /// Esc: selects the block of the caret, or ends the block selection. Returns false when
    /// it did nothing, thus the side peek can use Esc. In a cell of a table, the selection
    /// starts at the row of the cell, and holds all the table.
    pub(super) fn escape_blocks(&mut self, cx: &mut Context<Self>) -> bool {
        if self.block_selection.take().is_some() {
            cx.notify();
            return true;
        }
        let Some(caret) = self.caret() else {
            return false;
        };
        let row = self.note.read(cx).document().shown_block(caret.block);
        self.select_blocks(BlockSelection::block(row), cx);
        true
    }

    /// Selects the blocks of `selection`, removes the caret, and scrolls the head onto the
    /// screen.
    pub(super) fn select_blocks(&mut self, selection: BlockSelection, cx: &mut Context<Self>) {
        self.selection = None;
        self.marked = None;
        self.slash = None;
        self.reveal
            .set(Some(self.shown.borrow().item(selection.head)));
        self.block_selection = Some(selection);
        cx.notify();
    }

    /// The indexes of the selected blocks, with their children.
    pub(super) fn selected_range(&self, cx: &App) -> Option<Range<usize>> {
        let document = self.note.read(cx).document();
        Some(self.block_selection?.range(document))
    }

    /// The blocks that an action on block `block` changes: the selected blocks when `block`
    /// is one of them, or else `block` with its children.
    pub(super) fn blocks_of(&self, block: usize, cx: &App) -> Range<usize> {
        let document = self.note.read(cx).document();
        self.selected_range(cx)
            .filter(|range| range.contains(&block))
            .unwrap_or_else(|| outline::with_children(document, block))
    }

    /// ⇧↑ and ⇧↓: moves the head of the block selection. Returns false when no block is
    /// selected, thus the keys select text.
    pub(super) fn extend_blocks(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let Some(selection) = self.block_selection else {
            return false;
        };
        let selection = selection.extend(down, self.note.read(cx).document());
        self.select_blocks(selection, cx);
        true
    }

    /// ⇧⌘↑ and ⇧⌘↓: moves the selected blocks past the block above or below them.
    pub(super) fn move_blocks(&mut self, down: bool, cx: &mut Context<Self>) {
        let (Some(selection), Some(range)) = (self.block_selection, self.selected_range(cx)) else {
            return;
        };
        let document = self.note.read(cx).document();
        if let Some(op) = outline::move_step(document, range.clone(), down) {
            self.move_selected(op, selection, range.start, cx);
        }
    }

    /// Does `op`, a move of the blocks of `selection`, which started at index `start`, and
    /// keeps the same blocks selected at their new place.
    pub(super) fn move_selected(
        &mut self,
        op: Op,
        selection: BlockSelection,
        start: usize,
        cx: &mut Context<Self>,
    ) {
        let by = cx.entity_id();
        let at = self
            .note
            .update(cx, |note, cx| note.edit(op.clone(), by, cx));
        self.show_edit(&op, at, cx);
        let place = |index: usize| at + index - start;
        self.select_blocks(
            BlockSelection {
                anchor: place(selection.anchor),
                head: place(selection.head),
            },
            cx,
        );
    }

    /// Backspace: removes the selected blocks, and puts the caret at the block before them.
    /// Returns false when no block is selected.
    pub(super) fn remove_blocks(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(range) = self.selected_range(cx) else {
            return false;
        };
        self.block_selection = None;
        let ops = outline::remove(self.note.read(cx).document(), range.clone());
        let last = ops.last().cloned();
        self.apply(ops, cx);
        if let Some(op) = last {
            let caret = Caret::end_of(&op, range.start, self.note.read(cx).document());
            self.move_to(caret, false, false, cx);
        }
        true
    }

    /// Starts a drag in the page margin at block `block`. It ends the block selection, and
    /// the editor takes the keyboard focus.
    pub(super) fn start_margin_drag(
        &mut self,
        block: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.block_selection = None;
        self.margin_drag = Some((block, window.mouse_position().y));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Follows the pointer of a margin drag. `drag_scroll` scrolls the page at its edges.
    pub(super) fn follow_margin_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some((anchor, _)) = self.margin_drag else {
            return;
        };
        if !event.dragging() {
            self.margin_drag = None;
            return;
        }
        self.margin_drag = Some((anchor, event.position.y));
        self.select_to_pointer(cx);
    }

    /// Selects the blocks from the start of the margin drag to the block under the pointer.
    pub(super) fn select_to_pointer(&mut self, cx: &mut Context<Self>) {
        let Some((anchor, y)) = self.margin_drag else {
            return;
        };
        let head = self.block_at(y).unwrap_or(anchor);
        let selection = BlockSelection { anchor, head };
        if self.block_selection != Some(selection) {
            self.select_blocks(selection, cx);
        }
    }

    /// Ends the margin drag at a mouse up.
    pub(super) fn end_margin_drag(&mut self) {
        self.margin_drag = None;
    }

    /// The block on the screen at `y`: the first block whose item goes below `y`, or the
    /// last block on the screen. `None` when no block is on the screen.
    fn block_at(&self, y: Pixels) -> Option<usize> {
        let shown = self.shown.borrow();
        let first = self.list.logical_scroll_top().item_ix.max(1);
        let bottom = self.list.viewport_bounds().bottom();
        let mut found = None;
        for item in first..=shown.len() {
            let Some(bounds) = self.list.bounds_for_item(item) else {
                break;
            };
            found = shown.block(item);
            if y < bounds.bottom() || bounds.bottom() > bottom {
                break;
            }
        }
        found
    }
}
