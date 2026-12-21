//! What: This file is responsible for the rules of a table. It gives the table of a row or of a
//! cell, and it holds the rules that make a table and the rules of the keys in a cell.
//! Why: a table is blocks in the flat page (decision 1 of Slice 5): a table block, its rows one
//! level deeper, and the cells of each row one more level deeper. The Mac app and the iPhone app
//! must read and change this shape in the same way, thus the views ask these rules and draw.
//! How: `make` makes a new table. `grid` finds the rows and the columns, and adds a row. `keys`
//! holds Tab, Enter, ↑, ↓, and ⌘A in a cell. `table_of` walks back to the table block, because
//! tables are not in other tables. The other rules keep a table whole with the kind: a part of a table keeps
//! its kind in Turn into, and the rules of the keys, the depth, and the selections refuse an
//! edit that would move a row or a cell, join two cells, or put another block into a table.

mod grid;
mod keys;
mod make;

pub use grid::row_of;
pub use keys::{CellSelectAll, enter, line_target, select_all, tab};
pub use make::make;

use crate::Document;

/// The index of the table block of block `index`, or `None` when the block is not a part of a
/// table. A table block is its own table.
pub fn table_of(document: &Document, index: usize) -> Option<usize> {
    let blocks = document.blocks();
    if !blocks[index].kind().is_table() {
        return None;
    }
    blocks[..=index]
        .iter()
        .rposition(|block| block.kind().table().is_some())
}

#[cfg(test)]
mod tests {
    use super::{make, tab, table_of};
    use crate::{
        AssetId, Block, BlockId, BlockKind, BlockSelection, Caret, Document, Picture, Selection,
        Table, block_keys, outline, pictures,
    };

    /// A paragraph "a", a new table after it, and a paragraph "b".
    fn page() -> Document {
        let text = |text: &str| Block::new(BlockId::new(), text.to_owned());
        let mut page = Document::new(vec![text("a/table"), text("b")]);
        let (ops, caret) = make(&page, 0, 1..7);
        for op in &ops {
            page.apply(op);
        }
        assert_eq!(caret, Caret::new(3, 0));
        page
    }

    #[test]
    fn a_new_table_has_2_columns_and_3_rows_and_stays_whole() {
        let page = page();
        let kinds: Vec<_> = page
            .blocks()
            .iter()
            .map(|b| (b.kind(), b.depth()))
            .collect();
        let (row, cell) = ((BlockKind::TableRow, 1), (BlockKind::TableCell, 2));
        let mut want = vec![(BlockKind::Paragraph, 0), (BlockKind::Table(Table::NEW), 0)];
        want.extend([row, cell, cell].repeat(3));
        want.push((BlockKind::Paragraph, 0));
        assert_eq!(kinds, want);
        assert_eq!(table_of(&page, 6), Some(1));
        assert_eq!(table_of(&page, 0), None);

        // Backspace at the start of a cell changes nothing.
        let none = Some((Vec::new(), Caret::new(4, 0)));
        assert_eq!(
            block_keys::backspace_at_start(&page, Caret::new(4, 0)),
            none
        );
        // The caret walks the cells in the order of reading, and Enter goes down a column.
        assert_eq!(page.text_block_after(4), Some(6));
        assert_eq!(page.text_block_before(6), Some(4));
        let below = Some((Vec::new(), Caret::new(7, 0)));
        assert_eq!(block_keys::enter(&page, Caret::new(4, 0)), below);
        // Tab in the last cell, and Enter in the last row, add one row after the last row.
        let (ops, caret) = tab(&page, Caret::new(10, 0), false).unwrap();
        assert_eq!((ops.len(), caret), (1, Caret::new(12, 0)));
        let (ops, caret) = block_keys::enter(&page, Caret::new(10, 0)).unwrap();
        assert_eq!((ops.len(), caret), (1, Caret::new(13, 0)));
        // A cell or a row does not move or indent, and no block goes into the table.
        assert_eq!(outline::indent(&page, 4..5, 1), None);
        assert_eq!(outline::indent(&page, 5..8, -1), None);
        assert_eq!(outline::drop_depths(&page, 11..12, 5), None);
        assert_eq!(outline::move_to(&page, 11..12, 11, 1), None);
        // A text selection from one cell to the next removes nothing, and a paste in a cell
        // keeps one line.
        let over = Selection {
            anchor: Caret::new(3, 0),
            head: Caret::new(4, 0),
        };
        assert_eq!(over.delete(&page), None);
        let (ops, caret) = Selection::caret(Caret::new(3, 0))
            .paste("x\r\ny", &page)
            .unwrap();
        assert_eq!((ops.len(), caret), (1, Caret::new(3, 3)));
        // A block selection in the table holds all of it, and Turn into keeps its kinds.
        let rows = BlockSelection::block(5);
        assert_eq!(rows.range(&page), 1..11);
        assert_eq!(rows.turn_into(&page, BlockKind::Heading1), None);
        // A picture for a cell goes after the table.
        let picture = Picture::new(AssetId::new(), (1, 1));
        assert_eq!(pictures::place(&page, 3, picture).1, 11);
    }
}
