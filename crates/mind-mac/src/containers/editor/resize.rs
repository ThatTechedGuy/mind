//! What: This file is responsible for the drag of the edge of a block. The drag sets the width of
//! a picture, the height of the page of an artifact, or the width of a column of a table.
//! Why: each size is in the kind of the block, thus a drag ends in one `SetKinds` op: the
//! database keeps it, each view of the note shows it, and ⌘Z gives the old size in one step. The
//! kinds share one drag, thus a change to the drag changes all of them.
//! How: the edge carries `ResizeBlock`, the view, the block, and the column of a table. Each move
//! gives the view the size under the pointer, and the view keeps it in pixels at 100% zoom in
//! `BlockResize`. `resized` gives the row the kind with that size, thus only the rows of that
//! block draw again during the drag. `BlockKind::with_size` keeps the size of a picture or an
//! artifact in the limits of the kind, and `table::with_width` keeps the width of a column in
//! the limits of a column. A mouse up in the editor gives the block the new size, and a mouse up
//! outside it gives the old size back.

use gpui_kit::{Div, EntityId, MouseUpEvent, Stateful, WeakEntity};

use mind_editor::table;

use super::*;
use crate::{components::OnPick, theme::REM_SIZE};

/// The value that a drag of the edge of a block carries: the view, the block, and the column.
/// Two views of one note get the same drag, thus each view follows only its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ResizeBlock {
    /// The view of the edge.
    pub view: EntityId,
    /// The block of the edge.
    pub block: BlockId,
    /// The column of the edge in a table, or 0 for a picture or an artifact.
    pub column: usize,
}

/// A drag of the edge of a block, while it goes on.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct BlockResize {
    /// The block of the edge.
    block: BlockId,
    /// The column of the edge in a table, or 0 for a picture or an artifact.
    column: usize,
    /// The size under the pointer, in pixels at 100% zoom.
    size: f32,
}

/// The callback that gives `editor` each move of the drag `drag` of the edge of a block.
pub(super) fn on_resize(editor: &WeakEntity<EditorView>, drag: ResizeBlock) -> OnPick<Pixels> {
    let editor = editor.clone();
    Rc::new(move |size, window, cx| {
        let _ = editor.update(cx, |editor, cx| editor.resize_block(drag, size, window, cx));
    })
}

/// `kind` with the size `size` from a drag of an edge, in pixels at 100% zoom: the width of
/// column `column` of a table, the width of a picture, or the height of the page of an artifact.
fn sized(kind: BlockKind, column: usize, size: f32) -> BlockKind {
    match kind.table() {
        Some(values) => BlockKind::Table(table::with_width(values, column, size)),
        None => kind.with_size(size),
    }
}

impl EditorView {
    /// The kind of block `id`, which has the kind `kind` in the document: with the size under
    /// the pointer during a drag of its edge, or else `kind`.
    pub(super) fn resized(&self, id: BlockId, kind: BlockKind) -> BlockKind {
        match self.block_resize.filter(|resize| resize.block == id) {
            Some(resize) => sized(kind, resize.column, resize.size),
            None => kind,
        }
    }

    /// True while a drag of an edge goes on.
    pub(super) fn resizes(&self) -> bool {
        self.block_resize.is_some()
    }

    /// Follows the drag `drag` of the edge of a block to the size `size` along the edge. The
    /// cells of a column all follow the drag of its edge, thus only a change draws again.
    fn resize_block(
        &mut self,
        drag: ResizeBlock,
        size: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = f32::from(size) / f32::from(window.rem_size()) * f32::from(REM_SIZE);
        let (block, column) = (drag.block, drag.column);
        let resize = Some(BlockResize {
            block,
            column,
            size,
        });
        if self.block_resize != resize {
            self.block_resize = resize;
            cx.notify();
        }
    }

    /// Ends the drag of the edge of a block. With `keep`, the block gets the new size in one
    /// `SetKinds` op.
    fn end_block_resize(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(resize) = self.block_resize.take() else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        let Some(index) = document.index_of(resize.block).filter(|_| keep) else {
            return;
        };
        let kind = document.blocks()[index].kind();
        let new = sized(kind, resize.column, resize.size);
        if new != kind {
            self.set_kind(index, new, cx);
        }
    }

    /// Adds the listeners of a drag of the edge of a block to the editor element. A mouse up in
    /// the editor keeps the new size, and a mouse up outside it gives the old size back.
    pub(super) fn follow_block_resize(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_block_resize(true, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_block_resize(false, cx)),
            )
    }
}
