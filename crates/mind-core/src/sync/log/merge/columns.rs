//! What: This file is responsible for the merge of two changes to one row that is no block, such as a page,
//! a field, or a value of a database. It takes each value from the side that changed it. It also tells
//! whether a change is an edit, which a removal on the other device must not lose.
//! Why: a title and an icon are separate values, thus a change of each one on another device must stay. When
//! both devices changed one value, the newest change wins, and the user can see the value that lost.
//! How: the columns of a row are in groups that change together: the parent and the order key of a page are
//! its place, and the time and the key of a favourite go together. A group that one side changed takes that
//! change. When both changed it, the newest wins, and the merge gives the value that lost. `edited_at` takes
//! the later time, and is no conflict. No SQL is here.

use rusqlite::types::Value;

use crate::sync::{rows::column, tables::Table};

/// The columns that change together, by table. Each other column is a group of its own.
const GROUPS: &[(&str, &[&str])] = &[
    ("page", &["parent_id", "tree_key"]),
    ("page", &["favourite_at", "favourite_key"]),
];

/// The columns that take the later value of the two, and are no conflict.
const LATEST: &[(&str, &str)] = &[("page", "edited_at")];

/// The columns of a page that a move, the Trash, or a favourite changes. A change of only these columns is
/// no edit of the page: a page that the other device deleted for ever does not come back for it.
const NO_EDIT: &[&str] = &[
    "trashed_at",
    "edited_at",
    "favourite_at",
    "favourite_key",
    "parent_id",
    "tree_key",
];

