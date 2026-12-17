//! What: This file is responsible for the kind of a block, such as a heading or a to-do. It gives
//! each kind a name and a code.
//! Why: each part of Mind that knows the kinds, such as the menus, the save, and the drawing,
//! must use the same list. A new kind is then one new variant, and the compiler shows each
//! `match` that must change.
//! How: one enum. `BlockKind::ALL` is the list that the menus show. `code` and `from_code`
//! give the number that the database keeps. A code never changes after a release, because the
//! files of older versions keep it. A code block keeps its language in its kind, thus a new
//! language is an undo step with no new op.

use crate::code::Language;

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
}

/// The database code of a code block with no language. A code block with a language has the
/// code after it plus the code of the language.
const CODE_AUTO: u8 = 11;

impl BlockKind {
    /// All the kinds, in the order of the menus. A new to-do is not checked.
    pub const ALL: [Self; 11] = [
        Self::Paragraph,
        Self::Heading1,
        Self::Heading2,
        Self::Heading3,
        Self::Heading4,
        Self::BulletItem,
        Self::NumberedItem,
        Self::Todo { checked: false },
        Self::Quote,
        Self::Divider,
        Self::Code { language: None },
    ];

    /// The name of the kind in the menus, as in Notion.
    pub fn name(self) -> &'static str {
        match self {
            Self::Paragraph => "Text",
            Self::Heading1 => "Heading 1",
            Self::Heading2 => "Heading 2",
            Self::Heading3 => "Heading 3",
            Self::Heading4 => "Heading 4",
            Self::BulletItem => "Bulleted list",
            Self::NumberedItem => "Numbered list",
            Self::Todo { .. } => "To-do list",
            Self::Quote => "Quote",
            Self::Divider => "Divider",
            Self::Code { .. } => "Code",
        }
    }

    /// The short name of the kind that the slash menu also finds, as in Notion: "h1" for a
    /// heading 1.
    fn short_name(self) -> &'static str {
        match self {
            Self::Heading1 => "h1",
            Self::Heading2 => "h2",
            Self::Heading3 => "h3",
            Self::Heading4 => "h4",
            Self::Paragraph
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Divider
            | Self::Code { .. } => "",
        }
    }

    /// True when the name of the kind has `query` in it, or `query` is its short name, with no
    /// regard to capitals. The slash menu shows only these kinds while the user types after
    /// "/".
    pub fn matches(self, query: &str) -> bool {
        let query = query.to_lowercase();
        self.name().to_lowercase().contains(&query) || self.short_name() == query
    }

    /// The kind that Turn into gives a block of kind `old`: `self`, but a to-do keeps its check
    /// and a code block keeps its language.
    pub fn turn(self, old: Self) -> Self {
        let same = matches!(
            (old, self),
            (Self::Todo { .. }, Self::Todo { .. }) | (Self::Code { .. }, Self::Code { .. })
        );
        match same {
            true => old,
            false => self,
        }
    }

    /// True when a block of this kind holds text and can hold the caret.
    pub fn has_text(self) -> bool {
        match self {
            Self::Divider => false,
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Code { .. } => true,
        }
    }

    /// True for an item of a list: a bullet, a numbered item, or a to-do. Enter in an item
    /// makes the next item.
    pub fn is_list_item(self) -> bool {
        match self {
            Self::BulletItem | Self::NumberedItem | Self::Todo { .. } => true,
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::Quote
            | Self::Divider
            | Self::Code { .. } => false,
        }
    }

    /// The kind of the block that Enter makes after a block of this kind, as in Notion: the
    /// same kind of item after a list item, with no check, and a paragraph after the others.
    pub fn after_enter(self) -> Self {
        match self {
            Self::Todo { .. } => Self::Todo { checked: false },
            Self::BulletItem | Self::NumberedItem => self,
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::Quote
            | Self::Divider
            | Self::Code { .. } => Self::Paragraph,
        }
    }

    /// The number that the database keeps for this kind. A checked to-do has its own code,
    /// and so has a code block in each language.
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
        }
    }

    /// The kind with this code, or `None` for a code that this version does not know.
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
            _ => Self::Code {
                language: Some(Language::from_code(code.checked_sub(CODE_AUTO + 1)?)?),
            },
        })
    }
}
