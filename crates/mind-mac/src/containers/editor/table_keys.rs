//! What: This file is responsible for the keys that move in a table in the editor. They are Tab,
//! ⇧Tab, ↑ and ↓ past the edge of a cell, and ⌘A.
//! Why: a table moves as a spreadsheet does (decision 2 of Slice 5). The rules are in
//! `mind_editor::table`, thus the iPhone app gets the same rules. The view only knows where
//! each cell is on the screen.
//! How: methods of `EditorView`. Each one asks a rule of `mind_editor::table`, does its ops as
//! one undo group, and moves the caret. When the caret is not in a cell, each one gives the key
//! back, thus the key of a block runs. ↑ and ↓ into a row from outside the table go into the
//! cell under the x of the caret.

use mind_editor::table::{self, CellSelectAll};

use super::*;

impl EditorView {
    /// Tab in a cell, or ⇧Tab when `back` is true: the caret goes to the next cell, or to the
    /// cell before. Tab in the last cell adds a row. False when the caret is not in a cell.
    pub(super) fn cell_tab(&mut self, back: bool, cx: &mut Context<Self>) -> bool {
        let Some(caret) = self.caret() else {
            return false;
        };
        match table::tab(self.note.read(cx).document(), caret, back) {
            Some((ops, after)) => {
                self.apply_keys(ops, caret, after, cx);
                true
            }
            None => false,
        }
    }

    /// The block that ↓ goes to past the last line of block `block`, or ↑ past its first line
    /// when `down` is false, with the caret at `x`. In a cell, `table::line_target` gives it,
    /// and the view does its ops, such as a new paragraph below a table at the end of the page.
    /// With `extend`, as with Shift, nothing changes, thus the caret then goes to the end. Into
    /// a row of a table from outside, the caret goes into the cell under `x`.
    pub(super) fn line_block(
        &mut self,
        block: usize,
        down: bool,
        extend: bool,
        x: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let document = self.note.read(cx).document();
        if document.blocks()[block].kind() == BlockKind::TableCell {
            let (ops, target) = table::line_target(document, block, down)?;
            if extend && !ops.is_empty() {
                return None;
            }
            self.apply(ops, cx);
            return Some(target);
        }
        let next = match down {
            true => document.text_block_after(block),
            false => document.text_block_before(block),
        }?;
        if document.blocks()[next].kind() != BlockKind::TableCell {
            return Some(next);
        }
        let row = table::row_of(document, next);
        let layouts = self.layouts.borrow();
        let under = (row + 1..document.children_end(row))
            .find(|cell| layouts.get(cell).is_some_and(|l| l.bounds().right() > x));
        Some(under.unwrap_or(next))
    }

    /// ⌘A in a cell: first all the text of the cell, then the whole table. Out of a cell, all
    /// the text of the note.
    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selection else {
            return;
        };
        let document = self.note.read(cx).document();
        match table::select_all(document, selection) {
            Some(CellSelectAll::Text(text)) => self.select(text, false, cx),
            Some(CellSelectAll::Table(blocks)) => self.select_blocks(blocks, cx),
            None => {
                let all = Selection::all(document);
                self.select(all, false, cx);
            }
        }
    }
}