/// A row with the changes of both sides.
#[derive(Debug, PartialEq)]
pub(super) struct Merged {
    pub(super) values: Vec<Value>,
    /// The first column of each group that both sides changed, with the value of that column that lost.
    pub(super) lost: Vec<(&'static str, Value)>,
}

/// The values of `table` with the changes from `base` to `mine` and from `base` to `theirs`. `base` is
/// `None` when the devices did not agree on the row before, such as a value that both gave to an empty cell.
/// When both changed a group, the side that `mine_wins` tells keeps it.
pub(super) fn merge(
    table: &Table,
    base: Option<&[Value]>,
    mine: &[Value],
    theirs: &[Value],
    mine_wins: bool,
) -> Merged {
    let names = table.values();
    let mut merged = Merged {
        values: theirs.to_vec(),
        lost: Vec::new(),
    };
    let mut done = vec![false; names.len()];
    for at in 0..names.len() {
        if done[at] {
            continue;
        }
        let group: Vec<usize> = match GROUPS
            .iter()
            .find(|(own, columns)| *own == table.name && columns[0] == names[at])
        {
            Some((_, columns)) => columns.iter().map(|name| column(table, name)).collect(),
            None => vec![at],
        };
        for &column in &group {
            done[column] = true;
        }
        let part = |values: &[Value]| -> Vec<Value> {
            group.iter().map(|&column| values[column].clone()).collect()
        };
        let (my_part, their_part) = (part(mine), part(theirs));
        let base_part = base.map(part);
        if my_part == their_part || base_part.as_ref() == Some(&my_part) {
            continue;
        }
        let both = base_part.as_ref() != Some(&their_part);
        let latest = LATEST.contains(&(table.name, names[at]));
        let take_mine = match () {
            _ if !both => true,
            _ if latest => later(&mine[at], &theirs[at]),
            _ => mine_wins,
        };
        if both && !latest {
            let lost = if take_mine { &theirs[at] } else { &mine[at] };
            merged.lost.push((names[at], lost.clone()));
        }
        if take_mine {
            for &column in &group {
                merged.values[column] = mine[column].clone();
            }
        }
    }
    merged
}

/// Whether `new` changes more of the row of `table` than `base` has than its place, the Trash, or a
/// favourite. A new row is an edit.
pub(super) fn is_edit(table: &Table, base: Option<&[Value]>, new: &[Value]) -> bool {
    let Some(base) = base else {
        return true;
    };
    let names = table.values().iter();
    let changed = names
        .zip(base.iter().zip(new))
        .filter(|(_, (old, new))| old != new);
    let mut changed = changed.map(|(name, _)| *name);
    changed.any(|name| table.name != "page" || !NO_EDIT.contains(&name))
}

/// Whether the time `mine` is later than `theirs`. A time is a number, or NULL.
fn later(mine: &Value, theirs: &Value) -> bool {
    match (mine, theirs) {
        (Value::Integer(mine), Value::Integer(theirs)) => mine > theirs,
        (Value::Integer(_), _) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::types::Value::{self, Integer, Null, Text};

    use super::{is_edit, merge};
    use crate::sync::tables::TABLES;

    /// The values of a page: title, trashed_at, edited_at, favourite_at, created_by, icon, parent_id,
    /// tree_key, favourite_key, is_database.
    fn page(
        title: &str,
        edited: i64,
        parent: Option<u8>,
        key: &str,
        icon: Option<&str>,
    ) -> Vec<Value> {
        let text = |text: Option<&str>| text.map_or(Null, |text| Text(text.into()));
        vec![
            Text(title.into()),
            Null,
            Integer(edited),
            Null,
            Null,
            text(icon),
            parent.map_or(Null, |parent| Value::Blob(vec![parent; 16])),
            Text(key.into()),
            Null,
            Integer(0),
        ]
    }

    /// A change of one side stays, also when the other side changed another value. Both sides changed the
    /// title: the side that wins keeps it, and the other title is the value that lost. The parent and the
    /// order key of a page go together, and the later edit time stays with no conflict.
    #[test]
    fn each_value_takes_the_change_of_its_side_and_the_newest_wins() {
        let table = &TABLES[1];
        let base = page("Trip", 10, None, "a", None);
        let mine = page("Trip A", 30, Some(1), "b", None);
        let theirs = page("Trip B", 20, Some(2), "c", Some("🌱"));
        for mine_wins in [true, false] {
            let merged = merge(table, Some(&base), &mine, &theirs, mine_wins);
            let (winner, loser) = match mine_wins {
                true => (&mine, &theirs),
                false => (&theirs, &mine),
            };
            let mut want = winner.clone();
            want[2] = Integer(30);
            want[5] = Text("🌱".into());
            assert_eq!(merged.values, want, "{mine_wins}");
            let lost = vec![("title", loser[0].clone()), ("parent_id", loser[6].clone())];
            assert_eq!(merged.lost, lost);
        }
        // Only the order key changed on one side, and the parent on the other: the place is one value.
        let moved = page("Trip", 10, None, "z", None);
        let other = page("Trip", 10, Some(3), "a", None);
        let merged = merge(table, Some(&base), &moved, &other, false);
        assert_eq!(merged.values, other);
        assert_eq!(merged.lost, [("parent_id", Null)]);
        // Both made the row: each value that differs is a conflict.
        let values = &TABLES[7];
        let merged = merge(values, None, &[Integer(1)], &[Integer(2)], true);
        assert_eq!(merged.values, [Integer(1)]);
        assert_eq!(merged.lost, [("value", Integer(2))]);
        // The same change on both sides is no conflict.
        assert!(
            merge(table, Some(&base), &mine, &mine, false)
                .lost
                .is_empty()
        );
    }

    /// A move, the Trash, or a favourite is no edit of a page. A new title, a new row, and any change of
    /// another table are.
    #[test]
    fn only_a_change_of_the_content_is_an_edit() {
        let (page_table, field) = (&TABLES[1], &TABLES[4]);
        let base = page("Trip", 10, None, "a", None);
        let mut trashed = page("Trip", 20, Some(1), "b", None);
        trashed[1] = Integer(5);
        assert!(!is_edit(page_table, Some(&base), &trashed));
        assert!(is_edit(
            page_table,
            Some(&base),
            &page("Trip A", 10, None, "a", None)
        ));
        assert!(is_edit(page_table, None, &base));
        let name = |name: &str| vec![Null, Text(name.into()), Integer(0), Null, Text("a".into())];
        assert!(is_edit(field, Some(&name("Price")), &name("Cost")));
    }
}
