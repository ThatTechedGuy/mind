//! What: This file is responsible for the click on the chevron of a toggle or a toggle heading.
//! The click opens or closes it.
//! Why: the open state is in the kind of the block (decision 1 of Slice 4). Thus the click is a
//! `SetKinds` op: the database keeps it, each view of the note shows it, and ⌘Z takes it back.
//! How: one method of `EditorView`. It sends the op through `set_kind`, and `show_edit` adds or
//! removes the rows of the children. A caret in a child that the click hides goes to the end
//! of the toggle line, thus the caret is never in a hidden block.

use mind_editor::outline;

use super::*;

impl EditorView {
    /// Opens toggle `block`, or closes it, as a click on its chevron does. The block can also
    /// be a toggle heading.
    pub(super) fn toggle_open(&mut self, block: usize, cx: &mut Context<Self>) {
        let document = self.note.read(cx).document();
        let kind = document.blocks()[block].kind();
        let Some(open) = kind.open() else {
            return;
        };
        let children = block + 1..outline::children_end(document, block);
        let end = document.blocks()[block].text().len();
        self.set_kind(block, kind.with_open(!open), cx);
        let hides_caret = self.selection.is_some_and(|s| {
            children.contains(&s.head.block) || children.contains(&s.anchor.block)
        });
        if open && hides_caret {
            self.move_to(Caret::new(block, end), false, false, cx);
        }
    }
}
