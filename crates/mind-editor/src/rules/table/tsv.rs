//! What: This file is responsible for the text of cells on the clipboard. It writes rows of cells
//! as text with tabs, and it reads such text back into rows of cells.
//! Why: copy and paste in a table use plain text with tabs, as a spreadsheet gives (decision 5 of
//! Slice 5). A cell can hold a line break or a tab, thus the text must keep them, or a paste
//! would put one cell into many cells.
//! How: a tab ends a cell, and a line break ends a row. A cell with a tab, a line break, or a
//! quote goes between quotes, and each quote in it becomes two quotes, as a spreadsheet does.
//! `parse` reads quotes only at the start of a cell, thus a quote in the middle of other text
//! stays text. It reads "\r\n" as one line break, and it ignores the line break at the end of
//! the text. Each row it gives has the same number of cells: a short row gets empty cells.

/// The text of `rows` for the clipboard: a tab between two cells, and a line break between two
/// rows.
pub fn write<'a>(rows: impl Iterator<Item = impl Iterator<Item = &'a str>>) -> String {
    let mut text = String::new();
    for (index, row) in rows.enumerate() {
        if index > 0 {
            text.push('\n');
        }
        for (column, cell) in row.enumerate() {
            if column > 0 {
                text.push('\t');
            }
            match cell.contains(['\t', '\n', '\r', '"']) {
                true => {
                    text.push('"');
                    text.push_str(&cell.replace('"', "\"\""));
                    text.push('"');
                }
                false => text.push_str(cell),
            }
        }
    }
    text
}

/// The rows of cells in `text`, each with the same number of cells. An empty text gives one
/// empty cell.
pub fn parse(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    let mut rows = vec![Vec::new()];
    let mut cell = String::new();
    let mut chars = text.chars().peekable();
    // True while the cell is between quotes.
    let mut quoted = false;
    while let Some(char) = chars.next() {
        match (quoted, char) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            (true, '"') => quoted = false,
            (true, char) => cell.push(char),
            (false, '"') if cell.is_empty() => quoted = true,
            (false, '\t') => rows
                .last_mut()
                .expect("one row")
                .push(std::mem::take(&mut cell)),
            (false, '\r') if chars.peek() == Some(&'\n') => {}
            (false, '\n' | '\r') => {
                rows.last_mut()
                    .expect("one row")
                    .push(std::mem::take(&mut cell));
                rows.push(Vec::new());
            }
            (false, char) => cell.push(char),
        }
    }
    rows.last_mut().expect("one row").push(cell);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
    for row in &mut rows {
        row.resize(columns, String::new());
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::{parse, write};

    /// Cells with a tab, a line break, and quotes go to the text and back with no change. Text
    /// from a spreadsheet with "\r\n" and a line break at the end gives the same cells, and a
    /// short row gets empty cells.
    #[test]
    fn cells_go_to_text_and_back() {
        let rows = [
            vec!["a", "two\nlines", ""],
            vec!["say \"hi\"", "tab\there", "x\"y"],
            vec!["\"", "end", "\r"],
        ];
        let text = write(rows.iter().map(|row| row.iter().copied()));
        assert_eq!(text.lines().next(), Some("a\t\"two"));
        assert_eq!(parse(&text), rows);
        let sheet = "Name\tQty\r\npear\t10\r\nfig\r\n";
        assert_eq!(parse(sheet), [["Name", "Qty"], ["pear", "10"], ["fig", ""]]);
        // A quote in the middle of a cell is text.
        assert_eq!(parse("5\" pipe\tx"), [["5\" pipe", "x"]]);
    }
}
