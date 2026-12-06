//! `state.db`: opens the database of a device, and keeps the changes of agents in it.
//!
//! The write transaction of `state.db` is the lock of the write path. See [`crate::write`].

use std::error::Error;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::contract::agent_changes::{AgentChange, AgentChangeId, AgentChangeLog};
use crate::contract::authors::{AgentName, Author, AuthorTag};
use crate::contract::local_database_error::{LocalDatabase, LocalDatabaseError};
use crate::contract::paths::PagePath;
use crate::contract::state_database::{STATE_DATABASE_SCHEMA_SQL, STATE_DATABASE_SCHEMA_VERSION};
use crate::contract::timestamp::Timestamp;

/// The time that a connection waits for the write transaction of a different connection.
///
/// One write operation holds the transaction for some milliseconds. After this time, the
/// operation that waits returns an error.
const WRITE_TRANSACTION_WAIT: Duration = Duration::from_secs(5);

/// Opens `state.db`. Makes the file and its tables if the device does not have them.
///
/// Each process and each thread opens its own connection to the one file of the device.
///
/// # Errors
///
/// Returns an error if SQLite cannot open the file, or if a newer version of Mind made the
/// tables.
pub fn open_state_database(database_file: &Path) -> Result<Connection, LocalDatabaseError> {
    let mut state_database = Connection::open(database_file).map_err(to_state_database_error)?;
    make_state_tables(&mut state_database).map_err(to_state_database_error)?;
    Ok(state_database)
}

/// Sets the options of a connection, and makes the tables in an empty database.
fn make_state_tables(state_database: &mut Connection) -> Result<(), Box<dyn Error + Send + Sync>> {
    state_database.busy_timeout(WRITE_TRANSACTION_WAIT)?;
    // With the write-ahead log, a read operation of the app does not stop the commit of a write
    // operation. A file system that cannot use the log keeps the rollback journal, which is
    // also correct.
    state_database.pragma_update(None, "journal_mode", "WAL")?;
    // Two processes can open a new file at the same time. The transaction lets only one of
    // them make the tables.
    let transaction = state_database.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let schema_version: u32 =
        transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if schema_version == 0 {
        transaction.execute_batch(STATE_DATABASE_SCHEMA_SQL)?;
        transaction.pragma_update(None, "user_version", STATE_DATABASE_SCHEMA_VERSION)?;
    } else if schema_version != STATE_DATABASE_SCHEMA_VERSION {
        return Err(format!(
            "the tables have version {schema_version}, and this version of Mind reads only version {STATE_DATABASE_SCHEMA_VERSION}"
        )
        .into());
    }
    transaction.commit()?;
    Ok(())
}

/// Starts the write transaction that is the lock of one write operation.
///
/// The function waits while a different connection has the write transaction. If the process
/// stops, SQLite releases the transaction.
pub(crate) fn begin_write_transaction(
    state_database: &mut Connection,
) -> Result<Transaction<'_>, LocalDatabaseError> {
    state_database
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(to_state_database_error)
}

/// Commits the write transaction of one write operation.
pub(crate) fn commit_write_transaction(
    write_transaction: Transaction<'_>,
) -> Result<(), LocalDatabaseError> {
    write_transaction.commit().map_err(to_state_database_error)
}

/// Adds the row of one write operation of an agent. Call it in the write transaction of that
/// write operation.
///
/// `text_before` is `None` when the agent made the page.
pub(crate) fn insert_agent_change(
    write_transaction: &Transaction<'_>,
    page: &PagePath,
    agent: &AgentName,
    time: Timestamp,
    text_before: Option<&str>,
    text_after: &str,
) -> Result<(), LocalDatabaseError> {
    write_transaction
        .execute(
            "INSERT INTO agent_changes (page_path, agent_name, changed_at_ms, text_before, text_after)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                page.as_str(),
                agent.as_str(),
                time.as_unix_milliseconds(),
                text_before,
                text_after,
            ),
        )
        .map_err(to_state_database_error)?;
    Ok(())
}

