//! What: This file is responsible for the content of a copy of a database.
//! Why: each field, choice, and view of the copy needs its own id. The values and the settings of the
//! views have those ids in them, thus they must change with them, or a filter of the copy tests a field
//! of the first database.
//! How: `copied` gives new ids to the fields, the choices, and the views, and gives the changes that make
//! the content of the copy from nothing. An id that has no new id stays as it is, such as a link to a row
//! of another database.

use std::collections::HashMap;

use crate::{
    PageId,
    databases::{
        Change, Choice, ChoiceId, DatabaseContent, Field, FieldId, FieldKind, Filter, Sort, Value,
        View, ViewId, ViewSettings,
    },
};

/// The new ids of the parts of the copy.
struct NewIds<'a> {
    fields: HashMap<FieldId, FieldId>,
    choices: HashMap<ChoiceId, ChoiceId>,
    rows: &'a HashMap<PageId, PageId>,
}

impl NewIds<'_> {
    fn field(&self, id: FieldId) -> FieldId {
        self.fields.get(&id).copied().unwrap_or(id)
    }

    fn value(&self, value: &Value) -> Value {
        match value {
            Value::Choices(choices) => Value::Choices(renewed(choices, &self.choices)),
            Value::Pages(pages) => Value::Pages(renewed(pages, self.rows)),
            Value::Text(_) | Value::Number(_) | Value::Date(_) | Value::Checked => value.clone(),
        }
    }

    fn settings(&self, settings: &ViewSettings) -> ViewSettings {
        let filters = settings.filters.iter().map(|filter| Filter {
            field: self.field(filter.field),
            test: filter.test,
            value: filter.value.as_ref().map(|value| self.value(value)),
        });
        let sorts = settings.sorts.iter().map(|sort| Sort {
            field: self.field(sort.field),
            ..*sort
        });
        let widths = settings.widths.iter();
        ViewSettings {
            filters: filters.collect(),
            sorts: sorts.collect(),
            group: settings.group.map(|id| self.field(id)),
            hidden: renewed(&settings.hidden, &self.fields),
            widths: widths
                .map(|(id, width)| (self.field(*id), *width))
                .collect(),
        }
    }
}

/// `ids` with the new id of each one that has a new id.
fn renewed<T: Copy + Eq + std::hash::Hash>(ids: &[T], new: &HashMap<T, T>) -> Vec<T> {
    let id = |id: &T| new.get(id).copied().unwrap_or(*id);
    ids.iter().map(id).collect()
}

impl DatabaseContent {
    /// The changes that make the content of the database `copy`, which is a copy of this one. `rows` has
    /// the copy of each row. The values of the other pages, such as those in the Trash, stay out.
    pub(in crate::databases) fn copied(
        &self,
        copy: PageId,
        rows: &HashMap<PageId, PageId>,
    ) -> Vec<Change> {
        let new = NewIds {
            fields: (self.fields.iter())
                .map(|field| (field.id, FieldId::new()))
                .collect(),
            choices: (self.choices.keys())
                .map(|&id| (id, ChoiceId::new()))
                .collect(),
            rows,
        };
        let fields = self.fields.iter().map(|field| {
            let id = new.field(field.id);
            let kind = match field.kind {
                // A link to the rows of the same database links to the rows of the copy.
                FieldKind::Relation(target) if target == self.id => FieldKind::Relation(copy),
                kind => kind,
            };
            let field = Field {
                id,
                kind,
                ..field.clone()
            };
            Change::Field(id, Some(field))
        });
        let choices = self.choices.values().map(|choice| {
            let id = new.choices[&choice.id];
            let choice = Choice {
                id,
                field: new.field(choice.field),
                ..choice.clone()
            };
            Change::Choice(id, Some(choice))
        });
        let views = self.views.iter().map(|view| {
            let id = ViewId::new();
            let view = View {
                id,
                settings: new.settings(&view.settings),
                ..view.clone()
            };
            Change::View(id, Some(view))
        });
        let values = self.values.iter().flat_map(|(row, values)| {
            let values = rows.get(row).map(|row| (row, values)).into_iter();
            values.flat_map(|(row, values)| {
                let values = values.iter();
                values.map(|(field, value)| {
                    Change::Value(*row, new.field(*field), Some(new.value(value)))
                })
            })
        });
        // The fields go first: the choices and the values need them in the file.
        fields.chain(choices).chain(views).chain(values).collect()
    }
}
