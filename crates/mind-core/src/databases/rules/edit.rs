//! What: This file is responsible for the changes that a command makes to the fields, the choices, and
//! the views of a database.
//! Why: each app must change a database in the same way: a new field goes to the end, a field that goes
//! takes its values with it, and a change of type keeps the values that fit.
//! How: methods of `DatabaseContent` that read the content and give `Change`s. They change nothing. The
//! app does the changes with `DatabaseContent::apply`, which gives the changes of Undo, and saves them.

use std::collections::HashSet;

use mind_editor::Colour;

use super::text::{Reader, new_choice};
use crate::{
    PageId, PageTree,
    databases::{
        Change, Choice, ChoiceId, DatabaseContent, Field, FieldId, FieldKind, Layout, Value, View,
        ViewId, ViewSettings,
    },
    pages::rules::order_keys::{key_between, keys_after},
};

/// The changes of a command that can lose values.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldEdit {
    /// The changes.
    pub changes: Vec<Change>,
    /// The number of values that do not fit the new type, and go.
    pub lost: usize,
}

/// The order key after `last`, or the first key when `last` is empty.
pub(super) fn key_at_end(last: &str) -> String {
    key_between(last, None, 1)
}

/// The title field of a new database.
pub(in crate::databases) fn new_title_field() -> Field {
    Field {
        id: FieldId::new(),
        name: "Name".to_owned(),
        kind: FieldKind::Title,
        order_key: key_at_end(""),
    }
}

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

impl DatabaseContent {
    /// The key of the last field, which is never empty: the title is always there.
    fn last_field_key(&self) -> &str {
        self.fields.last().map_or("", |field| &field.order_key)
    }

    /// Adds a field of the kind `kind` at the end. Its name is the name of the kind, with a number when
    /// another field has that name. Returns its id also.
    pub fn add_field(&self, kind: FieldKind) -> (FieldId, Vec<Change>) {
        let names: HashSet<&str> = self.fields.iter().map(|field| &*field.name).collect();
        let name = match names.contains(kind.name()) {
            false => kind.name().to_owned(),
            true => (2..)
                .map(|number| format!("{} {number}", kind.name()))
                .find(|name| !names.contains(name.as_str()))
                .expect("the numbers do not end"),
        };
        let field = Field {
            id: FieldId::new(),
            name,
            kind,
            order_key: key_at_end(self.last_field_key()),
        };
        (field.id, vec![Change::Field(field.id, Some(field))])
    }

    /// Changes the field `id` with `edit`, such as its name. Use `change_kind` for its kind.
    pub fn edit_field(&self, id: FieldId, edit: impl FnOnce(&mut Field)) -> Vec<Change> {
        edited(self.field(id), edit, |field| Change::Field(id, Some(field)))
    }

    /// Removes the field `id` with its choices and its values. The title stays: a row always has one.
    pub fn remove_field(&self, id: FieldId) -> Vec<Change> {
        if self
            .field(id)
            .is_none_or(|field| field.kind == FieldKind::Title)
        {
            return Vec::new();
        }
        let values = self
            .pages_with(id)
            .map(|page| Change::Value(page, id, None));
        let choices = self.choices(id).into_iter();
        let choices = choices.map(|choice| Change::Choice(choice.id, None));
        values
            .chain(choices)
            .chain([Change::Field(id, None)])
            .collect()
    }

    /// The pages with a value of the field `id`.
    fn pages_with(&self, id: FieldId) -> impl Iterator<Item = PageId> {
        let has = move |values: &[(FieldId, Value)]| values.iter().any(|(field, _)| *field == id);
        self.values
            .iter()
            .filter(move |(_, values)| has(values))
            .map(|(page, _)| *page)
    }

