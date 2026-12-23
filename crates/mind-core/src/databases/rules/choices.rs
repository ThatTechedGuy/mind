//! What: This file is responsible for the choices of a field, and for the picks of the user in a list of
//! values, such as the choices of a field or the rows of a linked database.
//! Why: each app must show the same options for the typed text, and a pick must change a value in the
//! same way.
//! How: methods of `DatabaseContent` that read the content and give `Change`s or a new value, as the
//! methods of `edit` do. A pick that makes a choice gives the change that adds it also, thus the choice
//! and the value go into the file, and out of it, in one step.

use mind_editor::Colour;

use super::{
    edit::{edited, rename},
    text::new_choice,
};
use crate::{
    PageId, PageTree,
    databases::{Change, Choice, ChoiceId, DatabaseContent, Field, FieldId, Value},
};

/// One line of the list where the user picks a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickOption {
    /// A choice of the field.
    Choice(ChoiceId),
    /// A row of the linked database.
    Page(PageId),
    /// A new choice with this name.
    New(String),
}

impl PickOption {
    /// Whether `value` has this option.
    pub fn is_in(&self, value: Option<&Value>) -> bool {
        match (self, value) {
            (Self::Choice(id), Some(Value::Choices(ids))) => ids.contains(id),
            (Self::Page(id), Some(Value::Pages(ids))) => ids.contains(id),
            _ => false,
        }
    }
}

impl DatabaseContent {
    /// Adds a choice with the name `name` at the end of the choices of the field `field`. Returns its
    /// id also.
    pub(in crate::databases) fn add_choice(
        &self,
        field: FieldId,
        name: &str,
    ) -> (ChoiceId, Vec<Change>) {
        let choices = self.choices(field);
        let mut last = choices
            .last()
            .map_or(String::new(), |choice| choice.order_key.clone());
        let choice = new_choice(field, name.trim(), &mut last, choices.len());
        (choice.id, vec![Change::Choice(choice.id, Some(choice))])
    }

