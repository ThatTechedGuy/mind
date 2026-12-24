//! What: This file is responsible for the rules of a table. It gives the table of a row or of a
//! cell, and it holds the rules that make a table, the rules of the keys in a cell, and the rules
//! of the table menu.
//! Why: a table is blocks in the flat page (decision 1 of Slice 5): a table block, its rows one
//! level deeper, and the cells of each row one more level deeper. The Mac app and the iPhone app
//! must read and change this shape in the same way, thus the views ask these rules and draw.
//! How: `make` makes a new table. `grid` finds the rows and the columns, and adds a row. `keys`
//! holds Tab, Enter, ↑, ↓, and ⌘A in a cell. `menu` holds the table menu, `rows` and `columns` its
//! actions on rows and columns, and `sort` its sort of the rows. `range` finds the range of cells
//! that a selection holds, `cells` copies, clears, and fills many cells, `tsv` writes and reads
//! cells as text with tabs, and `paste` puts such text into a table. `moves` moves a row or a
//! column with a drag of its handle, and `grow` adds rows and columns with a drag of the corner
//! of the table. `widths` gives a column the width of a drag of its edge, and makes a table as
//! wide as the page. Each row of a table has the
//! same number of cells. `table_of` walks back to the table block, because tables are not in other
//! tables. The other rules keep a table whole with the kind: a part of a table keeps its kind in
//! Turn into, and the rules of the keys, the depth, and the selections refuse an edit that would
//! move a row or a cell, join two cells, or put another block into a table.

mod cells;
mod columns;
mod grid;
mod grow;
mod keys;
mod make;
mod menu;
mod moves;
mod paste;
mod range;
mod rows;
mod sort;
pub mod tsv;
mod widths;

