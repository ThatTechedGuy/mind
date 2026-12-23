//! What: This file is responsible for the filters of a view. It tells whether a row passes a filter.
//! Why: each app and each assistant must show the same rows for the same filter.
//! How: `ready` checks a filter one time for all the rows, and gives its text small letters. `passes`
//! then reads one cell, and copies no value. A filter of a field that is gone, or that does not fit the
//! kind of its field now, does nothing.

use std::cmp::Ordering;

use crate::{
    PageId, PageTree,
    databases::{Cell, DatabaseContent, Field, FieldKind, Filter, FilterTest, Value},
};

/// A filter that is ready for many rows.
pub(super) struct Ready<'a> {
    pub(super) field: &'a Field,
    test: FilterTest,
    pub(super) value: Option<&'a Value>,
    /// The text of the filter, in small letters.
    text: String,
}

impl DatabaseContent {
    /// The filter with its field, or `None` when it does nothing: its field is gone, its test does not
    /// fit the kind of the field, or it has no value yet.
    pub(super) fn ready<'a>(&'a self, filter: &'a Filter) -> Option<Ready<'a>> {
        let field = self.field(filter.field)?;
        let fits = match (&filter.value, field.kind) {
            _ if !filter.test.needs_value() => true,
            (None, _) => false,
            (Some(Value::Text(_)), kind) => {
                matches!(kind, FieldKind::Title | FieldKind::Text | FieldKind::Link)
            }
            (Some(Value::Number(_)), kind) => kind == FieldKind::Number,
            (Some(Value::Choices(_)), kind) => kind.has_choices(),
            (Some(Value::Date(_)), kind) => kind == FieldKind::Date,
            (Some(Value::Checked), kind) => kind == FieldKind::Checkbox,
            (Some(Value::Pages(_)), kind) => kind.target().is_some(),
        };
        let fits = fits && FilterTest::of(field.kind).contains(&filter.test);
        fits.then(|| Ready {
            field,
            test: filter.test,
            value: filter.value.as_ref(),
            text: match &filter.value {
                Some(Value::Text(text)) => text.to_lowercase(),
                _ => String::new(),
            },
        })
    }

    /// Whether the row `row` passes `filter`.
    pub(super) fn passes(&self, tree: &PageTree, row: PageId, filter: &Ready) -> bool {
        let cell = self.cell(tree, row, filter.field);
        match filter.test {
            FilterTest::Empty => self.shows_nothing(tree, cell),
            FilterTest::NotEmpty => !self.shows_nothing(tree, cell),
            FilterTest::Is => is(cell, filter),
            FilterTest::IsNot => !is(cell, filter),
            FilterTest::Contains => contains(cell, filter),
            FilterTest::DoesNotContain => !contains(cell, filter),
            FilterTest::Over => compared(cell, filter) == Some(Ordering::Greater),
            FilterTest::Under => compared(cell, filter) == Some(Ordering::Less),
        }
    }

    /// Whether a view shows nothing in `cell`. A choice that is gone and a page in the Trash do not
    /// show.
    fn shows_nothing(&self, tree: &PageTree, cell: Cell) -> bool {
        match cell {
            Cell::Empty => true,
            Cell::Choices(choices) => !choices.iter().any(|id| self.choices.contains_key(id)),
            Cell::Pages(pages) => !pages.iter().any(|id| tree.page(*id).is_some()),
            Cell::Text(_) | Cell::Number(_) | Cell::Date(_) | Cell::Checked => false,
        }
    }
}

/// Whether `cell` has the value of `filter`.
fn is(cell: Cell, filter: &Ready) -> bool {
    match (cell, filter.value) {
        (Cell::Text(text), Some(Value::Text(_))) => text.to_lowercase() == filter.text,
        (Cell::Number(number), Some(Value::Number(value))) => number == *value,
        (Cell::Date(date), Some(Value::Date(value))) => date == *value,
        (Cell::Checked, Some(Value::Checked)) => true,
        (Cell::Choices(choices), Some(Value::Choices(wanted))) => {
            choices.iter().any(|id| wanted.contains(id))
        }
        (Cell::Pages(pages), Some(Value::Pages(wanted))) => {
            pages.iter().any(|id| wanted.contains(id))
        }
        _ => false,
    }
}

/// Whether the text of `cell` has the text of `filter` in it.
fn contains(cell: Cell, filter: &Ready) -> bool {
    matches!(cell, Cell::Text(text) if text.to_lowercase().contains(&filter.text))
}

/// The order of `cell` and the value of `filter`, or `None` when they do not compare.
fn compared(cell: Cell, filter: &Ready) -> Option<Ordering> {
    match (cell, filter.value) {
        (Cell::Number(number), Some(Value::Number(value))) => number.partial_cmp(value),
        (Cell::Date(date), Some(Value::Date(value))) => Some(date.cmp(value)),
        _ => None,
    }
}
