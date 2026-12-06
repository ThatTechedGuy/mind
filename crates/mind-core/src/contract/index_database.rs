//! The tables of `index.db`: the pages, the search text, the links, and the page properties.
//!
//! `index.db` is a cache of the vault (PRD S6). If the user deletes it, Mind builds it again.
//! The index module writes each table. The database module reads `pages` and `page_properties`
//! with SQL for its queries.

/// The version of the tables. Keep it in `PRAGMA user_version` of `index.db`.
/// If the file has a different version, delete the file and build the index again.
pub const INDEX_DATABASE_SCHEMA_VERSION: u32 = 1;

/// The SQL that makes each table of `index.db` in an empty database.
///
/// | Table | One row is | Notes |
/// |---|---|---|
/// | `pages` | One page file. | `title` is the file name without `.md`. `parent_folder` is the vault path of its folder, and the empty text for the vault folder. The time and the size show if the file changed after the index read it. |
/// | `page_search` | The search text of one page (FTS5). | Its `rowid` is the `page_id` of the page. `body` is the page text without Markdown syntax. |
/// | `page_links` | One `[[...]]` link in a page. | `link_target` is the target without `#heading` and without the label. `link_context` is the text of the block that has the link. |
/// | `page_properties` | One value of one page property. | A single value has `value_position` 0. Each text of a list has its own row. A text is in `text_value`. A number is in `number_value`. A checkbox is 1 or 0 in `number_value`. An empty value has the two columns `NULL`. |
///
/// Set `PRAGMA foreign_keys = ON` on each connection. Then a deleted page also deletes its
/// links and its properties. Delete its `page_search` row in the same transaction.
pub const INDEX_DATABASE_SCHEMA_SQL: &str = "
CREATE TABLE pages (
    page_id INTEGER PRIMARY KEY,
    page_path TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    parent_folder TEXT NOT NULL,
    file_modified_at_ms INTEGER NOT NULL,
    file_byte_size INTEGER NOT NULL
) STRICT;

CREATE INDEX pages_by_parent_folder ON pages (parent_folder);

CREATE VIRTUAL TABLE page_search USING fts5 (
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);

CREATE TABLE page_links (
    source_page_id INTEGER NOT NULL REFERENCES pages (page_id) ON DELETE CASCADE,
    link_position INTEGER NOT NULL,
    link_target TEXT NOT NULL,
    link_context TEXT NOT NULL,
    PRIMARY KEY (source_page_id, link_position)
) STRICT, WITHOUT ROWID;

CREATE INDEX page_links_by_link_target ON page_links (link_target);

CREATE TABLE page_properties (
    page_id INTEGER NOT NULL REFERENCES pages (page_id) ON DELETE CASCADE,
    property_name TEXT NOT NULL,
    value_position INTEGER NOT NULL,
    text_value TEXT,
    number_value REAL,
    PRIMARY KEY (page_id, property_name, value_position)
) STRICT, WITHOUT ROWID;

CREATE INDEX page_properties_by_text_value ON page_properties (property_name, text_value);

CREATE INDEX page_properties_by_number_value ON page_properties (property_name, number_value);
";

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;

    fn make_index_database() -> Connection {
        let database = Connection::open_in_memory().unwrap();
        database.pragma_update(None, "foreign_keys", true).unwrap();
        database.execute_batch(INDEX_DATABASE_SCHEMA_SQL).unwrap();
        database
    }

    fn insert_page(database: &Connection, page_path: &str, title: &str, body: &str) -> i64 {
        database
            .execute(
                "INSERT INTO pages (page_path, title, parent_folder, file_modified_at_ms, file_byte_size)
                 VALUES (?1, ?2, '', 0, 0)",
                [page_path, title],
            )
            .unwrap();
        let page_id = database.last_insert_rowid();
        database
            .execute(
                "INSERT INTO page_search (rowid, title, body) VALUES (?1, ?2, ?3)",
                (page_id, title, body),
            )
            .unwrap();
        page_id
    }

    #[test]
    fn full_text_search_finds_a_page_by_a_word_and_by_the_start_of_a_word() {
        let database = make_index_database();
        let plan = insert_page(&database, "Plan.md", "Plan", "Build the editor für Zürich");
        insert_page(&database, "Journal.md", "Journal", "A walk in the park");

        let find_page_ids = |query: &str| -> Vec<i64> {
            database
                .prepare("SELECT rowid FROM page_search WHERE page_search MATCH ?1 ORDER BY rank")
                .unwrap()
                .query_map([query], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        assert_eq!(find_page_ids("editor"), [plan]);
        assert_eq!(find_page_ids("edi*"), [plan]);
        // The tokenizer removes the diacritics. Thus `zurich` finds `Zürich`.
        assert_eq!(find_page_ids("zurich"), [plan]);
        assert_eq!(find_page_ids("title : plan"), [plan]);
        assert!(find_page_ids("absent").is_empty());
    }

    #[test]
    fn page_path_is_unique() {
        let database = make_index_database();
        insert_page(&database, "Plan.md", "Plan", "");
        let second_insert = database.execute(
            "INSERT INTO pages (page_path, title, parent_folder, file_modified_at_ms, file_byte_size)
             VALUES ('Plan.md', 'Plan', '', 0, 0)",
            [],
        );
        assert!(second_insert.is_err());
    }

    #[test]
    fn deleted_page_also_deletes_its_links_and_its_properties() {
        let database = make_index_database();
        let page_id = insert_page(&database, "Tasks/Buy milk.md", "Buy milk", "See [[Plan]]");
        database
            .execute(
                "INSERT INTO page_links (source_page_id, link_position, link_target, link_context)
                 VALUES (?1, 0, 'Plan', 'See Plan')",
                [page_id],
            )
            .unwrap();
        database
            .execute(
                "INSERT INTO page_properties (page_id, property_name, value_position, text_value, number_value)
                 VALUES (?1, 'Tags', 0, 'home', NULL), (?1, 'Tags', 1, 'shop', NULL), (?1, 'Price', 0, NULL, 2.5)",
                [page_id],
            )
            .unwrap();

        let backlink_count: i64 = database
            .query_row(
                "SELECT count(*) FROM page_links WHERE link_target = 'Plan'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(backlink_count, 1);

        database
            .execute("DELETE FROM pages WHERE page_id = ?1", [page_id])
            .unwrap();
        let rows_left: i64 = database
            .query_row(
                "SELECT (SELECT count(*) FROM page_links) + (SELECT count(*) FROM page_properties)",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows_left, 0);
    }
}