pub use cells::{clear, copy, fill};
pub use grid::{columns_of, row_of, rows_of};
pub use grow::{added, grow};
pub use keys::{CellSelectAll, enter, line_target, select_all, tab};
pub use make::make;
pub use menu::{TableAction, TablePart, edit, remove_whole};
pub use moves::{drop_gap, move_column, move_row};
pub use paste::paste;
pub use range::{CellRange, CellStep, cells_of, extend, pick};
pub use widths::{fit, with_width};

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
    use super::{TableAction, TablePart, edit, make, tab, table_of};
    use crate::{
        AssetId, Block, BlockId, BlockKind, BlockSelection, Caret, Document, Op, Picture,
        Selection, Spans, Table, block_keys, outline, pictures,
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
        let (row, cell) = ((BlockKind::TableRow, 1), (BlockKind::CELL, 2));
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
        // A block that a drag drops after the table goes next to it, not into it.
        assert_eq!(outline::drop_depths(&page, 0..1, 11), Some(0..=0));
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

    #[test]
    fn edits_next_to_a_nested_table_keep_it_whole() {
        // "a", "b" one level under it, a table under "b", and "c" after the table, under "b".
        let block = |text: &str, depth| {
            Block::new(BlockId::new(), text.to_owned()).with_kind(BlockKind::Paragraph, depth)
        };
        let blocks = vec![block("a", 0), block("b", 1), block("", 2), block("c", 2)];
        let mut page = Document::new(blocks);
        let (ops, _) = make(&page, 2, 0..0);
        ops.iter().for_each(|op| _ = page.apply(op));
        // ⇧Tab on the table would make "c" a row of it: nothing changes.
        assert_eq!(outline::indent(&page, 2..12, -1), None);
        // A delete from "a" to "b" moves the table and "c" up by the same amount.
        let over = Selection {
            anchor: Caret::new(0, 1),
            head: Caret::new(1, 0),
        };
        over.delete(&page)
            .unwrap()
            .iter()
            .for_each(|op| _ = page.apply(op));
        let depths: Vec<_> = page.blocks().iter().map(Block::depth).collect();
        assert_eq!(depths, [0, 1, 2, 3, 3, 2, 3, 3, 2, 3, 3, 1]);
    }

    /// The texts of the blocks of `page`.
    fn texts(page: &Document) -> Vec<&str> {
        page.blocks().iter().map(|block| block.text()).collect()
    }

    /// The page of `page`, with the text "a" to "f" in the cells, row by row.
    fn filled() -> Document {
        let mut page = page();
        for (cell, text) in [(3, "a"), (4, "b"), (6, "c"), (7, "d"), (9, "e"), (10, "f")] {
            let block = page.blocks()[cell].id();
            let (text, spans) = (text.to_owned(), Spans::default());
            page.apply(&Op::InsertText {
                block,
                at: 0,
                text,
                spans,
            });
        }
        page
    }

    #[test]
    fn the_table_menu_changes_columns_in_one_op_with_an_exact_undo() {
        // The cells "a" to "f", and a first column 160 px wide.
        let mut page = filled();
        let mut wide = Table::NEW;
        wide.widths[0] = 40;
        let from = vec![page.blocks()[1].kind()];
        let (block, to) = (page.blocks()[1].id(), vec![BlockKind::Table(wide)]);
        page.apply(&Op::SetKinds { block, from, to });
        let original = page.clone();

        // Insert left on "c": one new cell in each row, and the widths move right.
        let (ops, caret) = edit(&page, TablePart::Cell(6), TableAction::InsertLeft, None).unwrap();
        for op in &ops {
            page.apply(op);
        }
        assert_eq!(caret, Some(Caret::new(7, 0)));
        let grid = [
            "", "", "", "a", "b", "", "", "c", "d", "", "", "e", "f", "b",
        ];
        assert_eq!(texts(&page)[1..], grid);
        assert_eq!(
            page.blocks()[1].kind().table().unwrap().widths[..2],
            [30, 40]
        );
        // A caret of another view in "e" stays in "e".
        let e = Caret::new(9, 1).after(&ops[0], 1, &page);
        assert_eq!(e, Caret::new(12, 1));
        for op in ops.iter().rev() {
            page.apply(&op.inverse());
        }
        assert_eq!(page, original);

        // Delete column on "b": the caret goes to the cell before. A caret of another view in
        // "d", which went, goes to "c".
        let (ops, caret) =
            edit(&page, TablePart::Column(4), TableAction::DeleteColumn, None).unwrap();
        for op in &ops {
            page.apply(op);
        }
        assert_eq!(caret, Some(Caret::new(3, 0)));
        assert_eq!(texts(&page), ["a", "", "", "a", "", "c", "", "e", "b"]);
        assert_eq!(Caret::new(7, 1).after(&ops[0], 1, &page), Caret::new(5, 0));
        // The last column, and then the last row, remove the table.
        let (ops, caret) =
            edit(&page, TablePart::Cell(5), TableAction::DeleteColumn, None).unwrap();
        let mut one_column = page.clone();
        for op in &ops {
            page.apply(op);
        }
        assert_eq!(
            (texts(&page), caret),
            (vec!["a", "b"], Some(Caret::new(0, 0)))
        );
        for row in [2, 2] {
            let (ops, _) = edit(
                &one_column,
                TablePart::Row(row),
                TableAction::DeleteRow,
                None,
            )
            .unwrap();
            ops.iter().for_each(|op| _ = one_column.apply(op));
        }
        assert_eq!(texts(&one_column), ["a", "", "", "e", "b"]);
    }

    #[test]
    fn delete_on_a_range_of_cells_removes_all_its_rows_or_columns() {
        let range = |anchor, head| {
            Some(Selection {
                anchor: Caret::new(anchor, 0),
                head: Caret::new(head, 0),
            })
        };
        // A range from "a" to "d": Delete row on "d" removes the rows of "a" and "c" in one
        // op, and the caret goes into the row of "e".
        let mut page = filled();
        let original = page.clone();
        let delete = TableAction::DeleteRow;
        let (ops, caret) = edit(&page, TablePart::Cell(7), delete, range(3, 7)).unwrap();
        assert_eq!((ops.len(), caret), (1, Some(Caret::new(4, 0))));
        ops.iter().for_each(|op| _ = page.apply(op));
        assert_eq!(texts(&page), ["a", "", "", "e", "f", "b"]);
        page.apply(&ops[0].inverse());
        assert_eq!(page, original);

        // In 3 columns, a range from "b" to the cell after "d": Delete column removes the two
        // columns at the right, and ⌘Z gives them back.
        let (ops, _) = edit(&page, TablePart::Cell(4), TableAction::InsertRight, None).unwrap();
        ops.iter().for_each(|op| _ = page.apply(op));
        let three = page.clone();
        let delete = TableAction::DeleteColumn;
        let (ops, caret) = edit(&page, TablePart::Cell(4), delete, range(4, 9)).unwrap();
        assert_eq!(caret, Some(Caret::new(3, 0)));
        ops.iter().for_each(|op| _ = page.apply(op));
        assert_eq!(texts(&page), ["a", "", "", "a", "", "c", "", "e", "b"]);
        ops.iter()
            .rev()
            .for_each(|op| _ = page.apply(&op.inverse()));
        assert_eq!(page, three);
    }

    #[test]
    fn duplicate_on_a_range_of_cells_copies_all_its_rows_or_columns() {
        // "a" to "f", with a first column 160 px wide, and a range from "a" to "d".
        let mut page = filled();
        let mut wide = Table::NEW;
        wide.widths[0] = 40;
        let from = vec![page.blocks()[1].kind()];
        let (block, to) = (page.blocks()[1].id(), vec![BlockKind::Table(wide)]);
        page.apply(&Op::SetKinds { block, from, to });
        let original = page.clone();
        let range = Some(Selection {
            anchor: Caret::new(3, 0),
            head: Caret::new(7, 0),
        });
        let rows = ["", "a", "b", "", "c", "d"];
        let duplicated_rows = [&rows[..], &rows[..], &["", "e", "f"]].concat();
        let columns = [
            "", "a", "b", "a", "b", "", "c", "d", "c", "d", "", "e", "f", "e", "f",
        ];
        for (action, want, caret) in [
            (TableAction::DuplicateRow, duplicated_rows, 9),
            (TableAction::DuplicateColumn, columns.to_vec(), 5),
        ] {
            // The menu is on "a", the first cell of the range.
            let (ops, after) = edit(&page, TablePart::Cell(3), action, range).unwrap();
            ops.iter().for_each(|op| _ = page.apply(op));
            assert_eq!(texts(&page)[2..page.blocks().len() - 1], want);
            assert_eq!(after, Some(Caret::new(caret, 0)));
            if action == TableAction::DuplicateColumn {
                let widths = page.blocks()[1].kind().table().unwrap().widths;
                assert_eq!(widths[..5], [40, 30, 40, 30, 30]);
            }
            ops.iter()
                .rev()
                .for_each(|op| _ = page.apply(&op.inverse()));
            assert_eq!(page, original);
        }
    }
}
