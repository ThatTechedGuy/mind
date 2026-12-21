//! What: This file is responsible for the values of a table block. They are its header row, its
//! header column, and the widths of its columns.
//! Why: the widths and the headers are in the kind of the table block (decision 4 of Slice 5).
//! Thus a new width or a new header is one `SetKinds` op: the database writes one row, each view
//! of the note shows it, and ⌘Z takes it back.
//! How: one small `Copy` struct. A width is one byte in steps of 4 pixels at 100% zoom, thus 24
//! widths cost 24 bytes, and the kind of each block stays at most 32 bytes. `width` gives the
//! width of a column in pixels.

/// The values of a table block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Table {
    /// True when the first row is a header, with a gray fill.
    pub header_row: bool,
    /// True when the first column is a header, with a gray fill.
    pub header_column: bool,
    /// The width of each of the first 24 columns, in steps of `WIDTH_STEP` pixels at 100%
    /// zoom.
    pub widths: [u8; Table::COLUMNS],
}

impl Default for Table {
    fn default() -> Self {
        Self::NEW
    }
}

impl Table {
    /// The number of columns that keep their own width.
    pub const COLUMNS: usize = 24;

    /// The pixels at 100% zoom of one step of a width.
    pub const WIDTH_STEP: f32 = 4.;

    /// The width of a new column, in steps: 120 pixels, as in Notion (decision 6 of Slice 5).
    pub const NEW_WIDTH: u8 = 30;

    /// The smallest width of a column, in steps: 48 pixels, as the design standard says. A drag
    /// of the edge of a column stops there, thus a cell still shows a short word.
    pub const MIN_WIDTH: u8 = 12;

    /// A new table: no header, and each column 120 pixels wide (decision 6 of Slice 5).
    pub const NEW: Self = Self {
        header_row: false,
        header_column: false,
        widths: [Self::NEW_WIDTH; Self::COLUMNS],
    };

    /// The width of column `column`, in pixels at 100% zoom, at least the smallest width.
    // shortcut: a column after the first 24 has the width of a new column, and a width is at
    // most 1,020 pixels. Keep more widths when users make wider tables.
    pub fn width(self, column: usize) -> f32 {
        let steps = self.widths.get(column).copied().unwrap_or(Self::NEW_WIDTH);
        f32::from(steps.max(Self::MIN_WIDTH)) * Self::WIDTH_STEP
    }
}
