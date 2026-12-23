//! What: This file is responsible for the databases that the tests of this feature use.
//! Why: the tests of the edits, the views, and the file need the same thing: a database with a field of
//! each kind, and rows with random values.
//! How: `Sample` has a small random generator with a fixed seed, thus a test that fails, fails again in
//! the same way. Its database is in the memory, with the tree of its rows.

use std::collections::HashMap;

use jiff::civil::date;
use uuid::Uuid;

use super::{
    ChoiceId, DatabaseContent, Field, FieldId, FieldKind, Layout, Value,
    rules::{new_title_field, new_view},
};
use crate::{Page, PageId, PageTree, pages::rules::order_keys::order_key};

/// The titles and the texts of the rows. Many rows have the same one, and some have none.
pub(super) const WORDS: [&str; 7] = [
    "",
    "Note 2",
    "note 10",
    "Übung",
    "tent",
    "Tent pegs",
    "a\tb",
];

/// A database in the memory, the other database that it links to, and random numbers.
pub(super) struct Sample {
    pub content: DatabaseContent,
    pub tree: PageTree,
    pub other: PageId,
    seed: u64,
}

pub(super) fn page(title: &str, parent: Option<PageId>, index: usize) -> Page {
    Page {
        id: PageId(Uuid::now_v7()),
        title: title.to_owned(),
        icon: None,
        favourite: None,
        parent,
        tree_key: order_key(index),
        is_database: parent.is_none(),
    }
}

impl Sample {
    /// A database with one field of each kind after the title, three choices for each field of choices,
    /// and `rows` rows with no values. The other database has four rows.
    pub(super) fn new(rows: usize, seed: u64) -> Self {
        let (this, other) = (page("This", None, 0), page("Other", None, 1));
        let (id, other_id) = (this.id, other.id);
        let mut sample = Self {
            content: DatabaseContent {
                id,
                fields: vec![new_title_field()],
                choices: HashMap::new(),
                views: vec![new_view(Layout::Table, "")],
                values: HashMap::new(),
            },
            tree: PageTree::default(),
            other: other_id,
            seed,
        };
        let mut pages = vec![this, other];
        for index in 0..rows {
            pages.push(page(WORDS[sample.below(WORDS.len())], Some(id), index));
        }
        for (index, title) in ["Ann", "Bob", "Cy, Jr", "Di"].into_iter().enumerate() {
            pages.push(page(title, Some(other_id), index));
        }
        sample.tree = PageTree::new(pages);
        for kind in FieldKind::SIMPLE
            .into_iter()
            .chain([FieldKind::Relation(other_id)])
        {
            let (field, changes) = sample.content.add_field(kind);
            sample.content.apply(changes);
            for name in ["Low", "High", "Mid"].iter().filter(|_| kind.has_choices()) {
                let changes = sample.content.add_choice(field, name).1;
                sample.content.apply(changes);
            }
        }
        sample
    }

    /// A random number under `n`.
    pub(super) fn below(&mut self, n: usize) -> usize {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 33) as usize % n
    }

    /// The first field of the kind `kind`.
    pub(super) fn field(&self, kind: FieldKind) -> Field {
        let mut fields = self.content.fields().iter();
        fields.find(|field| field.kind == kind).unwrap().clone()
    }

    /// The rows, in the order of the pages.
    pub(super) fn rows(&self) -> Vec<PageId> {
        self.tree.children(Some(self.content.id)).to_vec()
    }

    /// The choices of `field`, in their order.
    pub(super) fn choices(&self, field: FieldId) -> Vec<ChoiceId> {
        self.content
            .choices(field)
            .iter()
            .map(|choice| choice.id)
            .collect()
    }

    /// A random value of `field`, or `None` for an empty one.
    pub(super) fn value(&mut self, field: &Field) -> Option<Value> {
        let some = |sample: &mut Self, count: usize| -> Vec<usize> {
            (0..count).filter(|_| sample.below(2) == 0).collect()
        };
        match field.kind {
            FieldKind::Title | FieldKind::Text | FieldKind::Link => {
                Value::Text(WORDS[self.below(WORDS.len())].to_owned())
            }
            FieldKind::Number => Value::Number(self.below(7) as f64 / 2.0 - 1.0),
            FieldKind::Date => Value::Date(date(2026, 1 + self.below(3) as i8, 28)),
            FieldKind::Checkbox => Value::Checked,
            FieldKind::Choice | FieldKind::Choices => {
                let choices = self.choices(field.id);
                let picked = some(self, choices.len());
                let count = if field.kind == FieldKind::Choice {
                    1
                } else {
                    picked.len()
                };
                Value::Choices(
                    picked
                        .into_iter()
                        .take(count)
                        .map(|index| choices[index])
                        .collect(),
                )
            }
            FieldKind::Relation(target) => {
                let pages = self.tree.children(Some(target)).to_vec();
                Value::Pages(
                    some(self, pages.len())
                        .into_iter()
                        .map(|index| pages[index])
                        .collect(),
                )
            }
        }
        .not_empty()
        .filter(|_| self.below(4) > 0)
    }

    /// Gives each cell of each row a random value.
    pub(super) fn fill(&mut self) {
        for field in self.content.fields().to_vec() {
            if field.kind == FieldKind::Title {
                continue;
            }
            for row in self.rows() {
                let value = self.value(&field);
                self.content
                    .apply(vec![super::Change::Value(row, field.id, value)]);
            }
        }
    }
}

/// `content` with its values in the order of the fields, thus two contents with the same values are
/// equal.
pub(super) fn in_order(mut content: DatabaseContent) -> DatabaseContent {
    for values in content.values.values_mut() {
        values.sort_by_key(|(field, _)| *field);
    }
    content
}
