//! What: This file is responsible for the changes that a command makes to the views of a database.
//! Why: each app must add, change, and remove a view in the same way: a new view goes to the end, a
//! board has a field for its columns, and the last view stays.
//! How: methods of `DatabaseContent` that read the content and give `Change`s, as the methods of `edit`
//! do.

use std::iter;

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
        let has_choice = self.group_fields(layout).next().is_some();
        let mut changes = match layout {
            Layout::Board if !has_choice => self.add_status(),
            Layout::Board | Layout::Table => Vec::new(),
        };
        let id = view.id;
        changes.push(Change::View(id, Some(view)));
        (id, changes)
    }

    /// Adds the field "Status" with three choices, for the columns of a board. It gets another name when a
    /// field has this one, such as "Status 2".
    pub fn add_status(&self) -> Vec<Change> {
        let is_free = |name: &String| {
            let mut fields = self.fields.iter();
            !fields.any(|field| field.name.to_lowercase() == name.to_lowercase())
        };
        let mut names = iter::once("Status".to_owned()).chain((2..).map(|n| format!("Status {n}")));
        let field = Field {
            id: FieldId::new(),
            name: names.find(is_free).expect("the names have no end"),
            kind: FieldKind::Choice,
            order_key: key_at_end(self.last_field_key()),
        };
        let mut last = String::new();
        let choices = ["Not started", "In progress", "Done"];
        let choices: Vec<Choice> = (choices.into_iter().enumerate())
            .map(|(count, name)| new_choice(field.id, name, &mut last, count))
            .collect();
        let choices = choices.into_iter();
        [Change::Field(field.id, Some(field))]
            .into_iter()
            .chain(choices.map(|choice| Change::Choice(choice.id, Some(choice))))
            .collect()
    }

    /// The fields that `view` shows, in their order.
    pub fn shown_fields(&self, view: &View) -> impl Iterator<Item = &Field> {
        let hidden = &view.settings.hidden;
        (self.fields.iter()).filter(move |field| !hidden.contains(&field.id))
    }

    /// Moves the field `id` past the next field that `view` shows, to the right or to the left. At an
    /// end, it stays.
    pub fn step_field(&self, view: &View, id: FieldId, right: bool) -> Vec<Change> {
        let shown: Vec<FieldId> = self.shown_fields(view).map(|field| field.id).collect();
        let Some(index) = shown.iter().position(|shown| *shown == id) else {
            return Vec::new();
        };
        let next = match right {
            true => shown.get(index + 1),
            false => index.checked_sub(1).map(|index| &shown[index]),
        };
        let Some(&next) = next else {
            return Vec::new();
        };
        let before = match right {
            false => Some(next),
            true => {
                let mut fields = self.fields.iter().skip_while(|field| field.id != next);
                fields.nth(1).map(|field| field.id)
            }
        };
        self.move_field(id, before)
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
