//! What: This file is responsible for a view of a database. A view has a name, a layout, and its own
//! filters, sorts, group, hidden fields, and widths of the columns.
//! Why: the user looks at the same rows in many ways. Each view keeps its own settings.
//! How: `ViewSettings` goes to the database file as JSON text. The ids in it can be of a field that is
//! gone: the rules skip them, thus Undo of the removal of a field also brings its filters back. The
//! names of the fields and the variants are in the file, thus a released name does not change.

use serde::{Deserialize, Serialize};

use super::{FieldId, FieldKind, Value};
use crate::Direction;

id! {
    /// The id of a view. It does not change for the life of the view.
    ViewId
}

/// How a view shows the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// A table, with one line for each row.
    Table,
    /// Cards in columns, with one column for each choice of a field.
    Board,
}

impl Layout {
    /// The layouts, in the order of the menu.
    pub const ALL: [Self; 2] = [Self::Table, Self::Board];

    /// The name of the layout, which is also the first name of a new view.
    pub fn name(self) -> &'static str {
        match self {
            Self::Table => "Table",
            Self::Board => "Board",
        }
    }

    /// The code that the database keeps. A released layout keeps its code.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Table => 0,
            Self::Board => 1,
        }
    }

    /// The layout with this code, or `None` when no layout has it.
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|layout| layout.code() == code)
    }
}

/// A view of a database.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The id.
    pub id: ViewId,
    /// The name, such as "By status".
    pub name: String,
    /// How the view shows the rows.
    pub layout: Layout,
    /// The filters, the sorts, the group, and the columns.
    pub settings: ViewSettings,
    /// The order key among the views of the database.
    pub(crate) order_key: String,
}

/// What a view shows, and in which order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    /// A row must pass all of these.
    pub filters: Vec<Filter>,
    /// The first sort is the strongest. With no sort, the rows are in the order of the pages.
    pub sorts: Vec<Sort>,
    /// The field that gives the groups of a table, or the columns of a board.
    pub group: Option<FieldId>,
    /// The fields that the view does not show.
    pub hidden: Vec<FieldId>,
    /// The widths of the columns that the user changed, in pixels at 100% zoom.
    pub widths: Vec<(FieldId, f32)>,
}

impl ViewSettings {
    /// The width of the column of `field` that the user set, or `None` for the usual width.
    pub fn width(&self, field: FieldId) -> Option<f32> {
        self.widths
            .iter()
            .find(|(id, _)| *id == field)
            .map(|(_, width)| *width)
    }

    /// Gives the column of `field` the width `width`.
    pub fn set_width(&mut self, field: FieldId, width: f32) {
        self.widths.retain(|(id, _)| *id != field);
        self.widths.push((field, width));
    }

    /// Sorts by `field` only, or by nothing for `None`.
    pub fn sort_by(&mut self, field: FieldId, direction: Option<Direction>) {
        self.sorts = direction
            .map(|direction| Sort { field, direction })
            .into_iter()
            .collect();
    }

    /// Hides `field`, or shows it again.
    pub fn toggle_hidden(&mut self, field: FieldId) {
        match self.hidden.iter().position(|id| *id == field) {
            Some(index) => drop(self.hidden.remove(index)),
            None => self.hidden.push(field),
        }
    }
}

/// One filter of a view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    /// The field that the filter examines.
    pub field: FieldId,
    /// The test.
    pub test: FilterTest,
    /// The value to test with. While it is `None`, each row passes, unless the test needs no value.
    pub value: Option<Value>,
}

/// The test of a filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterTest {
    /// The cell has this value. For choices and pages: it has at least one of them.
    Is,
    /// The opposite of `Is`.
    IsNot,
    /// The text has this text in it.
    Contains,
    /// The opposite of `Contains`.
    DoesNotContain,
    /// The number is larger, or the day is later.
    Over,
    /// The number is smaller, or the day is earlier.
    Under,
    /// The cell has no value.
    Empty,
    /// The cell has a value.
    NotEmpty,
}

impl FilterTest {
    /// The tests for a field of the kind `kind`. The first is the test of a new filter.
    pub fn of(kind: FieldKind) -> &'static [Self] {
        match kind {
            FieldKind::Title | FieldKind::Text | FieldKind::Link => &[
                Self::Contains,
                Self::DoesNotContain,
                Self::Is,
                Self::IsNot,
                Self::Empty,
                Self::NotEmpty,
            ],
            FieldKind::Number | FieldKind::Date => &[
                Self::Is,
                Self::IsNot,
                Self::Over,
                Self::Under,
                Self::Empty,
                Self::NotEmpty,
            ],
            FieldKind::Choice | FieldKind::Choices | FieldKind::Relation(_) => {
                &[Self::Is, Self::IsNot, Self::Empty, Self::NotEmpty]
            }
            FieldKind::Checkbox => &[Self::Is, Self::IsNot],
        }
    }

    /// The name of the test for a field of the kind `kind`, such as "is after" for a day.
    pub fn name(self, kind: FieldKind) -> &'static str {
        let many = matches!(kind, FieldKind::Choices | FieldKind::Relation(_));
        match self {
            Self::Is if many => "contains",
            Self::IsNot if many => "does not contain",
            Self::Is => "is",
            Self::IsNot => "is not",
            Self::Contains => "contains",
            Self::DoesNotContain => "does not contain",
            Self::Over if kind == FieldKind::Date => "is after",
            Self::Under if kind == FieldKind::Date => "is before",
            Self::Over => "is more than",
            Self::Under => "is less than",
            Self::Empty => "is empty",
            Self::NotEmpty => "is not empty",
        }
    }

    /// Whether the test needs a value.
    pub fn needs_value(self) -> bool {
        !matches!(self, Self::Empty | Self::NotEmpty)
    }
}

/// One sort of a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sort {
    /// The field that gives the order.
    pub field: FieldId,
    /// Smallest first, or largest first. A row with no value is last in both,
    /// except a row with an unchecked checkbox.
    pub direction: Direction,
}
