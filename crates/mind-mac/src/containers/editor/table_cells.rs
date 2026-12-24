//! What: This file is responsible for the keys on a range of cells of a table in the editor. ⇧ with
//! an arrow moves the range by one cell. Copy and cut give the cells as text with tabs, paste
//! puts such text into the cells, and Backspace and Delete remove whole rows and columns or clear
//! the cells.
//! Why: the user selects and copies cells as in a spreadsheet (step 5.5 of Slice 5). The rules
//! are in `mind_editor::table`, thus the iPhone app gets the same rules. The view only sends the
//! keys and shows the result.
//! How: a range of cells is the selection of the view when its anchor and its head are in two
//! cells of one table, thus a drag and ⇧-click make it with the code of the text. Each method
//! returns false when the key is not for cells, thus the key of the text runs. Each action is
//! one undo group. A paste can add rows and columns, and then the range holds the pasted cells.

use mind_editor::table::{self, CellStep};

use super::*;

impl EditorView {
    /// ⇧ with an arrow in a table: moves the head of the selection by one cell in `step`.
    /// False when the text keeps the key.
    pub(super) fn extend_cells(&mut self, step: CellStep, cx: &mut Context<Self>) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        match table::extend(self.note.read(cx).document(), selection, step) {
            Some(selection) => {
                self.select(selection, false, cx);
                true
            }
            None => false,
        }
    }

    /// ⌘C and ⌘X on a range of cells: puts the cells on the clipboard as text with tabs. With
    /// `cut`, it also clears them. False when the selection is not a range of cells.
    pub(super) fn copy_cells(&mut self, cut: bool, cx: &mut Context<Self>) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let Some(text) = table::copy(self.note.read(cx).document(), selection) else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if cut {
            self.clear_cells(cx);
        }
        true
    }

    /// ⌘V in a table: puts the cells of `text` into the cells from the caret or from the range
    /// of cells, and selects them. False when the text goes into the cell as text, or the
    /// selection is not in a table.
    pub(super) fn paste_cells(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let document = self.note.read(cx).document();
        let Some((ops, after)) = table::paste(document, selection, text) else {
            return false;
        };
        self.apply(ops, cx);
        self.select(after, false, cx);
        true
    }

    /// Backspace and Delete on a range of cells: removes the whole rows or the whole columns that
    /// it holds, as the menu does, else clears the cells. False when the selection is not a
    /// range of cells.
    pub(super) fn delete_cells(&mut self, cx: &mut Context<Self>) -> bool {
        let document = self.note.read(cx).document();
        let Some((ops, caret)) = self
            .selection
            .and_then(|selection| table::remove_whole(document, selection))
        else {
            return self.clear_cells(cx);
        };
        self.apply(ops, cx);
        self.move_to(caret, false, false, cx);
        true
    }

    /// Cut on a range of cells: removes the text of each cell, and the range stays. False when
    /// the selection is not a range of cells.
    pub(super) fn clear_cells(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(range) = self
            .selection
            .and_then(|selection| table::CellRange::of(self.note.read(cx).document(), selection))
        else {
            return false;
        };
        let document = self.note.read(cx).document();
        let ops = table::clear(document, range.cells(document));
        self.apply(ops, cx);
        cx.notify();
        true
    }
}
