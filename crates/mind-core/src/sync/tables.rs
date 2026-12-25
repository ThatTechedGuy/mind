//! What: This file is responsible for the list of the data that syncs. It names each table and column
//! that goes to the other devices, and each one that stays on this device.
//! Why: the triggers, the read of the changes, and the write of the rows of another device must agree on
//! one list. A new table or column that is in neither list fails a test, thus nobody forgets to choose.
//! How: `TABLES` has the tables that sync, with their keys and columns, in the order that a device can
//! write them: a row comes after the rows that it refers to. `OBJECTS` has the columns that go as objects
//! of their own, and `LOCAL` has the rest.

/// A table whose rows sync.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Table {
    pub(crate) name: &'static str,
    /// The columns of the key. Each one is a 16-byte id.
    pub(crate) key: &'static [&'static str],
    /// The columns that sync, the key first. The other columns of the table are in `LOCAL`, and each of
    /// them has a default value, thus a row from another device can come in.
    pub(crate) columns: &'static [&'static str],
    /// Whether a row can refer to another row of the table, as a page to the page that it is in.
    pub(crate) refers_to_itself: bool,
    /// The column of the parent in which each `order_key` is unique, as the page of a block.
    pub(crate) order_in: Option<&'static str>,
    /// Whether a removal of a row syncs. A file is removed only when no block of this device uses it, and
    /// another device can still use it.
    pub(crate) removals_sync: bool,
}

impl Table {
    /// The columns that sync and are not in the key.
    pub(crate) fn values(&self) -> &'static [&'static str] {
        &self.columns[self.key.len()..]
    }
}

/// The tables that sync. A row refers only to rows of the same table or of a table before it.
pub(crate) const TABLES: &[Table] = &[
    // The author of the pages. `me` stays on each device, which has its own person.
    Table {
        name: "person",
        key: &["id"],
        columns: &["id", "name"],
        refers_to_itself: false,
        order_in: None,
        removals_sync: true,
    },
    Table {
        name: "page",
        key: &["id"],
        columns: &[
            "id",
            "title",
            "trashed_at",
            "edited_at",
            "favourite_at",
            "created_by",
            "icon",
            "parent_id",
            "tree_key",
            "favourite_key",
            "is_database",
        ],
        refers_to_itself: true,
        order_in: None,
        removals_sync: true,
    },
    // The pictures. Their bytes go as objects of their own, and never change.
    Table {
        name: "asset",
        key: &["id"],
        columns: &["id", "format"],
        refers_to_itself: false,
        order_in: None,
        removals_sync: false,
    },
    Table {
        name: "block",
        key: &["id"],
        columns: &[
            "id",
            "page_id",
            "order_key",
            "text",
            "kind",
            "depth",
            "styles",
            "data",
            "asset",
        ],
        refers_to_itself: false,
        order_in: Some("page_id"),
        removals_sync: true,
    },
    Table {
        name: "database_field",
        key: &["id"],
        columns: &[
            "id",
            "database_id",
            "name",
            "kind",
            "target_id",
            "order_key",
        ],
        refers_to_itself: false,
        order_in: None,
        removals_sync: true,
    },
    Table {
        name: "database_choice",
        key: &["id"],
        columns: &["id", "field_id", "name", "colour", "order_key"],
        refers_to_itself: false,
        order_in: None,
        removals_sync: true,
    },
    Table {
        name: "database_view",
        key: &["id"],
        columns: &[
            "id",
            "database_id",
            "name",
            "layout",
            "settings",
            "order_key",
        ],
        refers_to_itself: false,
        order_in: None,
        removals_sync: true,
    },
    Table {
        name: "field_value",
        key: &["field_id", "page_id"],
        columns: &["field_id", "page_id", "value"],
        refers_to_itself: false,
        order_in: None,
        removals_sync: true,
    },
    // The list of the changes that met. The device that merges makes each item, and the other devices copy
    // it. An item never changes, and its removal syncs, thus all the devices show the same list. `page_id`
    // has no `REFERENCES`, because an item can name a page that went. `version_id` names a version of the
    // history of the device that merged, which the other devices do not have.
    Table {
        name: "sync_conflict",
        key: &["id"],
        columns: &[
            "id",
            "made_at",
            "reason",
            "page_id",
            "kind",
            "key",
            "name",
            "other",
            "version_id",
        ],
        refers_to_itself: false,
        order_in: None,
        removals_sync: true,
    },
];

/// The columns of the tables in `TABLES`, as "table.column", that go as encrypted objects of their own, and
/// not in the entries. The receive gets the object before it writes the row, thus the column needs no
/// default. Only the test of the lists reads it.
#[cfg(test)]
pub(crate) const OBJECTS: &[&str] = &["asset.bytes"];

/// The tables, and the columns of the tables in `TABLES` as "table.column", that stay on this device.
/// Only the test of the lists reads it.
#[cfg(test)]
pub(crate) const LOCAL: &[&str] = &[
    // The time of the last open, and the title that the links show until a rename ends.
    "page.opened_at",
    "page.links_title",
    "person.me",
    // The settings of the app.
    "setting",
    // The access of the assistants, and the list of their changes for Undo.
    "assistant_access",
    "assistant_page",
    "assistant_change",
    "assistant_cell",
    "assistant_mark",
    "assistant_request",
    // Old page versions. Each device keeps its own history.
    "page_version",
    "version_block",
    "version_link",
    // Triggers make these again from the blocks.
    "link",
    "search_word",
    "block_search",
    "block_search_config",
    "block_search_data",
    "block_search_docsize",
    "block_search_idx",
    // The marks of sync itself.
    "sync_row",
    "sync_cell",
    "sync_log",
];
