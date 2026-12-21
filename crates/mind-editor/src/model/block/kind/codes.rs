//! What: This file is responsible for the number that the database keeps for each kind of block.
//! Why: the database keeps a kind as one small number. A code never changes after a release,
//! because the files of older versions keep it.
//! How: `code` gives the number of a kind, and `from_code` gives the kind back. A code block
//! keeps its language in its code. The kinds from Slice 4 and later have codes from 64, because the codes
//! from 12 to 63 are for the languages of code. The code of such a kind names only the kind,
//! and the database keeps its values, such as the open state of a toggle, in other bytes.

use super::{Artifact, BlockKind, Picture, Table};
use crate::{Colour, code::Language};

/// The database code of a code block with no language. A code block with a language has the
/// code after it plus the code of the language.
const CODE_AUTO: u8 = 11;

/// The database code of a toggle. The codes from `CODE_AUTO + 1` to 63 are for the languages.
const TOGGLE: u8 = 64;

/// The database codes of the toggle headings 1 to 4.
const TOGGLE_HEADING_1: u8 = 65;
const TOGGLE_HEADING_2: u8 = 66;
const TOGGLE_HEADING_3: u8 = 67;
const TOGGLE_HEADING_4: u8 = 68;

/// The database code of a callout.
const CALLOUT: u8 = 69;

/// The database codes of a tabs block and of a tab.
const TABS: u8 = 70;
const TAB: u8 = 71;

/// The database code of a picture block.
const IMAGE: u8 = 72;

/// The database code of an HTML artifact.
const ARTIFACT: u8 = 73;

/// The database codes of a table, a table row, and a cell.
const TABLE: u8 = 74;
const TABLE_ROW: u8 = 75;
const TABLE_CELL: u8 = 76;

/// The database code of a code block in the first language. The languages end before `TOGGLE`.
const CODE_LANGUAGE: u8 = CODE_AUTO + 1;

impl BlockKind {
    /// The number that the database keeps for this kind. A checked to-do has its own code,
    /// and so has a code block in each language. A toggle, each toggle heading, a callout, a
    /// tabs block, a picture, an artifact, and a table have one code: the database keeps their
    /// values in other bytes.
    pub fn code(self) -> u8 {
        match self {
            Self::Paragraph => 0,
            Self::Heading1 => 1,
            Self::Heading2 => 2,
            Self::Heading3 => 3,
            Self::Heading4 => 4,
            Self::BulletItem => 5,
            Self::NumberedItem => 6,
            Self::Todo { checked: false } => 7,
            Self::Todo { checked: true } => 8,
            Self::Quote => 9,
            Self::Divider => 10,
            Self::Code { language: None } => CODE_AUTO,
            Self::Code {
                language: Some(language),
            } => CODE_AUTO + 1 + language.code(),
            Self::Toggle { .. } => TOGGLE,
            Self::ToggleHeading1 { .. } => TOGGLE_HEADING_1,
            Self::ToggleHeading2 { .. } => TOGGLE_HEADING_2,
            Self::ToggleHeading3 { .. } => TOGGLE_HEADING_3,
            Self::ToggleHeading4 { .. } => TOGGLE_HEADING_4,
            Self::Callout { .. } => CALLOUT,
            Self::Tabs { .. } => TABS,
            Self::Tab => TAB,
            Self::Image(_) => IMAGE,
            Self::Artifact(_) => ARTIFACT,
            Self::Table(_) => TABLE,
            Self::TableRow => TABLE_ROW,
            Self::TableCell { .. } => TABLE_CELL,
        }
    }

    /// The kind with this code, or `None` for a code that this version does not know. A kind
    /// whose values are not in its code gets its default values: an open toggle or toggle
    /// heading, a gray callout, a tabs block with the first tab active, an empty picture, a new
    /// artifact, and a new table.
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Paragraph,
            1 => Self::Heading1,
            2 => Self::Heading2,
            3 => Self::Heading3,
            4 => Self::Heading4,
            5 => Self::BulletItem,
            6 => Self::NumberedItem,
            7 => Self::Todo { checked: false },
            8 => Self::Todo { checked: true },
            9 => Self::Quote,
            10 => Self::Divider,
            CODE_AUTO => Self::Code { language: None },
            TOGGLE => Self::Toggle { open: true },
            TOGGLE_HEADING_1 => Self::ToggleHeading1 { open: true },
            TOGGLE_HEADING_2 => Self::ToggleHeading2 { open: true },
            TOGGLE_HEADING_3 => Self::ToggleHeading3 { open: true },
            TOGGLE_HEADING_4 => Self::ToggleHeading4 { open: true },
            CALLOUT => Self::Callout {
                colour: Colour::Gray,
            },
            TABS => Self::Tabs { active: 0 },
            TAB => Self::Tab,
            IMAGE => Self::Image(Picture::EMPTY),
            ARTIFACT => Self::Artifact(Artifact::NEW),
            TABLE => Self::Table(Table::NEW),
            TABLE_ROW => Self::TableRow,
            TABLE_CELL => Self::CELL,
            CODE_LANGUAGE..TOGGLE => Self::Code {
                language: Some(Language::from_code(code - CODE_LANGUAGE)?),
            },
            _ => return None,
        })
    }
}
