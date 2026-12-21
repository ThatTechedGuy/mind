//! What: This file is responsible for the values that a kind of block holds. They are the open
//! state of a toggle, the colour of a callout, the fill of a cell, the active tab of a tabs block,
//! a picture, an HTML artifact, and a table.
//! Why: each value is in the kind, thus each change is one `SetKinds` op that undo and the save
//! already know. The other rules ask for a value and need not name each kind that has it.
//! How: a getter gives the value, or `None` for a kind with no such value. A `with_` method gives
//! the kind with a new value, and a kind with no such value stays the same.

use super::{Artifact, BlockKind, Picture, Table};
use crate::Colour;

impl BlockKind {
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => None,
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => self,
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => None,
        }
    }

    /// This kind with the fill `colour`. A kind with no fill stays the same.
    pub fn with_colour(self, colour: Colour) -> Self {
        match self.colour() {
            Some(_) => Self::Callout { colour },
            None => self,
        }
    }

    /// The fill of a cell of a table. `None` for the other kinds. A callout keeps its fill in
    /// `colour`, because each callout has a fill, and a cell can have none.
    pub fn fill(self) -> Option<Colour> {
        match self {
            Self::TableCell { fill } => Some(fill),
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
            | Self::Image(_)
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow => None,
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => None,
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
            | Self::Artifact(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => None,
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
            | Self::Image(_)
            | Self::Table(_)
            | Self::TableRow
            | Self::TableCell { .. } => None,
        }
    }

    /// The values of a table. `None` for the other kinds, also for a table row and a cell.
    pub fn table(self) -> Option<Table> {
        match self {
            Self::Table(table) => Some(table),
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
            | Self::Image(_)
            | Self::Artifact(_)
            | Self::TableRow
            | Self::TableCell { .. } => None,
        }
    }
}
