//! What: This file is responsible for the value of a field on a row.
//! Why: the rules compare and change values, and the SQL keeps them. One type for all the kinds of
//! field gives them one path.
//! How: `Value` is a value that is not empty. An empty cell has no value, thus an unchecked checkbox
//! and an empty text also have none. `Cell` is a borrowed value, or the title of the row, thus a
//! filter of 10,000 rows copies no text.

use serde::{Deserialize, Serialize};

use super::ChoiceId;
use crate::PageId;

/// A value that is not empty. The names of the variants are in the settings of the views, thus a
/// released variant keeps its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// The text of a title, a text, or a web link.
    Text(String),
    /// A number. It is finite.
    Number(f64),
    /// The choices, in the order that the user added them. A field of one choice has one.
    Choices(Vec<ChoiceId>),
    /// A day.
    Date(jiff::civil::Date),
    /// A checked checkbox.
    Checked,
    /// The rows of another database that the row links to.
    Pages(Vec<PageId>),
}

impl Value {
    /// The value, or `None` when it is empty, such as a text with no letters.
    pub(crate) fn not_empty(self) -> Option<Self> {
        let empty = match &self {
            Self::Text(text) => text.is_empty(),
            Self::Choices(choices) => choices.is_empty(),
            Self::Pages(pages) => pages.is_empty(),
            Self::Number(_) | Self::Date(_) | Self::Checked => false,
        };
        (!empty).then_some(self)
    }

    /// The value as a cell.
    pub(crate) fn cell(&self) -> Cell<'_> {
        match self {
            Self::Text(text) => Cell::Text(text),
            Self::Number(number) => Cell::Number(*number),
            Self::Choices(choices) => Cell::Choices(choices),
            Self::Date(date) => Cell::Date(*date),
            Self::Checked => Cell::Checked,
            Self::Pages(pages) => Cell::Pages(pages),
        }
    }
}

/// What a cell of a row shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cell<'a> {
    /// No value.
    Empty,
    /// The title of the row, a text, or a web link.
    Text(&'a str),
    /// A number.
    Number(f64),
    /// Choices of the field.
    Choices(&'a [ChoiceId]),
    /// A day.
    Date(jiff::civil::Date),
    /// A checked checkbox.
    Checked,
    /// Rows of another database. Some of them can be in the Trash.
    Pages(&'a [PageId]),
}
