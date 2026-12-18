//! What: This file is responsible for the kind of a block, such as a heading or a to-do. It gives
//! each kind a name and a code. It also tells what a kind does, such as whether it hides its
//! children.
//! Why: each part of Mind that knows the kinds, such as the menus, the save, and the drawing,
//! must use the same list. A new kind is then one new variant, and the compiler shows each
//! `match` that must change.
//! How: one enum. `BlockKind::ALL` is the list that the menus show. `code` and `from_code`
//! give the number that the database keeps. A code never changes after a release, because the
//! files of older versions keep it. A code block keeps its language in its kind, thus a new
//! language is an undo step with no new op. The kinds from Slice 4 have codes from 64, because
//! the codes from 12 to 63 are for the languages of code. The code of such a kind names only the
//! kind, and the database keeps its values, such as the open state of a toggle, in other bytes.
//! A toggle and the four toggle headings can hide their children. `open` and `with_open` give
//! their open state, thus the other rules need not name each of the five kinds. A callout keeps
//! the colour of its fill in its kind, thus a new colour is also one `SetKinds` op. `colour` and
//! `with_colour` give that colour. A tabs block keeps the index of its active tab in its kind,
//! thus a pick of a tab is also one `SetKinds` op. Its children are its tabs, and the blocks of
//! a tab are the children of the tab. `active_tab` and `with_active_tab` give that index.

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
}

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

/// The database code of a code block in the first language. The languages end before `TOGGLE`.
const CODE_LANGUAGE: u8 = CODE_AUTO + 1;

impl BlockKind {
    /// All the kinds, in the order of the menus. A new to-do is not checked, and a new toggle
    /// is open, thus the user can type its first child. A new callout is gray. A tab is not in
    /// the list, because only a tabs block makes a tab.
    pub const ALL: [Self; 18] = [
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
            Self::Toggle { .. } => "Toggle list",
            Self::ToggleHeading1 { .. } => "Toggle heading 1",
            Self::ToggleHeading2 { .. } => "Toggle heading 2",
            Self::ToggleHeading3 { .. } => "Toggle heading 3",
            Self::ToggleHeading4 { .. } => "Toggle heading 4",
            Self::Callout { .. } => "Callout",
            Self::Tabs { .. } => "Tabs",
            Self::Tab => "Tab",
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
            | Self::Code { .. }
            | Self::Toggle { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab => "",
        }
    }

    /// True when the name of the kind has `query` in it, or `query` is its short name, with no
    /// regard to capitals. The slash menu shows only these kinds while the user types after
    /// "/".
    pub fn matches(self, query: &str) -> bool {
        let query = query.to_lowercase();
        self.name().to_lowercase().contains(&query) || self.short_name() == query
    }

    /// The kind that Turn into gives a block of kind `old`: `self`, but a to-do keeps its
    /// check, a code block keeps its language, a callout keeps its colour, and a toggle or a
    /// toggle heading keeps its open state. A closed toggle that becomes a kind that cannot hide
    /// its children shows them.
    pub fn turn(self, old: Self) -> Self {
        let same = matches!(
            (old, self),
            (Self::Todo { .. }, Self::Todo { .. })
                | (Self::Code { .. }, Self::Code { .. })
                | (Self::Callout { .. }, Self::Callout { .. })
        );
        match (same, old.open()) {
            (true, _) => old,
            (false, Some(open)) => self.with_open(open),
            (false, None) => self,
        }
    }

