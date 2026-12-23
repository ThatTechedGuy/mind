//! What: This file is responsible for the changes that a command makes to the views of a database.
//! Why: each app must add, change, and remove a view in the same way: a new view goes to the end, a
//! board has a field for its columns, and the last view stays.
//! How: methods of `DatabaseContent` that read the content and give `Change`s, as the methods of `edit`
//! do.

use super::{
    edit::{edited, key_at_end, rename},
    text::new_choice,
};
use crate::databases::{
    Change, Choice, DatabaseContent, Field, FieldId, FieldKind, Filter, FilterTest, Layout, Value,
    View, ViewId, ViewSettings,
};

/// A new view after the key `last`, with the name of its layout.
pub(in crate::databases) fn new_view(layout: Layout, last: &str) -> View {
    View {
        id: ViewId::new(),
        name: layout.name().to_owned(),
        layout,
        settings: ViewSettings::default(),
        order_key: key_at_end(last),
    }
}

impl Filter {
    /// A new filter of `field`, with the first test of its kind. A checkbox has only one value, thus its
    /// filter is ready. The other filters do nothing until the user gives them a value.
    pub fn new(field: &Field) -> Self {
        Self {
            field: field.id,
            test: FilterTest::of(field.kind)[0],
            value: (field.kind == FieldKind::Checkbox).then_some(Value::Checked),
        }
    }
}

impl DatabaseContent {
    /// Adds a view with the layout `layout` at the end. Returns its id also. A board needs a field of
    /// one choice: when the database has none, it gets the field "Status" with three choices.
    pub fn add_view(&self, layout: Layout) -> (ViewId, Vec<Change>) {
        let last = self.views.last().map_or("", |view| &view.order_key);
        let view = new_view(layout, last);
        let mut changes = Vec::new();
        let has_choice = |field: &Field| field.kind == FieldKind::Choice;
        if layout == Layout::Board && !self.fields.iter().any(has_choice) {
            let field = Field {
                id: FieldId::new(),
                name: "Status".to_owned(),
                kind: FieldKind::Choice,
                order_key: key_at_end(self.last_field_key()),
            };
            let mut last = String::new();
            let choices = ["Not started", "In progress", "Done"];
            let choices: Vec<Choice> = (choices.into_iter().enumerate())
                .map(|(count, name)| new_choice(field.id, name, &mut last, count))
                .collect();
            changes.push(Change::Field(field.id, Some(field)));
            changes.extend(
                choices
                    .into_iter()
                    .map(|choice| Change::Choice(choice.id, Some(choice))),
            );
        }
        let id = view.id;
        changes.push(Change::View(id, Some(view)));
        (id, changes)
    }

    /// Changes the view `id` with `edit`, such as its name or its filters.
    pub fn edit_view(&self, id: ViewId, edit: impl FnOnce(&mut View)) -> Vec<Change> {
        edited(self.view(id), edit, |view| Change::View(id, Some(view)))
    }

    /// Removes the view `id`. The last view stays: with none, the rows would not show.
    pub fn remove_view(&self, id: ViewId) -> Vec<Change> {
        match self.view(id).filter(|_| self.views.len() > 1) {
            Some(_) => vec![Change::View(id, None)],
            None => Vec::new(),
        }
    }

    /// Gives the view `id` the name `name`. An empty name keeps the old one.
    pub fn rename_view(&self, id: ViewId, name: &str) -> Vec<Change> {
        self.edit_view(id, |view| rename(&mut view.name, name))
    }
}