    /// Gives the choice `id` a new name or a new colour. An empty name keeps the old one.
    pub fn edit_choice(&self, id: ChoiceId, name: &str, colour: Colour) -> Vec<Change> {
        let edit = |choice: &mut Choice| {
            rename(&mut choice.name, name);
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

    /// The options of `field` whose name has `typed` in it, in their order. With `can_make`, a text that
    /// is not the name of a choice is the last option, which makes that choice.
    pub fn pick_options(
        &self,
        tree: &PageTree,
        field: &Field,
        typed: &str,
        can_make: bool,
    ) -> Vec<PickOption> {
        let typed = typed.trim();
        let wanted = typed.to_lowercase();
        let has = |name: &str| wanted.is_empty() || name.to_lowercase().contains(&wanted);
        if let Some(target) = field.kind.target() {
            let rows = tree.children(Some(target)).iter().copied();
            return rows
                .filter(|&id| tree.page(id).is_some_and(|page| has(page.title())))
                .map(PickOption::Page)
                .collect();
        }
        if !field.kind.has_choices() {
            return Vec::new();
        }
        let choices = self.choices(field.id);
        let is_new = can_make
            && !typed.is_empty()
            && !(choices.iter()).any(|choice| choice.name.to_lowercase() == wanted);
        choices
            .into_iter()
            .filter(|choice| has(&choice.name))
            .map(|choice| PickOption::Choice(choice.id))
            .chain(is_new.then(|| PickOption::New(typed.to_owned())))
            .collect()
    }

    /// The value after the user picks `option` for `field`, and the changes that must come before it. A
    /// pick of an option that `old` has takes it out. With `one`, the option takes the place of the
    /// old one, and a second pick of it changes nothing.
    pub fn pick(
        &self,
        field: FieldId,
        old: Option<&Value>,
        option: &PickOption,
        one: bool,
    ) -> (Option<Value>, Vec<Change>) {
        /// `ids` after the pick of `id`.
        fn toggled<T: Copy + PartialEq>(ids: &[T], id: T, one: bool) -> Vec<T> {
            match ids.contains(&id) {
                _ if one => vec![id],
                true => ids.iter().copied().filter(|other| *other != id).collect(),
                false => ids.iter().copied().chain([id]).collect(),
            }
        }
        let choices = match old {
            Some(Value::Choices(ids)) => ids.as_slice(),
            _ => &[],
        };
        let (value, changes) = match option {
            PickOption::Choice(id) => (Value::Choices(toggled(choices, *id, one)), Vec::new()),
            PickOption::New(name) => {
                let (id, changes) = self.add_choice(field, name);
                (Value::Choices(toggled(choices, id, one)), changes)
            }
            PickOption::Page(id) => {
                let pages = match old {
                    Some(Value::Pages(ids)) => ids.as_slice(),
                    _ => &[],
                };
                (Value::Pages(toggled(pages, *id, one)), Vec::new())
            }
        };
        (value.not_empty(), changes)
    }

    /// The value `old` with no last choice or page, as Backspace in the empty text of a list does.
    pub fn without_last(old: Option<&Value>) -> Option<Value> {
        match old? {
            Value::Choices(ids) => Value::Choices(ids[..ids.len() - 1].to_vec()),
            Value::Pages(ids) => Value::Pages(ids[..ids.len() - 1].to_vec()),
            value @ (Value::Text(_) | Value::Number(_) | Value::Date(_) | Value::Checked) => {
                value.clone()
            }
        }
        .not_empty()
    }
}

#[cfg(test)]
mod tests {
    use mind_editor::Colour;

    use super::PickOption;
    use crate::{Change, DatabaseContent, FieldKind, Value, databases::fixtures::Sample};

    /// The list gives the choices that have the text, and a new one only for a new name. A pick adds,
    /// takes out, or replaces.
    #[test]
    fn a_pick_changes_the_value_and_a_new_name_makes_a_choice() {
        let mut sample = Sample::new(2, 4);
        let (one, many) = (
            sample.field(FieldKind::Choice),
            sample.field(FieldKind::Choices),
        );
        let ids = sample.choices(one.id);
        let content = &sample.content;
        let options = |typed| content.pick_options(&sample.tree, &one, typed, true);
        assert_eq!(options("").len(), ids.len());
        // "High" has the text, but it is not the name.
        assert_eq!(
            options(" hig "),
            [
                PickOption::Choice(ids[1]),
                PickOption::New("hig".to_owned())
            ]
        );
        assert_eq!(options("HIGH"), [PickOption::Choice(ids[1])]);
        assert_eq!(content.pick_options(&sample.tree, &one, "x", false), []);
        let pages = sample.field(FieldKind::Relation(sample.other));
        assert!(
            !content
                .pick_options(&sample.tree, &pages, "", true)
                .is_empty()
        );

        let first = Value::Choices(vec![ids[0]]);
        let second = PickOption::Choice(ids[1]);
        let both = Value::Choices(vec![ids[0], ids[1]]);
        let pick = |old, option, one_only| content.pick(one.id, old, option, one_only).0;
        assert_eq!(
            pick(Some(&first), &second, true),
            Some(Value::Choices(vec![ids[1]]))
        );
        assert_eq!(pick(Some(&first), &second, false), Some(both.clone()));
        assert_eq!(pick(Some(&both), &second, false), Some(first.clone()));
        assert_eq!(
            DatabaseContent::without_last(Some(&both)),
            Some(first.clone())
        );
        assert_eq!(DatabaseContent::without_last(Some(&first)), None);

        let (value, changes) =
            content.pick(many.id, None, &PickOption::New("Fast".to_owned()), false);
        let row = sample.rows()[0];
        let changes = (changes.into_iter()).chain([Change::Value(row, many.id, value)]);
        sample.content.apply(changes.collect());
        assert_eq!(sample.content.text(&sample.tree, row, &many), "Fast");

        // An empty name keeps the old name.
        let changes = sample.content.edit_choice(ids[1], "  ", Colour::Red);
        sample.content.apply(changes);
        let choice = sample.content.choice(ids[1]).unwrap();
        assert_eq!((&*choice.name, choice.colour), ("High", Colour::Red));
    }
}
