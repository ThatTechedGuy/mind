//! What: This file is responsible for the rows of a view: its sorts and its groups. It also gives the values of a new row in a view.
//! Why: each app and each assistant must show the same rows in the same order for the same view. A
//! database of 10,000 rows must answer in less than 50 ms.
//! How: one pass over the rows drops those that a filter refuses. Each sort makes one key for each row,
//! thus a comparison reads no value and allocates nothing. The sort is stable, thus equal rows keep the
//! order of the pages. Then one pass puts the rows into their groups. A filter, a sort, or a group of a
//! field that is gone, or that does not fit the kind of its field now, does nothing.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use jiff::civil::Date;

use super::filter::Ready;
use crate::{
    Direction, PageId, PageTree,
    databases::{
        Cell, ChoiceId, DatabaseContent, Field, FieldId, FieldKind, FilterTest, Layout, Value, View,
    },
    reading::reading,
};

/// One group of the rows of a view: a part of a table, or a column of a board.
#[derive(Debug, Clone, PartialEq)]
pub struct RowGroup {
    /// The value that all the rows have, or `None` for the rows with no value. A view with no group
    /// has one group with `None`.
    pub value: Option<Value>,
    /// The rows, in their order.
    pub rows: Vec<PageId>,
}

/// The key of a row for one sort.
enum Key<'a> {
    Text(&'a str),
    Number(f64),
    Date(Date),
    /// The place of the choice in the choices of the field. For a checkbox: 0, or 1 when it is checked.
    Rank(usize),
    /// No value. It goes last in both directions.
    Empty,
}

impl Key<'_> {
    fn compare(&self, other: &Self, direction: Direction) -> Ordering {
        let order = match (self, other) {
            (Self::Empty, Self::Empty) => return Ordering::Equal,
            (Self::Empty, _) => return Ordering::Greater,
            (_, Self::Empty) => return Ordering::Less,
            (Self::Text(a), Self::Text(b)) => reading(a, b),
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            (Self::Date(a), Self::Date(b)) => a.cmp(b),
            (Self::Rank(a), Self::Rank(b)) => a.cmp(b),
            // The values of one field have one type.
            _ => Ordering::Equal,
        };
        match direction {
            Direction::Ascending => order,
            Direction::Descending => order.reverse(),
        }
    }
}

impl DatabaseContent {
    /// The fields that can give the groups of a view with the layout `layout`. A board needs a field of
    /// one choice, because its columns are the choices.
    pub fn group_fields(&self, layout: Layout) -> impl Iterator<Item = &Field> {
        self.fields().iter().filter(move |field| match layout {
            Layout::Table => field.kind.groups(),
            Layout::Board => field.kind == FieldKind::Choice,
        })
    }

    /// The field that gives the groups of `view`: the field of its settings, when it can give groups.
    /// A board always has groups, thus it takes the first field that fits when its own does not.
    pub fn group_field(&self, view: &View) -> Option<&Field> {
        let set = view.settings.group;
        let mut fields = self.group_fields(view.layout);
        match view.layout {
            Layout::Table => fields.find(|field| Some(field.id) == set),
            Layout::Board => {
                let first = fields.next();
                (first.into_iter().chain(fields))
                    .find(|field| Some(field.id) == set)
                    .or(first)
            }
        }
    }

    /// The rows that `view` shows, in its order and in its groups. `tree` has the rows and their
    /// titles. A view with no group gives one group. A board also gives the choices with no rows.
    pub fn rows(&self, tree: &PageTree, view: &View) -> Vec<RowGroup> {
        let filters: Vec<Ready> = view
            .settings
            .filters
            .iter()
            .filter_map(|filter| self.ready(filter))
            .collect();
        let mut rows: Vec<PageId> = tree
            .children(Some(self.id))
            .iter()
            .copied()
            .filter(|&row| filters.iter().all(|filter| self.passes(tree, row, filter)))
            .collect();
        self.sort(tree, view, &mut rows);
        match self.group_field(view) {
            Some(field) => self.group(tree, field, view.layout, rows),
            None => vec![RowGroup { value: None, rows }],
        }
    }

