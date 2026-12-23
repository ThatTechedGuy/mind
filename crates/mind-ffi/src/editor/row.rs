//! What: This file is responsible for one row of an open note, with all that Swift draws in it.
//! Why: Swift asks for a row only when it comes on the screen, thus a long note opens at once.
//! How: `State::row` makes a `Row` from the block. `RowKind` has the values that each kind shows. A
//! row of a table holds its cells. The colours of a code block stay until its text or its language
//! changes, thus a scroll or a key in another block does not scan the code again.

use boltffi::*;
use mind_editor::{
    AssetId, Block, BlockKind,
    code::{Language, detect, highlight},
    table,
};
use uuid::Uuid;

use super::{CodeRun, RichText, State, TextColour, style::code_runs};

/// One row of a note.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The block of the row.
    pub id: Uuid,
    /// The number of levels of the indent.
    pub depth: u32,
    /// The kind of the block, with the values that the row shows.
    pub kind: RowKind,
    /// The text of the block. It is empty in a kind with no text.
    pub text: RichText,
    /// Whether the user selected the block.
    pub selected: bool,
}

/// The kind of a row. `mind_editor::BlockKind` tells what each one is.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub enum RowKind {
    /// A paragraph.
    Paragraph,
    /// A heading.
    Heading {
        /// The size: 1 is the largest, and 4 the smallest.
        level: u32,
        /// Whether the blocks under a toggle heading show. `nil` for a plain heading.
        open: Option<bool>,
    },
    /// An item of a list with bullets.
    Bullet,
    /// An item of a list with numbers.
    Numbered {
        /// The number of the item.
        number: u32,
    },
    /// A to-do.
    Todo {
        /// Whether the to-do is done.
        checked: bool,
    },
    /// A line that opens and closes.
    Toggle {
        /// Whether the blocks under it show.
        open: bool,
    },
    /// A quote.
    Quote,
    /// A line across the page.
    Divider,
    /// A code block.
    Code {
        /// The name of the language of the colours, or `nil` when no language fits.
        language: Option<String>,
        /// Whether the user picked the language.
        picked: bool,
    },
    /// Text in a box with a fill.
    Callout {
        /// The colour of the fill.
        colour: TextColour,
    },
    /// The names of tabs.
    Tabs {
        /// The names, from left to right.
        names: Vec<String>,
        /// The index of the tab that shows.
        active: u32,
    },
    /// A picture.
    Image {
        /// The file, or `nil` when the user did not add one.
        asset: Option<Uuid>,
        /// The width at 100% text size.
        width: u32,
        /// The height divided by the width.
        ratio: f32,
    },
    /// An HTML page. The text of the row is its HTML.
    Artifact {
        /// Whether the row shows the page. Else it shows the HTML.
        page: bool,
        /// Whether the page can load from the internet.
        internet: bool,
        /// The height of the page.
        height: u32,
    },
    /// The bar above the rows of a table.
    Table,
    /// One row of a table.
    TableRow {
        /// The table block. All the rows of one table scroll sideways together.
        table: Uuid,
        /// The cells, from left to right.
        cells: Vec<TableCell>,
    },
}

/// One cell of a table.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct TableCell {
    /// The block of the cell.
    pub id: Uuid,
    /// The text.
    pub text: RichText,
    /// The width of the column.
    pub width: f32,
    /// The fill, or the default colour for none.
    pub fill: TextColour,
    /// Whether the cell is in a header row or a header column.
    pub header: bool,
}

/// The colours of a code block, with the text and the language that they come from.
pub(super) struct CodeColours {
    text: String,
    picked: Option<Language>,
    shown: Option<Language>,
    runs: Vec<CodeRun>,
}

impl State {
    /// The row at `row`, or `None` after the last row.
    pub(super) fn row(&mut self, row: usize) -> Option<Row> {
        let &(index, id) = self.rows.get(row)?;
        let selected = self
            .selected_range()
            .is_some_and(|range| range.contains(&index));
        let block = &self.document.blocks()[index];
        let (depth, kind) = (block.depth(), block.kind());
        let mut text = RichText::new(block);
        let language = match kind {
            BlockKind::Code { language } => Some(language),
            BlockKind::Artifact(values) if !values.page => Some(Some(Language::Html)),
            _ => None,
        };
        let mut shown = None;
        if let Some(picked) = language {
            let colours = self.code_colours(index, picked);
            text.code.clone_from(&colours.runs);
            shown = colours.shown;
        }
        Some(Row {
            id: id.uuid(),
            // The cells of a table start at the left edge of its bar.
            depth: u32::from(depth) - u32::from(kind == BlockKind::TableRow),
            kind: self.row_kind(index, shown),
            text,
            selected,
        })
    }

