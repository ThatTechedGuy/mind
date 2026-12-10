//! What: the indent of the block of the caret: Tab makes it one level deeper, and ⇧Tab moves
//! it one level back.
//! Why: as in Notion, the user nests a block under the block before it with the keyboard
//! only, and its children go with it.
//! How: a method of `EditorView`. `mind_editor::outline` gives the op only when the rules of
//! the depth let it, thus Tab on the first block does nothing. The op is its own undo group.

use mind_editor::outline;

use super::*;

impl EditorView {
    /// Moves the block of the caret and its children `by` levels deeper, or back for a
    /// negative `by`. It does nothing when the rules of the depth do not let it. The caret
    /// stays.
    pub(super) fn indent(&mut self, by: i8, cx: &mut Context<Self>) {
        let Some(caret) = self.caret() else {
            return;
        };
        let document = self.note.read(cx).document();
        if let Some(op) = outline::indent(document, caret.block, by) {
            self.apply(vec![op], cx);
            cx.notify();
        }
    }
}
