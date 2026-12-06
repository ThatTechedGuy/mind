//! The tables of `state.db`: the agent changes, the approval of agent writes, and the sync state.
//!
//! Each device keeps `state.db` in its app support folder. Sync does not move it.
//! If the user deletes it, the user loses the marks and the undo of agent changes. At the next
//! sync conflict, Mind keeps the two files.

/// The version of the tables. Keep it in `PRAGMA user_version` of `state.db`.
pub const STATE_DATABASE_SCHEMA_VERSION: u32 = 1;

/// The SQL that makes each table of `state.db` in an empty database.
///
/// | Table | One row is | Writer |
/// |---|---|---|
/// | `agent_changes` | One write operation of an agent on a page (PRD A6). `text_before` is `NULL` when the agent made the page. | The write path |
/// | `agent_write_requests` | One question of `mind mcp` in "ask before write" mode (PRD A4). `answer` is `NULL` until the user answers. | `mind mcp` adds the row. The app writes the answer. |
/// | `open_app` | The last time that the open app was active. With an old time, the app is closed, and a write request fails immediately. | The app |
/// | `synced_files` | One file that this device and the bucket have. `synced_text` is the merge base of a page. It is `NULL` for a file that is not a page. | Sync |
/// | `sync_progress` | The number of the last log entry that this device read. | Sync |
///
/// Each time is in milliseconds after 1970-01-01 00:00 UTC. Each path is a vault path.
pub const STATE_DATABASE_SCHEMA_SQL: &str = "
CREATE TABLE agent_changes (
    change_id INTEGER PRIMARY KEY,
    page_path TEXT NOT NULL,
    agent_name TEXT NOT NULL,
    changed_at_ms INTEGER NOT NULL,
    text_before TEXT,
    text_after TEXT NOT NULL
) STRICT;

CREATE INDEX agent_changes_by_page_path ON agent_changes (page_path, change_id);

CREATE TABLE agent_write_requests (
    request_id INTEGER PRIMARY KEY,
    agent_name TEXT NOT NULL,
    file_path TEXT NOT NULL,
    requested_at_ms INTEGER NOT NULL,
    answer TEXT CHECK (answer IN ('allowed', 'refused')),
    answered_at_ms INTEGER
) STRICT;

CREATE TABLE open_app (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    last_active_at_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE synced_files (
    file_path TEXT PRIMARY KEY,
    object_name TEXT NOT NULL,
    log_entry_number INTEGER NOT NULL,
    file_modified_at_ms INTEGER NOT NULL,
    file_byte_size INTEGER NOT NULL,
    synced_text TEXT
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_progress (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    last_read_log_entry_number INTEGER NOT NULL
) STRICT;
";

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;

    fn make_state_database() -> Connection {
        let database = Connection::open_in_memory().unwrap();
        database.execute_batch(STATE_DATABASE_SCHEMA_SQL).unwrap();
        database
    }

    #[test]
    fn schema_makes_each_table() {
        let database = make_state_database();
        let mut statement = database
            .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
            .unwrap();
        let table_names: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            table_names,
            [
                "agent_changes",
                "agent_write_requests",
                "open_app",
                "sync_progress",
                "synced_files"
            ]
        );
    }

    #[test]
    fn agent_change_can_have_no_text_before() {
        let database = make_state_database();
        database
            .execute(
                "INSERT INTO agent_changes (page_path, agent_name, changed_at_ms, text_before, text_after)
                 VALUES ('Plan.md', 'Amp', 1796515200000, NULL, 'New page')",
                [],
            )
            .unwrap();
        let change_id: i64 = database
            .query_row("SELECT change_id FROM agent_changes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(change_id, 1);
    }

    #[test]
    fn write_request_refuses_an_answer_that_is_not_in_the_list() {
        let database = make_state_database();
        let insert_request = |answer: &str| {
            database.execute(
                "INSERT INTO agent_write_requests (agent_name, file_path, requested_at_ms, answer)
                 VALUES ('Amp', 'Plan.md', 0, ?1)",
                [answer],
            )
        };
        assert!(insert_request("allowed").is_ok());
        assert!(insert_request("refused").is_ok());
        assert!(insert_request("maybe").is_err());
    }

    #[test]
    fn open_app_and_sync_progress_have_only_one_row() {
        let database = make_state_database();
        database
            .execute(
                "INSERT INTO open_app (only_row, last_active_at_ms) VALUES (1, 0)",
                [],
            )
            .unwrap();
        assert!(
            database
                .execute(
                    "INSERT INTO open_app (only_row, last_active_at_ms) VALUES (2, 0)",
                    []
                )
                .is_err()
        );
        database
            .execute(
                "INSERT INTO sync_progress (only_row, last_read_log_entry_number) VALUES (1, 42)",
                [],
            )
            .unwrap();
    }

    #[test]
    fn synced_file_has_one_row_for_each_path() {
        let database = make_state_database();
        let insert_file = "INSERT INTO synced_files
             (file_path, object_name, log_entry_number, file_modified_at_ms, file_byte_size, synced_text)
             VALUES ('_assets/a.png', 'x9f2', 1, 0, 10, NULL)";
        database.execute(insert_file, []).unwrap();
        assert!(database.execute(insert_file, []).is_err());
    }
}
