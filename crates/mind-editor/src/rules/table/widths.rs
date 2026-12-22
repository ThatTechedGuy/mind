//! What: This file is responsible for the widths of the columns of a table. It gives a column the
//! width of a drag of its edge, in the limits of a width. It also makes a table as wide as the
//! page.
//! Why: a drag of the edge of a column and "Fit to page width" (step 5.7 of Slice 5) change the
//! widths in the table block. The Mac app and the iPhone app must keep the same limits and give
//! the same widths.
//! How: `with_width` rounds a width to the steps of the table, and keeps it between
//! `Table::MIN_WIDTH` and the largest width that one byte holds. `fit` shares the width of the
//! page between the columns in the proportion of their widths. It rounds a running sum, thus the
//! rounded widths add up to the width of the page. A column after the first 24 keeps the width
//! of a new column, thus `fit` takes that width from the page first. A change of the widths is
//! one `SetKinds` op on the table block: one undo, and one row in the database.

use crate::{Document, Op, Table};

use super::{
    columns::widths,
    grid::{columns_of, rows_of},
};

/// The values `values` with column `column` `width` pixels wide at 100% zoom, in the limits of a
/// width. A column after the first 24 has no width of its own, thus the values stay the same.
pub fn with_width(mut values: Table, column: usize, width: f32) -> Table {
    if let Some(steps) = values.widths.get_mut(column) {
        *steps = steps_of(width / Table::WIDTH_STEP);
    }
    values
}

/// The op that makes the columns of table `table` fill `page` pixels at 100% zoom, in the
/// proportion of their widths now. `None` when the widths stay the same, or the block is not a
/// table. A page that is too narrow for the smallest widths gives the smallest widths.
pub fn fit(document: &Document, table: usize, page: f32) -> Option<Op> {
    let values = document.blocks()[table].kind().table()?;
    let row = rows_of(document, table).next()?;
    let columns = columns_of(document, row);
    let kept = columns.min(Table::COLUMNS);
    let fixed: f32 = (kept..columns).map(|column| values.width(column)).sum();
    let total: f32 = (0..kept).map(|column| values.width(column)).sum();
    // The room of the kept columns, in steps.
    let room = ((page - fixed) / Table::WIDTH_STEP).max(0.);
    widths(document, table, |widths| {
        let (mut sum, mut before) = (0., 0.);
        for (column, steps) in widths.iter_mut().take(kept).enumerate() {
            sum += values.width(column);
            let end = (sum / total * room).round();
            *steps = steps_of(end - before);
            before = end;
        }
    })
}

/// A width of `steps` steps, rounded, in the limits of a width.
fn steps_of(steps: f32) -> u8 {
    let (min, max) = (f32::from(Table::MIN_WIDTH), f32::from(u8::MAX));
    // The clamp keeps the value in the range of a byte, thus the cast loses nothing.
    steps.round().clamp(min, max) as u8
}

#[cfg(test)]
mod tests {
    use super::{fit, with_width};
    use crate::{
        Block, BlockId, Document, Table,
        table::{TableAction, TablePart, edit, make},
    };

    #[test]
    fn a_drag_keeps_the_limits_and_fit_fills_the_page_in_proportion() {
        // A drag rounds to a step of 4 pixels, and stops at 48 and at 1,020 pixels.
        let narrow = with_width(Table::NEW, 1, 10.);
        assert_eq!((narrow.width(0), narrow.width(1)), (120., 48.));
        assert_eq!(with_width(Table::NEW, 0, 5000.).width(0), 1020.);
        assert_eq!(with_width(Table::NEW, 0, 201.).width(0), 200.);
        assert_eq!(with_width(Table::NEW, 30, 200.), Table::NEW);

        // A table of 3 columns of 120 pixels after a paragraph, and a page of 700 pixels: each
        // width alone rounds to 58 steps, which is 696 pixels. The running sum gives one column
        // 59 steps, thus the widths add up to 700 pixels.
        let text = |text: &str| Block::new(BlockId::new(), text.to_owned());
        let mut page = Document::new(vec![text("a/table")]);
        let (ops, _) = make(&page, 0, 1..7);
        ops.iter().for_each(|op| _ = page.apply(op));
        let (ops, _) = edit(&page, TablePart::Cell(3), TableAction::InsertRight, None).unwrap();
        ops.iter().for_each(|op| _ = page.apply(op));
        let op = fit(&page, 1, 700.).unwrap();
        page.apply(&op);
        let fitted = page.blocks()[1].kind().table().unwrap();
        assert_eq!(fitted.widths[..4], [58, 59, 58, Table::NEW_WIDTH]);
        // A second fit changes nothing.
        assert_eq!(fit(&page, 1, 700.), None);
    }
}