    /// Moves the field `id` in front of the field `before`, or to the end for `None`. The title stays
    /// first.
    pub fn move_field(&self, id: FieldId, before: Option<FieldId>) -> Vec<Change> {
        let title = |id| {
            self.field(id)
                .is_none_or(|field| field.kind == FieldKind::Title)
        };
        let index = self.fields.iter().position(|field| field.id == id);
        let next = index.and_then(|index| self.fields.get(index + 1));
        // In front of itself, or of the field after it, is its place now.
        if title(id) || before == Some(id) || before == next.map(|field| field.id) {
            return Vec::new();
        }
        let others: Vec<&Field> = self.fields.iter().filter(|field| field.id != id).collect();
        let at = match before {
            None => others.len(),
            Some(before) if title(before) => return Vec::new(),
            Some(before) => others
                .iter()
                .position(|field| field.id == before)
                .unwrap_or(others.len()),
        };
        let low = at
            .checked_sub(1)
            .map_or("", |index| &*others[index].order_key);
        // Most times one key. When no short key fits, the next fields also get new keys.
        let keys = keys_after(low, others[at..].iter().map(|field| &*field.order_key));
        let moved = self
            .field(id)
            .into_iter()
            .chain(others[at..].iter().copied());
        moved
            .zip(keys)
            .map(|(field, order_key)| {
                let field = Field {
                    order_key,
                    ..field.clone()
                };
                Change::Field(field.id, Some(field))
            })
            .collect()
    }

    /// Gives the field `id` the kind `kind`. Each value whose text fits the new kind stays, and `lost`
    /// counts the others. A text that becomes a choice makes the choice. The title keeps its kind.
    pub fn change_kind(&self, tree: &PageTree, id: FieldId, kind: FieldKind) -> FieldEdit {
        let mut edit = FieldEdit {
            changes: Vec::new(),
            lost: 0,
        };
        let Some(field) = self.field(id).filter(|field| {
            field.kind != kind && field.kind != FieldKind::Title && kind != FieldKind::Title
        }) else {
            return edit;
        };
        // The rows in their order, thus the new choices are in this order also. Then the pages that
        // are in the Trash, which keep their values.
        let mut pages: Vec<PageId> = tree.children(Some(self.id)).to_vec();
        let shown: HashSet<PageId> = pages.iter().copied().collect();
        let mut hidden: Vec<PageId> = self.values.keys().copied().collect();
        hidden.retain(|page| !shown.contains(page));
        hidden.sort_unstable();
        pages.append(&mut hidden);

        let mut reader = Reader::new(self, tree, id, kind);
        for page in pages {
            let Some(value) = self.value(page, id) else {
                continue;
            };
            let new = match value {
                // The choices stay the same choices, also when two of them have one name.
                Value::Choices(choices) if kind.has_choices() => {
                    let known: Vec<ChoiceId> = (choices.iter().copied())
                        .filter(|choice| self.choices.contains_key(choice))
                        .collect();
                    let room = if kind == FieldKind::Choice {
                        1
                    } else {
                        known.len()
                    };
                    edit.lost += usize::from(known.len() > room);
                    Value::Choices(known.into_iter().take(room).collect()).not_empty()
                }
                value => {
                    let text = self.value_text(tree, value);
                    reader.read(&text).unwrap_or_else(|_| {
                        edit.lost += 1;
                        None
                    })
                }
            };
            if new.as_ref() != Some(value) {
                edit.changes.push(Change::Value(page, id, new));
            }
        }
        // The field and its choices go first: a value needs them in the file.
        let field = Field {
            kind,
            ..field.clone()
        };
        let first = [Change::Field(id, Some(field))].into_iter();
        edit.changes = first.chain(reader.made()).chain(edit.changes).collect();
        edit
    }

    /// Adds a choice with the name `name` at the end of the choices of the field `field`. Returns its
    /// id also.
    pub fn add_choice(&self, field: FieldId, name: &str) -> (ChoiceId, Vec<Change>) {
        let choices = self.choices(field);
        let mut last = choices
            .last()
            .map_or(String::new(), |choice| choice.order_key.clone());
        let choice = new_choice(field, name.trim(), &mut last, choices.len());
        (choice.id, vec![Change::Choice(choice.id, Some(choice))])
    }

    /// Gives the choice `id` a new name or a new colour.
    pub fn edit_choice(&self, id: ChoiceId, name: &str, colour: Colour) -> Vec<Change> {
        let edit = |choice: &mut Choice| {
            choice.name = name.trim().to_owned();
            choice.colour = colour;
        };
        edited(self.choice(id), edit, |choice| {
            Change::Choice(id, Some(choice))
        })
    }

