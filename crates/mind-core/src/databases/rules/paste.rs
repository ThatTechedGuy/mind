//! What: This file is responsible for copy and paste in the cells of a database. It writes a range of
//! cells as text, and gives the changes of a paste of such text into cells.
//! Why: the user copies cells to and from a spreadsheet, a note, and another database.
//! How: the text has a tab between two cells and a line break between two rows, as in the simple tables
//! of a note: `mind_editor::table::tsv` reads and writes it. One copied cell fills all the selected
//! cells. Each column has one `Reader`, thus a paste of 10,000 rows makes each new choice one time.

use mind_editor::table::tsv;

use super::text::{Misfit, Reader};
use crate::{
    PageId, PageTree,
    databases::{Change, DatabaseContent, Field, FieldKind, Value},
};

/// What a paste changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Paste {
    /// The changes to the values, with the new choices.
    pub changes: Vec<Change>,
    /// The new titles of the rows.
    pub titles: Vec<(PageId, String)>,
    /// The number of cells that keep their old value, because the text does not fit their type.
    pub misfits: usize,
    /// The number of rows and columns of cells that the paste covers, from its first cell.
    pub size: (usize, usize),
}

impl DatabaseContent {
    /// The text of the cells of `fields` on `rows`, for the clipboard.
    pub fn copy(&self, tree: &PageTree, rows: &[PageId], fields: &[Field]) -> String {
        let texts: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                (fields.iter())
                    .map(|field| self.text(tree, *row, field))
                    .collect()
            })
            .collect();
        tsv::write(texts.iter().map(|row| row.iter().map(String::as_str)))
    }

    /// The changes of a paste of `text`. `rows` and `fields` are the rows and the fields from the first
    /// selected cell to the end of the table, and `selected` is the number of rows and columns of the
    /// selection. Text past the end of the table does not go into a cell.
    pub fn paste(
        &self,
        tree: &PageTree,
        (rows, fields): (&[PageId], &[Field]),
        selected: (usize, usize),
        text: &str,
    ) -> Paste {
        let cells = tsv::parse(text);
        // One cell fills the selection.
        let size = match (cells.len(), cells[0].len()) {
            (1, 1) => selected,
            size => size,
        };
        let size = (size.0.min(rows.len()), size.1.min(fields.len()));
        let mut paste = Paste {
            size,
            ..Paste::default()
        };
        for (column, field) in fields[..size.1].iter().enumerate() {
            let mut reader = Reader::new(self, tree, field.id, field.kind);
            let mut values = Vec::new();
            for (index, &row) in rows[..size.0].iter().enumerate() {
                let line = &cells[index % cells.len()];
                match reader.read(&line[column % line.len()]) {
                    // A title is one line of text.
                    Ok(value) if field.kind == FieldKind::Title => {
                        let title = match value {
                            Some(Value::Text(title)) => title.replace(['\n', '\r'], " "),
                            _ => String::new(),
                        };
                        if tree.page(row).is_none_or(|page| page.title() != title) {
                            paste.titles.push((row, title));
                        }
                    }
                    Ok(value) if value.as_ref() == self.value(row, field.id) => {}
                    Ok(value) => values.push(Change::Value(row, field.id, value)),
                    Err(Misfit) => paste.misfits += 1,
                }
            }
            paste.changes.extend(reader.made());
            paste.changes.append(&mut values);
        }
        paste
    }
}
