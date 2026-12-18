//! What: This file is responsible for the drag of the edge of a block. The drag sets the width of
//! a picture or the height of the page of an artifact.
//! Why: both sizes are in the kind of the block, thus a drag ends in one `SetKinds` op: the
//! database keeps it, each view of the note shows it, and ⌘Z gives the old size in one step. The
//! two kinds share one drag, thus a change to the drag changes both.
//! How: the edge carries `ResizeBlock`, the view and the block. Each move gives the view the size
//! under the pointer, and the view keeps it in pixels at 100% zoom in `BlockResize`. `resized`
//! gives the row the kind with that size, thus only that row draws again during the drag.
//! `BlockKind::with_size` keeps the size in the limits of the kind. A mouse up in the editor
//! gives the block the new size, and a mouse up outside it gives the old size back.

use gpui_kit::{Div, EntityId, MouseUpEvent, Stateful, WeakEntity};

use super::*;
use crate::{components::OnPick, theme::REM_SIZE};

/// The value that a drag of the edge of a block carries: the view and the block. Two views of
/// one note get the same drag, thus each view follows only its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ResizeBlock {
    /// The view of the edge.
    pub view: EntityId,
    /// The block of the edge.
    pub block: BlockId,
}

/// A drag of the edge of a block, while it goes on.
#[derive(Clone, Copy)]
pub(super) struct BlockResize {
    /// The block of the edge.
    block: BlockId,
    /// The size under the pointer, in pixels at 100% zoom.
    size: f32,
}

/// The callback that gives `editor` each move of the drag of the edge of block `block`.
pub(super) fn on_resize(editor: &WeakEntity<EditorView>, block: BlockId) -> OnPick<Pixels> {
    let editor = editor.clone();
    Rc::new(move |size, window, cx| {
        let _ = editor.update(cx, |editor, cx| {
            editor.resize_block(block, size, window, cx)
        });
    })
}

impl EditorView {
    /// The kind of block `id`, which has the kind `kind` in the document: with the size under
    /// the pointer during a drag of its edge, or else `kind`.
    pub(super) fn resized(&self, id: BlockId, kind: BlockKind) -> BlockKind {
        match self.block_resize.filter(|resize| resize.block == id) {
            Some(resize) => kind.with_size(resize.size),
            None => kind,
        }
    }

    /// Follows a drag of the edge of block `block` to the size `size` along the edge.
    fn resize_block(
        &mut self,
        block: BlockId,
        size: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = f32::from(size) / f32::from(window.rem_size()) * f32::from(REM_SIZE);
        self.block_resize = Some(BlockResize { block, size });
        cx.notify();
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
        let new = kind.with_size(resize.size);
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