    /// The kind of the row of block `index`. `language` is the language of its colours.
    fn row_kind(&mut self, index: usize, language: Option<Language>) -> RowKind {
        let document = &self.document;
        let block = &document.blocks()[index];
        match block.kind() {
            // A tab and a cell have no row of their own.
            BlockKind::Paragraph | BlockKind::Tab | BlockKind::TableCell { .. } => {
                RowKind::Paragraph
            }
            BlockKind::Heading1 => heading(1, None),
            BlockKind::Heading2 => heading(2, None),
            BlockKind::Heading3 => heading(3, None),
            BlockKind::Heading4 => heading(4, None),
            BlockKind::ToggleHeading1 { open } => heading(1, Some(open)),
            BlockKind::ToggleHeading2 { open } => heading(2, Some(open)),
            BlockKind::ToggleHeading3 { open } => heading(3, Some(open)),
            BlockKind::ToggleHeading4 { open } => heading(4, Some(open)),
            BlockKind::BulletItem => RowKind::Bullet,
            BlockKind::NumberedItem => RowKind::Numbered {
                number: self
                    .numbers
                    .get_or_insert_with(|| self.document.list_numbers())[index]
                    as u32,
            },
            BlockKind::Todo { checked } => RowKind::Todo { checked },
            BlockKind::Toggle { open } => RowKind::Toggle { open },
            BlockKind::Quote => RowKind::Quote,
            BlockKind::Divider => RowKind::Divider,
            BlockKind::Code { language: picked } => RowKind::Code {
                language: language.map(|language| language.name().to_owned()),
                picked: picked.is_some(),
            },
            BlockKind::Callout { colour } => RowKind::Callout {
                colour: colour.into(),
            },
            BlockKind::Tabs { .. } => RowKind::Tabs {
                names: document
                    .tabs(index)
                    .into_iter()
                    .map(|tab| document.blocks()[tab].text().to_owned())
                    .collect(),
                active: mind_editor::tabs::active(document, index) as u32,
            },
            BlockKind::Image(picture) => RowKind::Image {
                asset: picture.asset.map(AssetId::uuid),
                width: picture.shown_width(),
                ratio: picture.ratio().map_or(1., f32::recip),
            },
            BlockKind::Artifact(values) => RowKind::Artifact {
                page: values.page,
                internet: values.internet,
                height: values.height.into(),
            },
            BlockKind::Table(_) => RowKind::Table,
            BlockKind::TableRow => self.table_row(index),
        }
    }

    /// The cells of the table row `index`.
    fn table_row(&self, index: usize) -> RowKind {
        let blocks = self.document.blocks();
        let values = table::table_of(&self.document, index)
            .and_then(|table| Some((table, blocks[table].kind().table()?)));
        let Some((table, values)) = values else {
            return RowKind::Paragraph;
        };
        let header_row = values.header_row && index == table + 1;
        let cell = |(column, cell): (usize, &Block)| TableCell {
            id: cell.id().uuid(),
            text: RichText::new(cell),
            width: values.width(column),
            fill: cell.kind().fill().unwrap_or_default().into(),
            header: header_row || (values.header_column && column == 0),
        };
        let cells = &blocks[index + 1..self.document.children_end(index)];
        RowKind::TableRow {
            table: blocks[table].id().uuid(),
            cells: cells.iter().enumerate().map(cell).collect(),
        }
    }

    /// The colours of the code block `index`, whose picked language is `picked`.
    // shortcut: the colours of a removed block stay until the note closes; remove them when notes
    // with very much code stay open for long.
    fn code_colours(&mut self, index: usize, picked: Option<Language>) -> &CodeColours {
        let block = &self.document.blocks()[index];
        let text = block.text();
        let fresh = self
            .code
            .get(&block.id())
            .is_some_and(|colours| colours.picked == picked && colours.text == text);
        if !fresh {
            let shown = picked.or_else(|| detect(text));
            let tokens = shown.map_or_else(Vec::new, |language| highlight(text, language));
            let colours = CodeColours {
                text: text.to_owned(),
                picked,
                shown,
                runs: code_runs(text, &tokens),
            };
            self.code.insert(block.id(), colours);
        }
        &self.code[&block.id()]
    }
}

/// A heading of size `level`, which opens and closes when `open` is not `None`.
fn heading(level: u32, open: Option<bool>) -> RowKind {
    RowKind::Heading { level, open }
}
