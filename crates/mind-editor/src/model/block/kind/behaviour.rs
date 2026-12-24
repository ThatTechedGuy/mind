//! What: This file is responsible for what each kind of block does. It tells whether a kind holds
//! text, hides its children, is an item of a list, is code, or is a part of a table, and which
//! kind Turn into and Enter give.
//! Why: the rules of the editor, the menus, and the views ask these questions of each kind. One
//! `match` with no `_` arm for each question shows the answer of each kind in one place.
//! How: methods of `BlockKind` that read only the kind. The values that a kind holds, such as
//! the open state of a toggle, are in `values`.

use super::BlockKind;

impl BlockKind {
    /// The kind that Turn into gives a block of kind `old`: `self`, but a to-do keeps its
    /// check, a code block keeps its language, a callout keeps its colour, a picture keeps its
    /// file, an artifact keeps its mode and its height, and a toggle or a toggle heading keeps its
    /// open state. A closed toggle that becomes a kind that cannot hide
    /// its children shows them. A part of a table keeps its kind, thus Turn into never breaks a
    /// table.
    pub fn turn(self, old: Self) -> Self {
        if old.is_table() {
            return old;
        }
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
        !self.hides_text() && self.artifact().is_none_or(|artifact| !artifact.page)
    }

    /// True when nothing shows a text in a block of this kind, thus the text is lost for the user. An artifact shows
    /// its text as code or as a page.
    pub(crate) fn hides_text(self) -> bool {
        match self {
            Self::Divider
            | Self::Tabs { .. }
            | Self::Image(_)
            | Self::Table(_)
            | Self::TableRow => true,
            Self::Artifact(_)
            | Self::Paragraph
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
            | Self::Tab
            | Self::TableCell { .. } => false,
        }
    }

    /// True for the kinds of the parts of a table: a table, a table row, and a cell. Only the
    /// rules of a table change these blocks, thus no other command breaks a table.
    pub fn is_table(self) -> bool {
        matches!(
            self,
            Self::Table(_) | Self::TableRow | Self::TableCell { .. }
        )
    }

    /// True for a cell of a table, with any fill.
    pub fn is_cell(self) -> bool {
        matches!(self, Self::TableCell { .. })
    }

    /// True when a block of this kind hides its children, or a part of them: a closed toggle or
    /// toggle heading hides all of them, and a tabs block shows only the blocks of its active
    /// tab. A table row hides its cells, because its own row draws them. `Document::shown_children`
    /// gives the part that shows.
    pub fn hides_children(self) -> bool {
        self.open() == Some(false) || self.active_tab().is_some() || self == Self::TableRow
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => false,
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => Self::Paragraph,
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
            | Self::Image(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => false,
        }
    }
}
