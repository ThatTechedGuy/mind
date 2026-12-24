//! What: This file is responsible for the content of a database: its fields, choices, views, and
//! values. It also defines the changes to it.
//! Why: an app shows a change at once, and the database file gets it later. Undo must put back the
//! exact old state. One type of change serves the memory, the file, and Undo, as an `Op` does for
//! the text of a note.
//! How: each `Change` sets one thing to a value, or removes it for `None`. Its inverse is the same
//! change with the old value, thus it is exact. The rows are not here: they are the pages inside the
//! database in the `PageTree`, which also has their titles and their order. A page that is in the
//! Trash keeps its values here, thus they come back with it.

use std::collections::HashMap;

use super::{Cell, Choice, ChoiceId, Field, FieldId, FieldKind, Value, View, ViewId};
use crate::{PageId, PageTree};

/// One change to a database.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Makes, changes, or removes a field. A field goes after its choices and its values: see
    /// `DatabaseContent::remove_field`.
    Field(FieldId, Option<Field>),
    /// Makes, changes, or removes a choice.
    Choice(ChoiceId, Option<Choice>),
    /// Makes, changes, or removes a view.
    View(ViewId, Option<View>),
    /// Gives a row a value of a field, or clears it.
    Value(PageId, FieldId, Option<Value>),
}

/// The fields, the choices, the views, and the values of one database.
#[derive(Debug, Clone, PartialEq)]
pub struct DatabaseContent {
    /// The page of the database.
    pub(crate) id: PageId,
    /// The fields, in the order of their keys. The title is always one of them.
    pub(crate) fields: Vec<Field>,
    /// The choices of all the fields.
    pub(crate) choices: HashMap<ChoiceId, Choice>,
    /// The views, in the order of their keys.
    pub(crate) views: Vec<View>,
    /// The values of each page. A page has few fields, thus a short list is faster than a map.
    pub(crate) values: HashMap<PageId, Vec<(FieldId, Value)>>,
}

impl DatabaseContent {
    /// The page of the database.
    pub fn id(&self) -> PageId {
        self.id
    }

    /// Whether `other` has the same fields, choices, and views. The values can differ.
    pub fn has_same_parts(&self, other: &Self) -> bool {
        self.fields == other.fields && self.choices == other.choices && self.views == other.views
    }

    /// The fields, in their order. The title is first.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// The field `id`, or `None` when it is gone.
    pub fn field(&self, id: FieldId) -> Option<&Field> {
        self.fields.iter().find(|field| field.id == id)
    }

    /// The choices of the field `field`, in their order.
    pub fn choices(&self, field: FieldId) -> Vec<&Choice> {
        let mut choices: Vec<&Choice> = self
            .choices
            .values()
            .filter(|choice| choice.field == field)
            .collect();
        choices.sort_by(|a, b| (&a.order_key, a.id).cmp(&(&b.order_key, b.id)));
        choices
    }

    /// The choice `id`, or `None` when it is gone.
    pub fn choice(&self, id: ChoiceId) -> Option<&Choice> {
        self.choices.get(&id)
    }

    /// The views, in their order.
    pub fn views(&self) -> &[View] {
        &self.views
    }

    /// The view `id`, or `None` when it is gone.
    pub fn view(&self, id: ViewId) -> Option<&View> {
        self.views.iter().find(|view| view.id == id)
    }

    /// The value of the field `field` on the row `row`. The title is not a value: see `cell`.
    pub fn value(&self, row: PageId, field: FieldId) -> Option<&Value> {
        self.values
            .get(&row)?
            .iter()
            .find(|(id, _)| *id == field)
            .map(|(_, value)| value)
    }

    /// What the cell of the field `field` on the row `row` shows. `tree` has the titles.
    pub fn cell<'a>(&'a self, tree: &'a PageTree, row: PageId, field: &Field) -> Cell<'a> {
        if field.kind == FieldKind::Title {
            return match tree.page(row).map_or("", |page| page.title()) {
                "" => Cell::Empty,
                title => Cell::Text(title),
            };
        }
        self.value(row, field.id).map_or(Cell::Empty, Value::cell)
    }

    /// Does `changes` one after the other. Returns the changes that take them back, in the order to
    /// do them.
    pub fn apply(&mut self, changes: Vec<Change>) -> Vec<Change> {
        let mut inverse: Vec<Change> = changes
            .into_iter()
            .map(|change| self.apply_one(change))
            .collect();
        inverse.reverse();
        inverse
    }

    fn apply_one(&mut self, change: Change) -> Change {
        match change {
            Change::Field(id, field) => {
                let old = replace(&mut self.fields, field, |field| field.id == id);
                self.fields
                    .sort_by(|a, b| (&a.order_key, a.id).cmp(&(&b.order_key, b.id)));
                Change::Field(id, old)
            }
            Change::Choice(id, choice) => Change::Choice(
                id,
                match choice {
                    Some(choice) => self.choices.insert(id, choice),
                    None => self.choices.remove(&id),
                },
            ),
            Change::View(id, view) => {
                let old = replace(&mut self.views, view, |view| view.id == id);
                self.views
                    .sort_by(|a, b| (&a.order_key, a.id).cmp(&(&b.order_key, b.id)));
                Change::View(id, old)
            }
            Change::Value(row, field, value) => {
                let values = self.values.entry(row).or_default();
                let old = replace(values, value.map(|value| (field, value)), |(id, _)| {
                    *id == field
                });
                if values.is_empty() {
                    self.values.remove(&row);
                }
                Change::Value(row, field, old.map(|(_, value)| value))
            }
        }
    }
}

/// Puts `new` in the place of the item that `is_it` finds, at the end when there is none, or removes
/// the item for `None`. Returns the old item.
fn replace<T>(items: &mut Vec<T>, new: Option<T>, is_it: impl Fn(&T) -> bool) -> Option<T> {
    match (items.iter().position(is_it), new) {
        (Some(index), Some(new)) => Some(std::mem::replace(&mut items[index], new)),
        (Some(index), None) => Some(items.remove(index)),
        (None, new) => {
            items.extend(new);
            None
        }
    }
}