    /// Removes the choice `id`. The rows keep it in their values, where no view shows it, thus Undo
    /// brings it back on each row.
    pub fn remove_choice(&self, id: ChoiceId) -> Vec<Change> {
        let choice = self.choice(id);
        choice
            .map(|_| Change::Choice(id, None))
            .into_iter()
            .collect()
    }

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
}

/// The change to `item` after `edit`, or none when the item is gone or did not change.
fn edited<T: Clone + PartialEq>(
    item: Option<&T>,
    edit: impl FnOnce(&mut T),
    change: impl FnOnce(T) -> Change,
) -> Vec<Change> {
    let Some(old) = item else {
        return Vec::new();
    };
    let mut new = old.clone();
    edit(&mut new);
    match new == *old {
        true => Vec::new(),
        false => vec![change(new)],
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Change, FieldKind, Value,
        databases::fixtures::{Sample, in_order},
        read_date,
    };

    /// Each kind changes to each other kind, with random values. A value stays when its text fits the
    /// new kind: it then has the same text. The others go, and `lost` counts them. Undo is exact.
    #[test]
    fn a_change_of_type_keeps_the_values_that_fit_and_counts_the_others() {
        let kinds = |sample: &Sample| {
            FieldKind::SIMPLE
                .into_iter()
                .chain([FieldKind::Relation(sample.other)])
                .collect::<Vec<_>>()
        };
        for from in 0..8 {
            for to in 0..8 {
                let mut sample = Sample::new(40, 7 + from as u64);
                sample.fill();
                let (from, to) = (kinds(&sample)[from], kinds(&sample)[to]);
                let field = sample.field(from);
                let before = sample.content.clone();
                let edit = before.change_kind(&sample.tree, field.id, to);
                if from == to {
                    assert_eq!((edit.changes.len(), edit.lost), (0, 0));
                    continue;
                }
                let undo = sample.content.apply(edit.changes);
                let new = sample.content.field(field.id).unwrap().clone();
                assert_eq!((new.kind, &new.name), (to, &field.name));
                let mut lost = 0;
                for row in sample.rows() {
                    let old_text = before.text(&sample.tree, row, &field);
                    let new_text = sample.content.text(&sample.tree, row, &new);
                    let shortened = from == FieldKind::Choices
                        && to == FieldKind::Choice
                        && matches!(before.value(row, field.id),
                            Some(Value::Choices(choices)) if choices.len() > 1);
                    // A checkbox reads 1 and 0 as "Yes" and "No".
                    let is_bit = to == FieldKind::Checkbox && ["0", "1"].contains(&&*old_text);
                    match sample.content.value(row, field.id) {
                        value if is_bit => assert_eq!(value.is_some(), old_text == "1"),
                        None => lost += usize::from(!old_text.is_empty()),
                        Some(_) if shortened => {
                            lost += 1;
                            assert!(old_text.starts_with(&format!("{new_text}, ")));
                        }
                        Some(_) => assert_eq!(new_text, old_text, "{from:?} to {to:?}"),
                    }
                }
                assert_eq!(edit.lost, lost, "{from:?} to {to:?}");
                sample.content.apply(undo);
                assert_eq!(in_order(sample.content), in_order(before));
            }
        }
    }

    /// The names of the fields after each move, and the moves that do nothing.
    #[test]
    fn a_field_moves_in_front_of_another_and_the_title_stays_first() {
        let mut sample = Sample::new(0, 1);
        for _ in 0..300 {
            let ids: Vec<_> = sample
                .content
                .fields()
                .iter()
                .map(|field| field.id)
                .collect();
            let moved = ids[sample.below(ids.len())];
            let before = ids.get(sample.below(ids.len() + 1)).copied();
            let mut expected = ids.clone();
            if moved != ids[0] && before != Some(ids[0]) && before != Some(moved) {
                expected.retain(|id| *id != moved);
                let at = expected.iter().position(|id| Some(*id) == before);
                expected.insert(at.unwrap_or(expected.len()), moved);
            }
            let old = sample.content.clone();
            let changes = old.move_field(moved, before);
            assert_eq!(changes.is_empty(), expected == ids);
            let undo = sample.content.apply(changes);
            let fields = sample.content.fields();
            assert!(fields.iter().map(|field| field.id).eq(expected));
            let mut back = sample.content.clone();
            back.apply(undo);
            assert_eq!(back, old);
            assert!(fields.iter().all(|field| field.order_key.len() <= 16));
        }
    }

    /// The last view and the title stay. A board of a database with no choices gets a field for its
    /// columns.
    #[test]
    fn the_parts_that_a_database_needs_stay() {
        let mut sample = Sample::new(3, 2);
        let title = sample.field(FieldKind::Title).id;
        let table = sample.content.views()[0].id;
        assert_eq!(sample.content.remove_field(title), []);
        assert_eq!(sample.content.remove_view(table), []);
        let kind = FieldKind::Text;
        assert_eq!(
            sample
                .content
                .change_kind(&sample.tree, title, kind)
                .changes,
            []
        );

        let choice = sample.field(FieldKind::Choice).id;
        let changes = sample.content.remove_field(choice);
        sample.content.apply(changes);
        let (board, changes) = sample.content.add_view(crate::Layout::Board);
        sample.content.apply(changes);
        let view = sample.content.view(board).unwrap();
        assert_eq!(sample.content.group_field(view).unwrap().name, "Status");
        // The rows with no choice, and the three choices.
        assert_eq!(sample.content.rows(&sample.tree, view).len(), 4);
        assert_eq!(sample.content.remove_view(table).len(), 1);
    }

    /// A paste reads the text that a copy gives, also for names with a comma, and a text that does not
    /// fit keeps the old value.
    #[test]
    fn a_copy_pastes_as_the_same_values() {
        let mut sample = Sample::new(30, 3);
        sample.fill();
        let (rows, fields) = (sample.rows(), sample.content.fields().to_vec());
        let text = sample.content.copy(&sample.tree, &rows, &fields);
        let same = sample
            .content
            .paste(&sample.tree, (&rows, &fields), (1, 1), &text);
        assert_eq!((same.misfits, same.size), (0, (30, 9)));
        assert_eq!(same.changes, []);

        let number = sample.field(FieldKind::Number);
        let choice = sample.field(FieldKind::Choice);
        let content = &sample.content;
        // One cell fills the selection, and the text past the end of the table goes nowhere.
        let fields = [number.clone(), choice.clone()];
        let fill = content.paste(&sample.tree, (&rows[..3], &fields), (2, 1), "1,234.5");
        let value = Some(Value::Number(1234.5));
        let expected = [0, 1].map(|row| Change::Value(rows[row], number.id, value.clone()));
        assert_eq!((fill.changes, fill.size), (expected.to_vec(), (2, 1)));
        let text = "x\tNew\tz\n1,5\tnew\nnan\tLOW\n1\t1";
        let paste = content.paste(&sample.tree, (&rows[..3], &fields), (1, 1), text);
        assert_eq!((paste.misfits, paste.size), (3, (3, 2)));
        // "New" and "new" are one new choice, and "LOW" is the choice that was there.
        let choices = |change: &&Change| matches!(change, Change::Choice(..));
        assert_eq!(paste.changes.iter().filter(choices).count(), 1);
        sample.content.apply(paste.changes);
        let text = |row| sample.content.text(&sample.tree, row, &choice);
        assert_eq!([rows[0], rows[1], rows[2]].map(text), ["New", "New", "Low"]);
    }

    #[test]
    fn a_day_reads_in_clear_forms_only() {
        let day = Some(jiff::civil::date(2026, 3, 4));
        for text in ["2026-03-04", " Mar 4, 2026", "March 4, 2026", "4 Mar 2026"] {
            assert_eq!(read_date(text), day, "{text}");
        }
        for text in ["3/4/2026", "4", "", "Mar 40, 2026", "tomorrow"] {
            assert_eq!(read_date(text), None, "{text}");
        }
    }
}
