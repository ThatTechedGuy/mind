//! What: This file is responsible for the list of the kinds of a block, such as a heading or a
//! to-do. It also gives the order of the kinds in the menus.
//! Why: each part of Mind that knows the kinds, such as the menus, the save, and the drawing,
//! must use the same list. A new kind is then one new variant, and the compiler shows each
//! `match` that must change.
//! How: one enum. `BlockKind::ALL` is the list that the menus show. A kind keeps its values,
//! such as the open state of a toggle, the colour of a callout, the fill of a cell, the active
//! tab of a tabs block,
//! a picture, or the mode of an HTML artifact. Thus each change of a value is one `SetKinds` op.
//! `behaviour` tells what each kind does, `values` gives and sets the values, `names` gives the
//! names of the menus, and `codes` the numbers that the database keeps. `picture`, `artifact`,
//! and `table` hold the values of those three kinds. A table is a table block, its rows, and the
//! cells of each row (decision 1 of Slice 5). A compile-time check keeps the kind at most 32
//! bytes, because each block of a page holds one.

mod artifact;
mod behaviour;
mod codes;
mod names;
mod picture;
mod table;
mod values;

pub use artifact::Artifact;
pub use picture::Picture;
pub use table::Table;

use crate::{Colour, code::Language};

/// The kind of a block. It sets how the block looks and how it acts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// A plain paragraph of text.
    #[default]
    Paragraph,
    /// The largest heading.
    Heading1,
    /// The second size of heading.
    Heading2,
    /// The third size of heading.
    Heading3,
    /// The smallest heading.
    Heading4,
    /// An item of a bulleted list.
    BulletItem,
    /// An item of a numbered list. The view counts the items to give the number.
    NumberedItem,
    /// A to-do with a checkbox.
    Todo {
        /// True when the to-do is done.
        checked: bool,
    },
    /// A quote, with a line at its left.
    Quote,
    /// A line across the page. It has no text, thus the caret goes past it.
    Divider,
    /// Code in a mono font with colours. Its text can have line breaks.
    Code {
        /// The language that the user picked, or `None` to use the language that the text
        /// looks like.
        language: Option<Language>,
    },
    /// A line with a chevron. While it is closed, its children do not show.
    Toggle {
        /// True when its children show.
        open: bool,
    },
    /// A heading 1 with a chevron. While it is closed, its children do not show.
    ToggleHeading1 {
        /// True when its children show.
        open: bool,
    },
    /// A heading 2 with a chevron. While it is closed, its children do not show.
    ToggleHeading2 {
        /// True when its children show.
        open: bool,
    },
    /// A heading 3 with a chevron. While it is closed, its children do not show.
    ToggleHeading3 {
        /// True when its children show.
        open: bool,
    },
    /// A heading 4 with a chevron. While it is closed, its children do not show.
    ToggleHeading4 {
        /// True when its children show.
        open: bool,
    },
    /// Text in a box with an icon and a fill. Its children show below the box, with the indent
    /// of a child (decision 3 of Slice 4).
    Callout {
        /// The colour of the fill. A new callout is gray.
        colour: Colour,
    },
    /// A row of tab names. Its children are its tabs, and only the blocks of the active tab
    /// show. It has no text.
    Tabs {
        /// The index of the active tab. An index after the last tab shows the last tab.
        active: u8,
    },
    /// One tab of a tabs block. Its text is the name of the tab, and its children are the
    /// blocks of the tab. The row of the tabs block shows the name, thus the tab has no row.
    Tab,
    /// A picture from a file. It has no text, thus the caret goes past it, and a click selects
    /// the block.
    Image(Picture),
    /// An HTML page. Its text is the HTML, with line breaks. It shows the HTML as code, or the
    /// live page in a web view. While it shows the page, the caret goes past it.
    Artifact(Artifact),
    /// A table. It has no text. Its children are its rows, and its row shows only the bar of the
    /// table.
    Table(Table),
    /// One row of a table. Its children are its cells, and its row of the list draws them. It
    /// has no text.
    TableRow,
    /// One cell of a row of a table. Its text is the text of the cell. The row of its table row
    /// shows it, thus the cell has no row.
    TableCell {
        /// The fill of the cell, from the fills of a callout (decision 10 of Slice 5).
        /// `Colour::Default` is no fill.
        fill: Colour,
    },
}

// Each block holds its kind, thus a larger kind makes each page larger (decision 4 of Slice 5).
const _: () = assert!(size_of::<BlockKind>() <= 32);

impl BlockKind {
    /// A new cell of a table, with no fill.
    pub const CELL: Self = Self::TableCell {
        fill: Colour::Default,
    };

    /// All the kinds, in the order of the menus. A new to-do is not checked, and a new toggle
    /// is open, thus the user can type its first child. A new callout is gray, and a new picture
    /// block has no file. A new artifact shows its code. A tab, a table row, and a cell are not in
    /// the list, because only a tabs block makes a tab, and only a table makes its rows and cells.
    pub const ALL: [Self; 21] = [
        Self::Paragraph,
        Self::Heading1,
        Self::Heading2,
        Self::Heading3,
        Self::Heading4,
        Self::BulletItem,
        Self::NumberedItem,
        Self::Todo { checked: false },
        Self::Toggle { open: true },
        Self::ToggleHeading1 { open: true },
        Self::ToggleHeading2 { open: true },
        Self::ToggleHeading3 { open: true },
        Self::ToggleHeading4 { open: true },
        Self::Quote,
        Self::Divider,
        Self::Code { language: None },
        Self::Callout {
            colour: Colour::Gray,
        },
        Self::Tabs { active: 0 },
        Self::Image(Picture::EMPTY),
        Self::Artifact(Artifact::NEW),
        Self::Table(Table::NEW),
    ];
}
