//! What: This file is responsible for the order of the rows of a table that refers to itself, such as the
//! pages. It puts each page after the page that it is in.
//! Why: a device takes each entry, and each part of a copy, in its own transaction, and a page must not come
//! before the page that it is in. With this order, a send of 300,000 new pages can stop between any two
//! pages, and an entry stays below the largest object.
//! How: a walk of the tree from the pages whose parent is not in the list. In a send, these pages go in the
//! order of their depth in the whole tree of this device, thus a page that moves under a page that also moves
//! comes after it, and no step between two pages makes a loop. Only these pages need their depth, and a first
//! send has few of them. A removal comes after its children, thus the removals go in the opposite order,
//! after all the pages that stay. A page in a loop cannot be reached from a root, thus it comes last, and
//! nothing is lost. shortcut: the order knows only the tree of this device. A device that took part of a send
//! and has its own unsent move can see a loop until the next entry, and `merge::tree` then puts its move
//! back. That needs a send of pages larger than one entry. Send the page moves in one entry when users meet
//! it.

use std::{collections::HashMap, convert::Infallible};

use rusqlite::types::Value;

use super::rows::{Change, Row, column, hex};

/// The changes `changes` of one table that refers to itself, in an order that a device can take in parts:
/// the rows that stay, each after its parent, and then the removals, each before its parent. `depth` gives
/// the depth in the whole table of a row that is not in the list.
pub(super) fn changes<E>(
    changes: Vec<Change>,
    mut depth: impl FnMut(&str) -> Result<u32, E>,
) -> Result<Vec<Change>, E> {
    let (stay, removed): (Vec<Change>, Vec<Change>) = changes
        .into_iter()
        .partition(|change| change.row.values.is_some());
    let mut ordered = parent_first(
        stay,
        |change| parent(&change.row, change.row.values.as_deref()),
        |parent| depth(parent).map(|depth| depth.saturating_add(1)),
    )?;
    let mut removed = parent_first(
        removed,
        |change| parent(&change.row, change.agreed.as_deref()),
        |_| Ok(0),
    )?;
    removed.reverse();
    ordered.extend(removed);
    Ok(ordered)
}

/// The rows `rows` of one table that refers to itself, which are all there, each after its parent.
pub(super) fn rows(rows: Vec<Row>) -> Vec<Row> {
    let Ok(ordered) =
        parent_first::<_, Infallible>(rows, |row| parent(row, row.values.as_deref()), |_| Ok(0));
    ordered
}

/// The key of the parent in the values `values` of `row`, or `None`.
fn parent(row: &Row, values: Option<&[Value]>) -> Option<String> {
    match &values?[column(row.table, "parent_id")] {
        Value::Blob(id) => Some(hex(id)),
        _ => None,
    }
}

/// `items`, each after the item whose key is its `parent`. The key of an item is the key of its row. The
/// items whose parent is not in the list start the walk, in the order of `depth` of that parent, and those
/// with no parent first.
fn parent_first<T: AsRef<Row>, E>(
    items: Vec<T>,
    parent: impl Fn(&T) -> Option<String>,
    mut depth: impl FnMut(&str) -> Result<u32, E>,
) -> Result<Vec<T>, E> {
    let place: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(index, item)| (item.as_ref().key.as_str(), index))
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    let mut roots = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match parent(item) {
            Some(key) => match place.get(key.as_str()) {
                Some(&up) => children[up].push(index),
                None => roots.push((depth(&key)?, index)),
            },
            None => roots.push((0, index)),
        }
    }
    // The stack takes the last root first.
    roots.sort_by_key(|&(depth, index)| (std::cmp::Reverse(depth), std::cmp::Reverse(index)));
    let mut next: Vec<usize> = roots.into_iter().map(|(_, index)| index).collect();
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
    Ok(order
        .into_iter()
        .map(|index| items[index].take().expect("each index one time"))
        .collect())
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

    use futures_executor::block_on;

    use super::{changes, rows};
    use crate::{
        PageId, PagesService,
        sync::{
            rows::{Change, Row, column, hex, mark_agreed, unsent},
            tables::TABLES,
            tests::open,
        },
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
    /// page whose parent is not in the list is a root, after the roots whose parents are higher in the
    /// whole tree. A loop comes last. Each removal comes before its parent, after all the pages that stay.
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
        // The tree was 5, 7 in 5, and 6 in 7. Now 7 has no parent, 6 is in 7, and 5 is in 6. Only 5 and 7
        // changed, and 7 must come first, else a device that takes only 5 has the loop 5, 6, 7.
        let list = vec![
            change(page(1, None), true),
            change(page(2, Some(1)), true),
            change(page(7, None), false),
            change(page(5, Some(6)), false),
            change(page(3, Some(4)), false),
            change(page(4, None), false),
        ];
        let depth = |key: &str| -> Result<u32, ()> {
            assert_eq!(key, page(6, None).key);
            Ok(1)
        };
        assert_eq!(keys(&changes(list, depth).unwrap()), [7, 4, 3, 5, 2, 1]);
    }

    /// A send puts each page after the pages that are higher in the whole tree, when its parent did not
    /// change. Pages with the same parents get the same depth.
    #[test]
    fn a_send_orders_the_pages_by_their_depth_in_the_whole_tree() {
        let (_folder, db, file) = open();
        let pages = PagesService::new(&db);
        let names = ["s", "p", "q", "t1", "t2", "u", "w", "v"];
        let ids: Vec<PageId> = names
            .iter()
            .map(|name| block_on(pages.add(name, vec![])).unwrap())
            .collect();
        let id = |name: &str| ids[names.iter().position(|found| *found == name).unwrap()];
        let move_to = |page: &str, parent: Option<&str>| {
            let sql = "UPDATE page SET parent_id = ?2 WHERE id = ?1";
            file.execute(sql, (id(page).0, parent.map(|parent| id(parent).0)))
                .unwrap();
        };
        // The other devices have p, s in p, q in s, t1 and t2 in q, u, w in u, and v in w.
        for (page, parent) in [
            ("s", "p"),
            ("q", "s"),
            ("t1", "q"),
            ("t2", "q"),
            ("w", "u"),
            ("v", "w"),
        ] {
            move_to(page, Some(parent));
        }
        let all: Vec<Row> = unsent(&file, usize::MAX)
            .unwrap()
            .into_iter()
            .map(|change| change.row)
            .collect();
        mark_agreed(&file, &all).unwrap();
        assert_eq!(unsent(&file, usize::MAX).unwrap(), []);

        // Now s has no parent, q is in s, and p is in q. t1, t2, u, and v get a new title.
        move_to("s", None);
        move_to("p", Some("q"));
        for name in ["t1", "t2", "u", "v"] {
            block_on(pages.rename(id(name), &format!("{name} 2"))).unwrap();
        }
        let sent: Vec<String> = unsent(&file, usize::MAX)
            .unwrap()
            .into_iter()
            .filter(|change| change.row.table.name == "page")
            .map(|change| change.row.key)
            .collect();
        let key = |name: &str| hex(id(name).0.as_bytes());
        let want: Vec<String> = ["s", "u", "p", "t1", "t2", "v"].map(key).into();
        assert_eq!(sent, want);
    }
}
