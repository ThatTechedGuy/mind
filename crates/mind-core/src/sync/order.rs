//! What: This file is responsible for the order of the rows of a table that refers to itself, such as the
//! pages. It puts each page after the page that it is in.
//! Why: a device takes each entry, and each part of a copy, in its own transaction, and a page must not come
//! before the page that it is in. With this order, a send of 300,000 new pages can stop between any two
//! pages, and an entry stays below the largest object.
//! How: a walk of the tree from the pages whose parent is not in the list. A removal comes after its
//! children, thus the removals go in the opposite order, after all the pages that stay. A page in a loop
//! cannot be reached from a root, thus it comes last, and nothing is lost.

use std::collections::HashMap;

use rusqlite::types::Value;

use super::rows::{Change, Row, column, hex};

/// The changes `changes` of one table that refers to itself, in an order that a device can take in parts:
/// the rows that stay, each after its parent, and then the removals, each before its parent.
pub(super) fn changes(changes: Vec<Change>) -> Vec<Change> {
    let (stay, removed): (Vec<Change>, Vec<Change>) = changes
        .into_iter()
        .partition(|change| change.row.values.is_some());
    let mut ordered = parent_first(stay, |change| {
        parent(&change.row, change.row.values.as_deref())
    });
    let mut removed = parent_first(removed, |change| {
        parent(&change.row, change.agreed.as_deref())
    });
    removed.reverse();
    ordered.extend(removed);
    ordered
}

/// The rows `rows` of one table that refers to itself, which are all there, each after its parent.
pub(super) fn rows(rows: Vec<Row>) -> Vec<Row> {
    parent_first(rows, |row| parent(row, row.values.as_deref()))
}

/// The key of the parent in the values `values` of `row`, or `None`.
fn parent(row: &Row, values: Option<&[Value]>) -> Option<String> {
    match &values?[column(row.table, "parent_id")] {
        Value::Blob(id) => Some(hex(id)),
        _ => None,
    }
}

/// `items`, each after the item whose key is its `parent`. The key of an item is the key of its row.
fn parent_first<T: AsRef<Row>>(items: Vec<T>, parent: impl Fn(&T) -> Option<String>) -> Vec<T> {
    let place: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(index, item)| (item.as_ref().key.as_str(), index))
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    let mut next = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match parent(item).and_then(|key| place.get(key.as_str()).copied()) {
            Some(up) => children[up].push(index),
            None => next.push(index),
        }
    }
    let mut order = Vec::with_capacity(items.len());
    while let Some(index) = next.pop() {
        order.push(index);
        next.extend(children[index].iter().rev());
    }
    let mut taken = vec![false; items.len()];
    for &index in &order {
        taken[index] = true;
    }
    order.extend((0..items.len()).filter(|index| !taken[*index]));
    let mut items: Vec<Option<T>> = items.into_iter().map(Some).collect();
    order
        .into_iter()
        .map(|index| items[index].take().expect("each index one time"))
        .collect()
}

impl AsRef<Row> for Row {
    fn as_ref(&self) -> &Row {
        self
    }
}

impl AsRef<Row> for Change {
    fn as_ref(&self) -> &Row {
        &self.row
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::types::Value;

    use super::{changes, rows};
    use crate::sync::{
        rows::{Change, Row, column},
        tables::TABLES,
    };

    /// A page with the key `key` in the page `parent`.
    fn page(key: u8, parent: Option<u8>) -> Row {
        let table = &TABLES[1];
        let mut values = vec![Value::Null; table.values().len()];
        if let Some(parent) = parent {
            values[column(table, "parent_id")] = Value::Blob(vec![parent; 16]);
        }
        Row {
            table,
            key: format!("{key:02X}").repeat(16),
            values: Some(values),
        }
    }

    fn keys<T: AsRef<Row>>(items: &[T]) -> Vec<u8> {
        let key = |item: &T| u8::from_str_radix(&item.as_ref().key[..2], 16).unwrap();
        items.iter().map(key).collect()
    }

    /// Each page comes after its parent, also in a deep tree that the list has in the opposite order. A
    /// page whose parent is not in the list is a root. A loop comes last. Each removal comes before its
    /// parent, and after all the pages that stay.
    #[test]
    fn each_page_comes_after_its_parent() {
        // 5 is in 4, 4 in 3, and on to 1, which is in 9, a page that is not in the list.
        let deep: Vec<Row> = (1..=5u8)
            .rev()
            .map(|key| page(key, Some(if key == 1 { 9 } else { key - 1 })))
            .collect();
        let with_loop = [
            deep,
            vec![page(7, Some(8)), page(8, Some(7)), page(6, None)],
        ]
        .concat();
        let ordered = keys(&rows(with_loop));
        let at = |key: u8| ordered.iter().position(|found| *found == key).unwrap();
        assert!((1..5).all(|key| at(key) < at(key + 1)), "{ordered:?}");
        assert_eq!(&ordered[ordered.len() - 2..], [7, 8]);
        assert_eq!(ordered.len(), 8);

        let change = |row: Row, removed: bool| {
            let agreed = row.values.clone();
            let values = (!removed).then(|| row.values.clone().unwrap());
            Change {
                row: Row { values, ..row },
                agreed,
                at: 0,
            }
        };
        let list = vec![
            change(page(1, None), true),
            change(page(2, Some(1)), true),
            change(page(3, Some(4)), false),
            change(page(4, None), false),
        ];
        assert_eq!(keys(&changes(list)), [4, 3, 2, 1]);
    }
}
