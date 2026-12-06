//! The table block: a simple Markdown table that the user changes as a grid (PRD E9).

use std::error::Error;
use std::fmt;

use crate::contract::inlines::InlineText;

/// The alignment of the cells in one column of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TableColumnAlignment {
    /// The file gives no alignment: `---`.
    #[default]
    NotSet,
    /// The cells align to the left: `:---`.
    Left,
    /// The cells align to the centre: `:---:`.
    Center,
    /// The cells align to the right: `---:`.
    Right,
}

/// A table with one header row and zero or more rows.
///
/// The table has one column or more. Each row has one cell for each column.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Table {
    header_cells: Vec<InlineText>,
    column_alignments: Vec<TableColumnAlignment>,
    rows: Vec<Vec<InlineText>>,
}

impl Table {
    /// Makes a table.
    ///
    /// # Errors
    ///
    /// Returns an error if the table has no column, or if the alignments or a row do not have
    /// one entry for each header cell.
    pub fn new(
        header_cells: Vec<InlineText>,
        column_alignments: Vec<TableColumnAlignment>,
        rows: Vec<Vec<InlineText>>,
    ) -> Result<Self, InvalidTableShape> {
        let column_count = header_cells.len();
        if column_count == 0 {
            return Err(InvalidTableShape::NoColumns);
        }
        if column_alignments.len() != column_count {
            return Err(InvalidTableShape::WrongAlignmentCount {
                column_count,
                alignment_count: column_alignments.len(),
            });
        }
        for (row_index, row) in rows.iter().enumerate() {
            if row.len() != column_count {
                return Err(InvalidTableShape::WrongCellCount {
                    row_index,
                    column_count,
                    cell_count: row.len(),
                });
            }
        }
        Ok(Self {
            header_cells,
            column_alignments,
            rows,
        })
    }

    /// Returns the number of columns.
    pub fn column_count(&self) -> usize {
        self.header_cells.len()
    }

    /// Returns the cells of the header row.
    pub fn header_cells(&self) -> &[InlineText] {
        &self.header_cells
    }

    /// Returns the alignment of each column.
    pub fn column_alignments(&self) -> &[TableColumnAlignment] {
        &self.column_alignments
    }

    /// Returns the rows below the header row. Each row is a list of cells.
    pub fn rows(&self) -> &[Vec<InlineText>] {
        &self.rows
    }
}

/// The error for cells that do not make a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvalidTableShape {
    /// The header row has no cell.
    NoColumns,
    /// The number of alignments is not the number of columns.
    WrongAlignmentCount {
        /// The number of header cells.
        column_count: usize,
        /// The number of alignments.
        alignment_count: usize,
    },
    /// A row does not have one cell for each column.
    WrongCellCount {
        /// The position of the row below the header row. The first row is 0.
        row_index: usize,
        /// The number of header cells.
        column_count: usize,
        /// The number of cells in the row.
        cell_count: usize,
    },
}

impl fmt::Display for InvalidTableShape {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoColumns => formatter.write_str("the table has no column"),
            Self::WrongAlignmentCount {
                column_count,
                alignment_count,
            } => write!(
                formatter,
                "the table has {column_count} columns and {alignment_count} alignments"
            ),
            Self::WrongCellCount {
                row_index,
                column_count,
                cell_count,
            } => write!(
                formatter,
                "the table has {column_count} columns and row {row_index} has {cell_count} cells"
            ),
        }
    }
}

impl Error for InvalidTableShape {}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(texts: &[&str]) -> Vec<InlineText> {
        texts
            .iter()
            .map(|text| InlineText::from_plain_text(text))
            .collect()
    }

    #[test]
    fn table_keeps_its_cells_and_alignments() {
        let alignments = vec![TableColumnAlignment::Left, TableColumnAlignment::NotSet];
        let table = Table::new(
            cells(&["Name", "Age"]),
            alignments.clone(),
            vec![cells(&["Ada", "36"]), cells(&["Grace", "85"])],
        )
        .unwrap();
        assert_eq!(table.column_count(), 2);
        assert_eq!(table.header_cells()[1].text(), "Age");
        assert_eq!(table.column_alignments(), alignments);
        assert_eq!(table.rows()[1][0].text(), "Grace");
    }

    #[test]
    fn table_can_have_no_rows() {
        let table = Table::new(cells(&["Name"]), vec![TableColumnAlignment::NotSet], vec![]);
        assert!(table.unwrap().rows().is_empty());
    }

    #[test]
    fn table_refuses_a_shape_that_is_not_a_grid() {
        assert_eq!(
            Table::new(vec![], vec![], vec![]).unwrap_err(),
            InvalidTableShape::NoColumns
        );
        assert_eq!(
            Table::new(cells(&["A", "B"]), vec![TableColumnAlignment::Left], vec![]).unwrap_err(),
            InvalidTableShape::WrongAlignmentCount {
                column_count: 2,
                alignment_count: 1
            }
        );
        let alignments = vec![TableColumnAlignment::NotSet; 2];
        let error = Table::new(
            cells(&["A", "B"]),
            alignments,
            vec![cells(&["1", "2"]), cells(&["3"])],
        )
        .unwrap_err();
        assert_eq!(
            error,
            InvalidTableShape::WrongCellCount {
                row_index: 1,
                column_count: 2,
                cell_count: 1
            }
        );
        assert_eq!(
            error.to_string(),
            "the table has 2 columns and row 1 has 1 cells"
        );
    }
}