/// The table `agent_changes` of `state.db`.
#[derive(Debug)]
pub struct AgentChangeTable {
    state_database: Connection,
}

impl AgentChangeTable {
    /// Makes the table from a connection that [`open_state_database`] opened.
    pub fn new(state_database: Connection) -> Self {
        Self { state_database }
    }
}

impl AgentChangeLog for AgentChangeTable {
    fn list_agent_changes(&self, page: &PagePath) -> Result<Vec<AgentChange>, LocalDatabaseError> {
        let mut statement = self
            .state_database
            .prepare(
                "SELECT change_id, agent_name, changed_at_ms, text_before, text_after
                 FROM agent_changes WHERE page_path = ?1 ORDER BY change_id",
            )
            .map_err(to_state_database_error)?;
        let agent_changes = statement
            .query_map([page.as_str()], |row| {
                let agent_name: String = row.get(1)?;
                let author_tag = AuthorTag::new(
                    Author::Agent(AgentName::new(&agent_name)),
                    Timestamp::from_unix_milliseconds(row.get(2)?),
                );
                Ok(AgentChange::new(
                    AgentChangeId::from_number(row.get(0)?),
                    page.clone(),
                    author_tag,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .map_err(to_state_database_error)?;
        agent_changes
            .collect::<Result<Vec<AgentChange>, rusqlite::Error>>()
            .map_err(to_state_database_error)
    }

    fn remove_agent_change(&mut self, change: AgentChangeId) -> Result<(), LocalDatabaseError> {
        self.state_database
            .execute(
                "DELETE FROM agent_changes WHERE change_id = ?1",
                [change.as_number()],
            )
            .map_err(to_state_database_error)?;
        Ok(())
    }

    fn move_agent_changes(
        &mut self,
        page: &PagePath,
        new_page: &PagePath,
    ) -> Result<(), LocalDatabaseError> {
        self.state_database
            .execute(
                "UPDATE agent_changes SET page_path = ?2 WHERE page_path = ?1",
                [page.as_str(), new_page.as_str()],
            )
            .map_err(to_state_database_error)?;
        Ok(())
    }
}

/// Makes the error of `state.db` from its cause.
fn to_state_database_error(cause: impl Into<Box<dyn Error + Send + Sync>>) -> LocalDatabaseError {
    LocalDatabaseError::new(LocalDatabase::State, cause.into())
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::process;

    use super::*;

    fn open_state_database_in_memory() -> Connection {
        open_state_database(Path::new(":memory:")).unwrap()
    }

    fn insert_change(state_database: &mut Connection, page: &str, text_after: &str) {
        let write_transaction = begin_write_transaction(state_database).unwrap();
        insert_agent_change(
            &write_transaction,
            &PagePath::new(page).unwrap(),
            &AgentName::new("Amp"),
            Timestamp::from_unix_milliseconds(1_796_515_200_000),
            None,
            text_after,
        )
        .unwrap();
        commit_write_transaction(write_transaction).unwrap();
    }

    fn list_texts_after(agent_change_table: &AgentChangeTable, page: &str) -> Vec<String> {
        agent_change_table
            .list_agent_changes(&PagePath::new(page).unwrap())
            .unwrap()
            .iter()
            .map(|agent_change| agent_change.text_after().to_owned())
            .collect()
    }

    #[test]
    fn list_gives_the_changes_of_one_page_with_the_oldest_first() {
        let mut state_database = open_state_database_in_memory();
        insert_change(&mut state_database, "Plan.md", "first\n");
        insert_change(&mut state_database, "Other.md", "other\n");
        insert_change(&mut state_database, "Plan.md", "second\n");
        let agent_change_table = AgentChangeTable::new(state_database);

        let plan = PagePath::new("Plan.md").unwrap();
        let agent_changes = agent_change_table.list_agent_changes(&plan).unwrap();
        assert_eq!(agent_changes.len(), 2);
        assert_eq!(agent_changes[0].text_after(), "first\n");
        assert_eq!(agent_changes[1].text_after(), "second\n");
        assert!(agent_changes[0].id() < agent_changes[1].id());
        assert_eq!(agent_changes[0].page(), &plan);
        assert_eq!(agent_changes[0].text_before(), None);
        assert_eq!(
            agent_changes[0].author_tag(),
            &AuthorTag::new(
                Author::Agent(AgentName::new("Amp")),
                Timestamp::from_unix_milliseconds(1_796_515_200_000),
            )
        );
    }

    #[test]
    fn remove_deletes_only_the_one_change() {
        let mut state_database = open_state_database_in_memory();
        insert_change(&mut state_database, "Plan.md", "first\n");
        insert_change(&mut state_database, "Plan.md", "second\n");
        let mut agent_change_table = AgentChangeTable::new(state_database);
        let plan = PagePath::new("Plan.md").unwrap();
        let first_change = agent_change_table.list_agent_changes(&plan).unwrap()[0].id();

        agent_change_table
            .remove_agent_change(first_change)
            .unwrap();

        assert_eq!(
            list_texts_after(&agent_change_table, "Plan.md"),
            ["second\n"]
        );
    }

    #[test]
    fn move_gives_the_changes_of_one_page_to_its_new_path() {
        let mut state_database = open_state_database_in_memory();
        insert_change(&mut state_database, "Plan.md", "plan\n");
        insert_change(&mut state_database, "Other.md", "other\n");
        let mut agent_change_table = AgentChangeTable::new(state_database);

        agent_change_table
            .move_agent_changes(
                &PagePath::new("Plan.md").unwrap(),
                &PagePath::new("Projects/Plan v2.md").unwrap(),
            )
            .unwrap();

        assert!(list_texts_after(&agent_change_table, "Plan.md").is_empty());
        assert_eq!(
            list_texts_after(&agent_change_table, "Projects/Plan v2.md"),
            ["plan\n"]
        );
        assert_eq!(
            list_texts_after(&agent_change_table, "Other.md"),
            ["other\n"]
        );
    }

    #[test]
    fn a_transaction_that_does_not_commit_adds_no_row() {
        let mut state_database = open_state_database_in_memory();
        let write_transaction = begin_write_transaction(&mut state_database).unwrap();
        insert_agent_change(
            &write_transaction,
            &PagePath::new("Plan.md").unwrap(),
            &AgentName::new("Amp"),
            Timestamp::from_unix_milliseconds(0),
            Some("before\n"),
            "after\n",
        )
        .unwrap();
        drop(write_transaction);

        let agent_change_table = AgentChangeTable::new(state_database);
        assert!(list_texts_after(&agent_change_table, "Plan.md").is_empty());
    }

    #[test]
    fn open_keeps_the_rows_of_a_file_and_refuses_the_tables_of_a_newer_version() {
        let database_file = env::temp_dir().join(format!("mind-core-state-{}.db", process::id()));
        let remove_database_files = || {
            for ending in ["", "-wal", "-shm"] {
                let mut file_name = database_file.clone().into_os_string();
                file_name.push(ending);
                // The file is not there before the first open operation.
                let _ = fs::remove_file(file_name);
            }
        };
        remove_database_files();

        let mut state_database = open_state_database(&database_file).unwrap();
        insert_change(&mut state_database, "Plan.md", "kept\n");
        drop(state_database);
        let state_database = open_state_database(&database_file).unwrap();
        let journal_mode: String = state_database
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(journal_mode, "wal");
        state_database
            .pragma_update(None, "user_version", STATE_DATABASE_SCHEMA_VERSION + 1)
            .unwrap();
        let agent_change_table = AgentChangeTable::new(state_database);
        assert_eq!(list_texts_after(&agent_change_table, "Plan.md"), ["kept\n"]);
        drop(agent_change_table);

        let error = open_state_database(&database_file).unwrap_err();
        assert_eq!(error.database(), LocalDatabase::State);
        assert!(error.source().unwrap().to_string().contains("version 2"));
        remove_database_files();
    }
}
