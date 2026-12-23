//! What: This file is responsible for a field of a database, its kind, and the choices of a field.
//! Why: all the rows of a database have the same fields. The apps, the rules, and the SQL must agree on
//! the kinds and their codes.
//! How: `FieldKind` is an enum with one code for each kind, thus the compiler finds each place that a
//! new kind must change. The title of the rows is also a field, thus a view can show, sort, and filter
//! it in the same way. A database has one title field, which is always first.

use mind_editor::Colour;

use crate::PageId;

id! {
    /// The id of a field. It does not change for the life of the field.
    FieldId
}
id! {
    /// The id of a choice of a field. A value keeps this id, thus a new name shows on each row.
    ChoiceId
}

/// The type of the values of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// The title of the row. Each database has one, and no other field can become one.
    Title,
    /// Text.
    Text,
    /// A number.
    Number,
    /// One of the choices of the field.
    Choice,
    /// Many of the choices of the field.
    Choices,
    /// A day, with no time.
    Date,
    /// A checkbox.
    Checkbox,
    /// The address of a web page.
    Link,
    /// Links to rows of this database.
    Relation(PageId),
}

impl FieldKind {
    /// The kinds that the user can give a field, in the order of the menu. A link to pages also needs
    /// a database, thus it is not in the list.
    pub const SIMPLE: [Self; 7] = [
        Self::Text,
        Self::Number,
        Self::Choice,
        Self::Choices,
        Self::Date,
        Self::Checkbox,
        Self::Link,
    ];

    /// The name of the kind for a person, such as "One choice".
    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Text => "Text",
            Self::Number => "Number",
            Self::Choice => "One choice",
            Self::Choices => "Many choices",
            Self::Date => "Date",
            Self::Checkbox => "Checkbox",
            Self::Link => "Web link",
            Self::Relation(_) => "Link to pages",
        }
    }

    /// The code that the database keeps. A released kind keeps its code.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Title => 0,
            Self::Text => 1,
            Self::Number => 2,
            Self::Choice => 3,
            Self::Choices => 4,
            Self::Date => 5,
            Self::Checkbox => 6,
            Self::Link => 7,
            Self::Relation(_) => 8,
        }
    }

    /// The database of a field that links to pages.
    pub fn target(self) -> Option<PageId> {
        match self {
            Self::Relation(target) => Some(target),
            Self::Title
            | Self::Text
            | Self::Number
            | Self::Choice
            | Self::Choices
            | Self::Date
            | Self::Checkbox
            | Self::Link => None,
        }
    }

    /// The kind with this code and target, or `None` when no kind has them.
    pub(crate) fn from_code(code: u8, target: Option<PageId>) -> Option<Self> {
        [Self::Title]
            .into_iter()
            .chain(Self::SIMPLE)
            .chain(target.map(Self::Relation))
            .find(|kind| kind.code() == code)
    }

    /// Whether the values are choices of the field.
    pub fn has_choices(self) -> bool {
        matches!(self, Self::Choice | Self::Choices)
    }

    /// Whether the user types the value as text in the cell.
    pub fn is_typed(self) -> bool {
        matches!(self, Self::Title | Self::Text | Self::Number | Self::Link)
    }

    /// Whether a view can group its rows by the field: each row must have at most one value.
    pub fn groups(self) -> bool {
        match self {
            Self::Text | Self::Number | Self::Choice | Self::Date | Self::Checkbox | Self::Link => {
                true
            }
            Self::Title | Self::Choices | Self::Relation(_) => false,
        }
    }
}

/// A field of a database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The id.
    pub id: FieldId,
    /// The name, such as "Status".
    pub name: String,
    /// The type of the values.
    pub kind: FieldKind,
    /// The order key among the fields of the database.
    pub(crate) order_key: String,
}

/// One choice of a field, such as "Done".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The id.
    pub id: ChoiceId,
    /// The field of the choice.
    pub field: FieldId,
    /// The name.
    pub name: String,
    /// The colour of its chip.
    pub colour: Colour,
    /// The order key among the choices of the field.
    pub(crate) order_key: String,
}
