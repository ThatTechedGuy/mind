//! What: This file is responsible for the kind of a block, such as a heading or a to-do. It tells
//! what a kind does, such as whether it hides its children.
//! Why: each part of Mind that knows the kinds, such as the menus, the save, and the drawing,
//! must use the same list. A new kind is then one new variant, and the compiler shows each
//! `match` that must change.
//! How: one enum. `BlockKind::ALL` is the list that the menus show. `names` gives the names of
//! the menus, and `codes` the numbers that the database keeps. A code block keeps its language
//! in its kind, thus a new language is an undo step with no new op. A toggle and the four toggle
//! headings can hide their children. `open` and `with_open` give their open state, thus the
//! other rules need not name each of the five kinds. A callout keeps the colour of its fill in
//! its kind, thus a new colour is also one `SetKinds` op. `colour` and `with_colour` give that
//! colour. A tabs block keeps the index of its active tab in its kind, thus a pick of a tab is
//! also one `SetKinds` op. Its children are its tabs, and the blocks of a tab are the children of
//! the tab. `active_tab` and `with_active_tab` give that index. A picture block keeps the id of
//! its file, its width, and its shape in its kind (`picture`), thus a new width is one
//! `SetKinds` op. An HTML artifact keeps its mode, code or page, and the height of its page in
//! its kind (`artifact`), thus a switch of the mode is one `SetKinds` op. Its text is the HTML.
//! `with_size` gives a picture or an artifact the size from a drag of its edge.
//! `is_code` tells which kinds keep their text as code, with its line breaks.

mod artifact;
mod codes;
mod names;
mod picture;

pub use artifact::Artifact;
pub use picture::Picture;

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
}

impl BlockKind {
    /// All the kinds, in the order of the menus. A new to-do is not checked, and a new toggle
    /// is open, thus the user can type its first child. A new callout is gray, and a new picture
    /// block has no file. A new artifact shows its code. A tab is not in the list, because only a
    /// tabs block makes a tab.
    pub const ALL: [Self; 20] = [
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
    ];

    /// The kind that Turn into gives a block of kind `old`: `self`, but a to-do keeps its
    /// check, a code block keeps its language, a callout keeps its colour, a picture keeps its
    /// file, an artifact keeps its mode and its height, and a toggle or a toggle heading keeps its
    /// open state. A closed toggle that becomes a kind that cannot hide
    /// its children shows them.
    pub fn turn(self, old: Self) -> Self {
        let same = matches!(
            (old, self),
            (Self::Todo { .. }, Self::Todo { .. })
                | (Self::Code { .. }, Self::Code { .. })
                | (Self::Callout { .. }, Self::Callout { .. })
                | (Self::Image(_), Self::Image(_))
                | (Self::Artifact(_), Self::Artifact(_))
        );
        match (same, old.open()) {
            (true, _) => old,
            (false, Some(open)) => self.with_open(open),
            (false, None) => self,
        }
    }

    /// True when a block of this kind holds text and can hold the caret. An artifact that shows
    /// its page cannot hold the caret, because its HTML is not on the screen.
    pub fn has_text(self) -> bool {
        match self {
            Self::Divider | Self::Tabs { .. } | Self::Image(_) => false,
            Self::Artifact(artifact) => !artifact.page,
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
            | Self::Tab
            | Self::Image(_)
            | Self::Artifact(_) => None,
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
            | Self::Tab
            | Self::Image(_)
            | Self::Artifact(_) => self,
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
            | Self::Tab
            | Self::Image(_)
            | Self::Artifact(_) => None,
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
            | Self::Tab
            | Self::Image(_)
            | Self::Artifact(_) => None,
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
            | Self::Tab
            | Self::Image(_)
            | Self::Artifact(_) => false,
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
            | Self::Tab
            | Self::Image(_)
            | Self::Artifact(_) => Self::Paragraph,
        }
    }

    /// The values of a picture block. `None` for the other kinds.
    pub fn picture(self) -> Option<Picture> {
        match self {
            Self::Image(picture) => Some(picture),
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
            | Self::Tabs { .. }
            | Self::Tab
            | Self::Artifact(_) => None,
        }
    }

    /// This kind with the size `size` from a drag of its edge, in pixels at 100% zoom: the width
    /// of a picture, or the height of the page of an artifact, in the limits of the kind. The
    /// other kinds stay the same.
    pub fn with_size(self, size: f32) -> Self {
        match (self.picture(), self.artifact()) {
            (Some(picture), _) => Self::Image(picture.with_width(size)),
            (None, Some(artifact)) => Self::Artifact(artifact.with_height(size)),
            (None, None) => self,
        }
    }

    /// The values of an HTML artifact. `None` for the other kinds.
    pub fn artifact(self) -> Option<Artifact> {
        match self {
            Self::Artifact(artifact) => Some(artifact),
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
            | Self::Tabs { .. }
            | Self::Tab
            | Self::Image(_) => None,
        }
    }

    /// True when the text of a block of this kind is code: a code block and an artifact. Code
    /// keeps its line breaks, thus Enter and a paste add lines to the block. Code has no styles
    /// and no links.
    pub fn is_code(self) -> bool {
        match self {
            Self::Code { .. } | Self::Artifact(_) => true,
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
            | Self::Toggle { .. }
            | Self::ToggleHeading1 { .. }
            | Self::ToggleHeading2 { .. }
            | Self::ToggleHeading3 { .. }
            | Self::ToggleHeading4 { .. }
            | Self::Callout { .. }
            | Self::Tabs { .. }
            | Self::Tab
            | Self::Image(_) => false,
        }
    }
}
