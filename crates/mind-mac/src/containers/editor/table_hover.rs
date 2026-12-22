//! What: This file is responsible for the table under the pointer in the editor. It keeps the table,
//! the row, and the column that the pointer is on.
//! Why: the handles and the `+` bars draw only on the table under the pointer (step 5.3 of Slice
//! 5). The other tables draw nothing more, and a move of the pointer draws again only the rows
//! whose controls change.
//! How: each item of the list and each cell tell the editor where the pointer moves. The editor
//! keeps the ids of the table and of the row, thus an edit that moves the blocks does not move
//! the controls to another row. Only a change notifies the view. A move over the table block
//! keeps the row and the column, thus the pointer can go up to the column handle. A move over
//! another block, or out of the editor, hides the controls. A pointer on the edge of a column is
//! still in the editor, thus the edges stay for the press. During a drag of the edge of a
//! column, the controls and the edges stay.

use mind_editor::table;

use super::*;

/// The table under the pointer.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct TableHover {
    /// The table block.
    pub table: BlockId,
    /// The row under the pointer.
    pub row: Option<BlockId>,
    /// The column of the last cell under the pointer.
    pub column: Option<usize>,
}

impl EditorView {
    /// Tells the editor that the pointer moved over block `block`, or over the title or out of
    /// the editor for `None`. `column` is the column of the cell under the pointer.
    pub(super) fn hover_table(
        &mut self,
        block: Option<usize>,
        column: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        // The edges of the columns stay while a drag of one of them goes on.
        if self.resizes() {
            return;
        }
        let document = self.note.read(cx).document();
        let blocks = document.blocks();
        let kind = block.map(|block| blocks[block].kind());
        let (table, row) = match (block, kind) {
            (Some(block), Some(BlockKind::TableRow)) => {
                (self.table_of_row(block, document).map(|of| of.table), block)
            }
            (Some(cell), Some(BlockKind::TableCell { .. })) => {
                let row = table::row_of(document, cell);
                (self.table_of_row(row, document).map(|of| of.table), row)
            }
            (Some(block), Some(kind)) if kind.table().is_some() => (Some(block), 0),
            _ => (None, 0),
        };
        let hover = table.map(|table| {
            let id = blocks[table].id();
            let old = self.table_hover.filter(|old| old.table == id);
            TableHover {
                table: id,
                // The table block holds no row: the row of the last move stays.
                row: (row > table)
                    .then(|| blocks[row].id())
                    .or(old.and_then(|old| old.row)),
                column: column.or(old.and_then(|old| old.column)),
            }
        });
        if hover != self.table_hover {
            self.table_hover = hover;
            cx.notify();
        }
    }
}