    /// Sorts `rows` by the sorts of `view`.
    fn sort(&self, tree: &PageTree, view: &View, rows: &mut Vec<PageId>) {
        let sorts: Vec<(&Field, Direction)> = view
            .settings
            .sorts
            .iter()
            .filter_map(|sort| Some((self.field(sort.field)?, sort.direction)))
            .collect();
        if sorts.is_empty() {
            return;
        }
        let ranks: Vec<HashMap<ChoiceId, usize>> = sorts
            .iter()
            .map(|(field, _)| self.ranks(field.id))
            .collect();
        let mut keyed: Vec<(Vec<Key>, PageId)> = rows
            .iter()
            .map(|&row| {
                let keys = sorts.iter().zip(&ranks);
                let keys = keys.map(|((field, _), ranks)| self.key(tree, row, field, ranks));
                (keys.collect(), row)
            })
            .collect();
        keyed.sort_by(|(a, _), (b, _)| {
            sorts
                .iter()
                .zip(a.iter().zip(b))
                .map(|((_, direction), (a, b))| a.compare(b, *direction))
                .find(|order| order.is_ne())
                .unwrap_or(Ordering::Equal)
        });
        *rows = keyed.into_iter().map(|(_, row)| row).collect();
    }

    /// The place of each choice of the field `field` in the order of the choices.
    fn ranks(&self, field: FieldId) -> HashMap<ChoiceId, usize> {
        let choices = self.choices(field).into_iter().enumerate();
        choices.map(|(rank, choice)| (choice.id, rank)).collect()
    }

    /// The key of the row `row` for a sort by `field`. Many choices sort by the first one, and links to
    /// pages by the title of the first page.
    fn key<'a>(
        &'a self,
        tree: &'a PageTree,
        row: PageId,
        field: &Field,
        ranks: &HashMap<ChoiceId, usize>,
    ) -> Key<'a> {
        match self.cell(tree, row, field) {
            // An unchecked checkbox is a value for the user, thus the direction moves it also.
            Cell::Empty if field.kind == FieldKind::Checkbox => Key::Rank(0),
            Cell::Empty => Key::Empty,
            Cell::Text(text) => Key::Text(text),
            Cell::Number(number) => Key::Number(number),
            Cell::Date(date) => Key::Date(date),
            Cell::Checked => Key::Rank(1),
            Cell::Choices(choices) => choices
                .iter()
                .find_map(|id| ranks.get(id))
                .map_or(Key::Empty, |rank| Key::Rank(*rank)),
            Cell::Pages(pages) => pages
                .iter()
                .find_map(|id| tree.page(*id))
                .map_or(Key::Empty, |page| Key::Text(page.title())),
        }
    }

    /// Puts `rows` into the groups of `field`. The rows with no value come first, as in Notion. The
    /// choices are in their order, and other values from small to large.
    fn group(
        &self,
        tree: &PageTree,
        field: &Field,
        layout: Layout,
        rows: Vec<PageId>,
    ) -> Vec<RowGroup> {
        let mut groups = vec![RowGroup {
            value: None,
            rows: Vec::new(),
        }];
        if field.kind == FieldKind::Choice {
            groups.extend(self.choices(field.id).iter().map(|choice| RowGroup {
                value: Some(Value::Choices(vec![choice.id])),
                rows: Vec::new(),
            }));
        }
        // The index of the group of each value. The text of a value is its key: a number has no hash.
        let mut places: HashMap<String, usize> = groups
            .iter()
            .enumerate()
            .filter_map(|(index, group)| Some((group_key(group.value.as_ref()?), index)))
            .collect();
        for row in rows {
            let index = match self.value(row, field.id) {
                None => 0,
                Some(value) => match places.get(&group_key(value)) {
                    Some(index) => *index,
                    // The choice is gone.
                    None if field.kind == FieldKind::Choice => 0,
                    None => {
                        places.insert(group_key(value), groups.len());
                        groups.push(RowGroup {
                            value: Some(value.clone()),
                            rows: Vec::new(),
                        });
                        groups.len() - 1
                    }
                },
            };
            groups[index].rows.push(row);
        }
        if field.kind != FieldKind::Choice {
            let ranks = HashMap::new();
            // The first row of a group has its value.
            groups[1..].sort_by(|a, b| {
                let key = |group: &RowGroup| self.key(tree, group.rows[0], field, &ranks);
                key(a).compare(&key(b), Direction::Ascending)
            });
        }
        // A board shows each choice, thus a card can go there. A table shows only the groups with rows.
        if layout == Layout::Table {
            groups.retain(|group| !group.rows.is_empty());
        }
        groups
    }

    /// The values of a new row in the group with the value `group` of `view`, thus the view shows the
    /// row: the value of the group, and the value of each filter that asks for one.
    pub fn new_row_values(&self, view: &View, group: Option<&Value>) -> Vec<(FieldId, Value)> {
        let mut values: Vec<(FieldId, Value)> = Vec::new();
        if let (Some(field), Some(value)) = (self.group_field(view), group) {
            values.push((field.id, value.clone()));
        }
        let mut set: HashSet<FieldId> = values.iter().map(|(field, _)| *field).collect();
        for filter in &view.settings.filters {
            let asks = matches!(filter.test, FilterTest::Is | FilterTest::Contains);
            let Some(ready) = self.ready(filter).filter(|_| asks) else {
                continue;
            };
            let (field, Some(value)) = (ready.field, ready.value) else {
                continue;
            };
            // A title is not a value of the row, and an app can not know the user wants it.
            if field.kind == FieldKind::Title || !set.insert(field.id) {
                continue;
            }
            let value = match value {
                // One choice is sufficient: the filter asks for one of them.
                Value::Choices(choices) => Value::Choices(choices[..1].to_vec()),
                value => value.clone(),
            };
            values.push((field.id, value));
        }
        values
    }
}