    /// True when a block of this kind holds text and can hold the caret.
    pub fn has_text(self) -> bool {
        match self {
            Self::Divider | Self::Tabs { .. } => false,
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Code { .. }
            | Self::Toggle { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tab => true,
        }
    }

    /// True when a block of this kind hides its children, or a part of them: a closed toggle or
    /// toggle heading hides all of them, and a tabs block shows only the blocks of its active
    /// tab. `Document::shown_children` gives the part that shows.
    pub fn hides_children(self) -> bool {
        self.open() == Some(false) || self.active_tab().is_some()
    }

    /// The open state of a toggle or a toggle heading. `None` for a kind that cannot hide its
    /// children.
    pub fn open(self) -> Option<bool> {
        match self {
            Self::Toggle { open }
            | Self::ToggleHeading1 { open }
            | Self::ToggleHeading2 { open }
            | Self::ToggleHeading3 { open }
            | Self::ToggleHeading4 { open } => Some(open),
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab => None,
        }
    }

    /// This kind with the open state `open`. A kind that cannot hide its children stays the
    /// same.
    pub fn with_open(self, open: bool) -> Self {
        match self {
            Self::Toggle { .. } => Self::Toggle { open },
            Self::ToggleHeading1 { .. } => Self::ToggleHeading1 { open },
            Self::ToggleHeading2 { .. } => Self::ToggleHeading2 { open },
            Self::ToggleHeading3 { .. } => Self::ToggleHeading3 { open },
            Self::ToggleHeading4 { .. } => Self::ToggleHeading4 { open },
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab => self,
        }
    }

    /// The colour of the fill of a callout. `None` for a kind with no fill.
    pub fn colour(self) -> Option<Colour> {
        match self {
            Self::Callout { colour } => Some(colour),
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::Toggle { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Tabs { .. }
            | Self::Tab => None,
        }
    }

    /// This kind with the fill `colour`. A kind with no fill stays the same.
    pub fn with_colour(self, colour: Colour) -> Self {
        match self.colour() {
            Some(_) => Self::Callout { colour },
            None => self,
        }
    }

    /// The index of the active tab of a tabs block. `None` for the other kinds.
    pub fn active_tab(self) -> Option<usize> {
        match self {
            Self::Tabs { active } => Some(usize::from(active)),
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::BulletItem
            | Self::NumberedItem
            | Self::Todo { .. }
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::Toggle { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tab => None,
        }
    }

    /// This kind with the active tab `active`, at most the last index that the kind can hold.
    /// A kind that is not a tabs block stays the same.
    pub fn with_active_tab(self, active: usize) -> Self {
        match self.active_tab() {
            Some(_) => Self::Tabs {
                active: u8::try_from(active).unwrap_or(u8::MAX),
            },
            None => self,
        }
    }

    /// True for an item of a list: a bullet, a numbered item, a to-do, or a toggle. Enter in an
    /// item makes the next item, and Enter in an empty item ends the list.
    pub fn is_list_item(self) -> bool {
        match self {
            Self::BulletItem | Self::NumberedItem | Self::Todo { .. } | Self::Toggle { .. } => true,
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab => false,
        }
    }

    /// The kind of the block that Enter makes after a block of this kind, as in Notion: the
    /// same kind of item after a list item, with no check, and a paragraph after the others,
    /// also after a toggle heading and a callout. A toggle keeps its open state.
    pub fn after_enter(self) -> Self {
        match self {
            Self::Todo { .. } => Self::Todo { checked: false },
            Self::BulletItem | Self::NumberedItem | Self::Toggle { .. } => self,
            Self::Paragraph
            | Self::Heading1
            | Self::Heading2
            | Self::Heading3
            | Self::Heading4
            | Self::Quote
            | Self::Divider
            | Self::Code { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab => Self::Paragraph,
        }
    }

    /// The number that the database keeps for this kind. A checked to-do has its own code,
    /// and so has a code block in each language. A toggle, each toggle heading, and a callout
    /// have one code: the database keeps the open state and the colour in other bytes. A tabs
    /// block has one code, and the database keeps its active tab in other bytes.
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
        }
    }

    /// The kind with this code, or `None` for a code that this version does not know. A kind
    /// whose values are not in its code gets its default values: an open toggle or toggle
    /// heading, a gray callout, and a tabs block with the first tab active.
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
            CODE_LANGUAGE..TOGGLE => Self::Code {
                language: Some(Language::from_code(code - CODE_LANGUAGE)?),
            },
            _ => return None,
        })
    }
}