/// The key of a value that gives a group.
fn group_key(value: &Value) -> String {
    format!("{value:?}")
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use crate::{
        Direction, FieldKind, Filter, FilterTest, Layout, PageId, Sort, Value,
        databases::fixtures::Sample, reading::reading,
    };

    /// The text of a cell sorts as its value does for these kinds. The numbers, the days, and the
    /// choices have other rules.
    fn slow_order(a: Option<&Value>, b: Option<&Value>, ranks: &[crate::ChoiceId]) -> Ordering {
        let rank = |choices: &[crate::ChoiceId]| ranks.iter().position(|id| *id == choices[0]);
        match (a.unwrap(), b.unwrap()) {
            (Value::Text(a), Value::Text(b)) => reading(a, b),
            (Value::Number(a), Value::Number(b)) => a.partial_cmp(b).unwrap(),
            (Value::Date(a), Value::Date(b)) => a.cmp(b),
            (Value::Choices(a), Value::Choices(b)) => rank(a).cmp(&rank(b)),
            _ => Ordering::Equal,
        }
    }

    /// 300 random views of random databases: each shows exactly the rows that pass its filters, in the
    /// order of its sorts, with the empty ones last, and each row in the group of its value.
    #[test]
    fn a_view_shows_the_rows_that_pass_in_their_order_and_groups() {
        for seed in 0..300 {
            let mut sample = Sample::new(25, seed);
            sample.fill();
            let fields = sample.content.fields().to_vec();
            let value = |sample: &Sample, row: PageId, field: usize| {
                if field == 0 {
                    let title = sample.tree.page(row).unwrap().title();
                    return Value::Text(title.to_owned()).not_empty();
                }
                sample.content.value(row, fields[field].id).cloned()
            };
            let (filtered, sorted) = (sample.below(9), [sample.below(8), sample.below(8)]);
            let tests = FilterTest::of(fields[filtered].kind);
            let filter = Filter {
                field: fields[filtered].id,
                test: tests[sample.below(tests.len())],
                value: sample.value(&fields[filtered]),
            };
            let directions = [Direction::Ascending, Direction::Descending];
            let directions = [0; 2].map(|_| directions[sample.below(2)]);
            let grouped = sample.below(9);

            let mut view = sample.content.views()[0].clone();
            view.layout = Layout::ALL[sample.below(2)];
            view.settings.filters = vec![filter.clone()];
            view.settings.sorts = (sorted.iter().zip(directions))
                .map(|(&field, direction)| Sort {
                    field: fields[field].id,
                    direction,
                })
                .collect();
            view.settings.group = Some(fields[grouped].id);
            let groups = sample.content.rows(&sample.tree, &view);

            let passes = |row: PageId| {
                let cell = value(&sample, row, filtered);
                let same = |a: &Value, b: &Value| match (a, b) {
                    (Value::Text(a), Value::Text(b)) => a.to_lowercase() == b.to_lowercase(),
                    (Value::Choices(a), Value::Choices(b)) => a.iter().any(|id| b.contains(id)),
                    (Value::Pages(a), Value::Pages(b)) => a.iter().any(|id| b.contains(id)),
                    (a, b) => a == b,
                };
                let has = |a: &Value, b: &Value| match (a, b) {
                    (Value::Text(a), Value::Text(b)) => {
                        a.to_lowercase().contains(&b.to_lowercase())
                    }
                    _ => false,
                };
                let order = |a: &Value, b: &Value| slow_order(Some(a), Some(b), &[]);
                match (filter.test, &filter.value, &cell) {
                    (FilterTest::Empty, _, cell) => cell.is_none(),
                    (FilterTest::NotEmpty, _, cell) => cell.is_some(),
                    // A filter with no value yet does nothing.
                    (_, None, _) => true,
                    (FilterTest::IsNot | FilterTest::DoesNotContain, _, None) => true,
                    (_, _, None) => false,
                    (FilterTest::Is, Some(b), Some(a)) => same(a, b),
                    (FilterTest::IsNot, Some(b), Some(a)) => !same(a, b),
                    (FilterTest::Contains, Some(b), Some(a)) => has(a, b),
                    (FilterTest::DoesNotContain, Some(b), Some(a)) => !has(a, b),
                    (FilterTest::Over, Some(b), Some(a)) => order(a, b).is_gt(),
                    (FilterTest::Under, Some(b), Some(a)) => order(a, b).is_lt(),
                }
            };
            let mut shown: Vec<PageId> = groups
                .iter()
                .flat_map(|group| &group.rows)
                .copied()
                .collect();
            shown.sort();
            let mut expected: Vec<PageId> = sample.rows();
            expected.retain(|row| passes(*row));
            expected.sort();
            assert_eq!(shown, expected, "seed {seed}: {filter:?}");

            // Two rows next to each other are in the order of the sorts, then of the pages.
            for pair in groups.iter().flat_map(|group| group.rows.windows(2)) {
                let mut order = Ordering::Equal;
                for (&field, direction) in sorted.iter().zip(directions) {
                    let ranks = sample.choices(fields[field].id);
                    let (a, b) = (
                        value(&sample, pair[0], field),
                        value(&sample, pair[1], field),
                    );
                    let checkbox = fields[field].kind == FieldKind::Checkbox;
                    order = order.then(match (&a, &b) {
                        _ if checkbox && direction == Direction::Descending => {
                            b.is_some().cmp(&a.is_some())
                        }
                        _ if checkbox => a.is_some().cmp(&b.is_some()),
                        (None, None) => Ordering::Equal,
                        (None, Some(_)) => Ordering::Greater,
                        (Some(_), None) => Ordering::Less,
                        _ if direction == Direction::Descending => {
                            slow_order(b.as_ref(), a.as_ref(), &ranks)
                        }
                        _ => slow_order(a.as_ref(), b.as_ref(), &ranks),
                    });
                }
                assert!(order.then(pair[0].cmp(&pair[1])).is_lt(), "seed {seed}");
            }

            let field = sample.content.group_field(&view).cloned();
            match field {
                None => assert_eq!(groups.len(), 1),
                Some(field) => {
                    for group in &groups {
                        let has = |row: &PageId| sample.content.value(*row, field.id);
                        assert!(
                            group
                                .rows
                                .iter()
                                .all(|row| has(row) == group.value.as_ref())
                        );
                        assert!(view.layout == Layout::Board || !group.rows.is_empty());
                    }
                    // Each value has one group.
                    let values: Vec<_> = groups.iter().map(|group| &group.value).collect();
                    for (index, value) in values.iter().enumerate() {
                        assert!(!values[..index].contains(value));
                    }
                }
            }
        }
    }

    /// A new row gets the value of its group and of the filters, thus it shows where the user made it.
    /// A choice that is gone counts as no value.
    #[test]
    fn a_new_row_shows_in_the_view_and_a_gone_choice_does_not() {
        let mut sample = Sample::new(2, 5);
        let choice = sample.field(FieldKind::Choice);
        let checkbox = sample.field(FieldKind::Checkbox).id;
        let picked = sample.choices(choice.id)[1];
        let mut view = sample.content.views()[0].clone();
        view.settings.group = Some(choice.id);
        view.settings.filters = vec![Filter {
            field: checkbox,
            test: FilterTest::Is,
            value: Some(Value::Checked),
        }];
        assert!(sample.content.rows(&sample.tree, &view).is_empty());
        let group = Value::Choices(vec![picked]);
        let row = sample.rows()[0];
        let values = sample.content.new_row_values(&view, Some(&group));
        let changes = values
            .into_iter()
            .map(|(field, value)| crate::Change::Value(row, field, Some(value)));
        sample.content.apply(changes.collect());
        let groups = sample.content.rows(&sample.tree, &view);
        assert_eq!((groups.len(), &groups[0].value), (1, &Some(group)));
        assert_eq!(groups[0].rows, [row]);

        let changes = sample.content.remove_choice(picked);
        let undo = sample.content.apply(changes);
        assert_eq!(sample.content.rows(&sample.tree, &view)[0].value, None);
        assert_eq!(sample.content.text(&sample.tree, row, &choice), "");
        sample.content.apply(undo);
        assert_eq!(sample.content.text(&sample.tree, row, &choice), "High");
    }
}
