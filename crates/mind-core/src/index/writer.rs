//! The writer of `index.db`: it makes the file and keeps its rows the same as the vault.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::contract::index_database::{INDEX_DATABASE_SCHEMA_SQL, INDEX_DATABASE_SCHEMA_VERSION};
use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::page_markdown::PageTextParser;
use crate::contract::page_properties::PropertiesYamlEditor;
use crate::contract::paths::PagePath;
use crate::contract::timestamp::Timestamp;
use crate::contract::vault_index::VaultIndexWriter;
use crate::index::index_database_error;
use crate::index::page_rows::{PageRows, PageRowsReader};
use crate::index::vault_files::{self, PageFileStatus};

/// The files that SQLite adds next to the database file in WAL mode.
const WAL_FILE_ENDINGS: [&str; 2] = ["-wal", "-shm"];

/// Keeps `index.db` the same as the vault folder.
///
/// Use it on one thread that is not the UI thread. Each function writes in one transaction.
/// Thus a reader sees the index before the change or after it, and never a part of it.
pub struct IndexWriter {
    connection: Connection,
    vault_folder: PathBuf,
    page_rows_reader: PageRowsReader,
}

impl IndexWriter {
    /// Opens `index_database_file` for the vault in `vault_folder`.
    ///
    /// If the file is not there, is not a database, or has a different schema version, the
    /// function deletes it and makes an empty index. Then call
    /// [`VaultIndexWriter::update_index_from_vault`] to read the vault into it.
    ///
    /// # Errors
    ///
    /// Returns an error if SQLite cannot make the file, or the file system cannot delete the
    /// old file.
    pub fn open(
        index_database_file: &Path,
        vault_folder: PathBuf,
        page_parser: Box<dyn PageTextParser + Send>,
        properties_editor: Box<dyn PropertiesYamlEditor + Send>,
    ) -> Result<Self, LocalDatabaseError> {
        let connection = open_index_database(index_database_file)?;
        Ok(Self {
            connection,
            vault_folder,
            page_rows_reader: PageRowsReader::new(page_parser, properties_editor),
        })
    }
}

impl VaultIndexWriter for IndexWriter {
    fn index_page(
        &mut self,
        page: &PagePath,
        page_text: &str,
        file_modified: Timestamp,
    ) -> Result<(), LocalDatabaseError> {
        let page_rows = self.page_rows_reader.read_page_rows(page_text.to_owned());
        let transaction = self
            .connection
            .transaction()
            .map_err(index_database_error)?;
        delete_page_rows(&transaction, page.as_str()).map_err(index_database_error)?;
        insert_page_rows(
            &transaction,
            page,
            file_modified,
            page_text.len(),
            &page_rows,
        )
        .map_err(index_database_error)?;
        transaction.commit().map_err(index_database_error)
    }

    fn remove_page_from_index(&mut self, page: &PagePath) -> Result<(), LocalDatabaseError> {
        let transaction = self
            .connection
            .transaction()
            .map_err(index_database_error)?;
        delete_page_rows(&transaction, page.as_str()).map_err(index_database_error)?;
        transaction.commit().map_err(index_database_error)
    }

    fn update_index_from_vault(&mut self) -> Result<(), LocalDatabaseError> {
        let page_files = vault_files::list_page_files(&self.vault_folder);
        let transaction = self
            .connection
            .transaction()
            .map_err(index_database_error)?;
        let indexed_files = read_indexed_file_states(&transaction).map_err(index_database_error)?;
        for page_file in &page_files {
            let file_state = (page_file.modified, sql_integer(page_file.byte_size));
            if indexed_files.get(page_file.page.as_str()) != Some(&file_state) {
                index_page_file(
                    &transaction,
                    &self.page_rows_reader,
                    &self.vault_folder,
                    page_file,
                )
                .map_err(index_database_error)?;
            }
        }
        let vault_pages: HashSet<&str> = page_files
            .iter()
            .map(|page_file| page_file.page.as_str())
            .collect();
        for indexed_page in indexed_files.keys() {
            if !vault_pages.contains(indexed_page.as_str()) {
                delete_page_rows(&transaction, indexed_page).map_err(index_database_error)?;
            }
        }
        transaction.commit().map_err(index_database_error)
    }

    fn rebuild_index(&mut self) -> Result<(), LocalDatabaseError> {
        let page_files = vault_files::list_page_files(&self.vault_folder);
        let transaction = self
            .connection
            .transaction()
            .map_err(index_database_error)?;
        // New tables are faster than a deletion of each row of the full-text index.
        transaction
            .execute_batch(
                "DROP TABLE page_links;
                 DROP TABLE page_properties;
                 DROP TABLE page_search;
                 DROP TABLE pages;",
            )
            .and_then(|()| transaction.execute_batch(INDEX_DATABASE_SCHEMA_SQL))
            .map_err(index_database_error)?;
        for page_file in &page_files {
            index_page_file(
                &transaction,
                &self.page_rows_reader,
                &self.vault_folder,
                page_file,
            )
            .map_err(index_database_error)?;
        }
        transaction.commit().map_err(index_database_error)
    }
}

/// Opens the index database, or makes it again when Mind cannot use the file.
fn open_index_database(index_database_file: &Path) -> Result<Connection, LocalDatabaseError> {
    if read_schema_version(index_database_file).ok() == Some(INDEX_DATABASE_SCHEMA_VERSION) {
        return open_index_connection(index_database_file).map_err(index_database_error);
    }
    delete_index_database_files(index_database_file)?;
    make_index_database(index_database_file).map_err(index_database_error)
}

/// Returns the schema version of the file. A new empty file has the version 0.
fn read_schema_version(index_database_file: &Path) -> rusqlite::Result<u32> {
    let connection = Connection::open(index_database_file)?;
    connection.pragma_query_value(None, "user_version", |row| row.get(0))
}

/// Opens a connection with the settings that each writer connection needs.
fn open_index_connection(index_database_file: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(index_database_file)?;
    // In WAL mode, a reader does not wait for the writer.
    connection.pragma_update(None, "journal_mode", "WAL")?;
    // The index is a cache of the vault. After a power loss, Mind can read the vault again.
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    // The schema needs this setting for the deletion of the links and the properties of a page.
    connection.pragma_update(None, "foreign_keys", true)?;
    Ok(connection)
}

/// Makes the tables and the schema version in one transaction.
///
/// If the app stops in the transaction, the file keeps the version 0. Then the next start
/// makes the file again.
fn make_index_database(index_database_file: &Path) -> rusqlite::Result<Connection> {
    let mut connection = open_index_connection(index_database_file)?;
    let transaction = connection.transaction()?;
    transaction.execute_batch(INDEX_DATABASE_SCHEMA_SQL)?;
    transaction.pragma_update(None, "user_version", INDEX_DATABASE_SCHEMA_VERSION)?;
    transaction.commit()?;
    Ok(connection)
}

/// Deletes the database file and its WAL files. A file that is not there is not an error.
///
/// The WAL files go first. Thus SQLite cannot apply an old WAL file to a new database file.
fn delete_index_database_files(index_database_file: &Path) -> Result<(), LocalDatabaseError> {
    let wal_files = WAL_FILE_ENDINGS.map(|ending| {
        let mut file_name = index_database_file.as_os_str().to_owned();
        file_name.push(ending);
        PathBuf::from(file_name)
    });
    for file in wal_files
        .iter()
        .map(PathBuf::as_path)
        .chain([index_database_file])
    {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(index_database_error(error));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Returns the time and the size of each page file, as the index read them.
fn read_indexed_file_states(
    connection: &Connection,
) -> rusqlite::Result<HashMap<String, (Timestamp, i64)>> {
    let mut statement =
        connection.prepare("SELECT page_path, file_modified_at_ms, file_byte_size FROM pages")?;
    let rows = statement.query_map([], |row| {
        let modified = Timestamp::from_unix_milliseconds(row.get(1)?);
        Ok((row.get(0)?, (modified, row.get(2)?)))
    })?;
    rows.collect()
}

/// Reads one page file and writes its rows. A file that Mind cannot read gets no rows.
fn index_page_file(
    connection: &Connection,
    page_rows_reader: &PageRowsReader,
    vault_folder: &Path,
    page_file: &PageFileStatus,
) -> rusqlite::Result<()> {
    delete_page_rows(connection, page_file.page.as_str())?;
    let file = page_file
        .page
        .as_vault_path()
        .to_file_system_path(vault_folder);
    let Ok(page_text) = fs::read_to_string(file) else {
        return Ok(());
    };
    let byte_size = page_text.len();
    let page_rows = page_rows_reader.read_page_rows(page_text);
    insert_page_rows(
        connection,
        &page_file.page,
        page_file.modified,
        byte_size,
        &page_rows,
    )
}

/// Returns a size or a position as an SQLite integer.
///
/// SQLite has only signed 64-bit integers. No file or page has a size near `i64::MAX`.
fn sql_integer(value: impl TryInto<i64>) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}

/// Deletes the rows of one page. The schema deletes its links and its properties.
fn delete_page_rows(connection: &Connection, page_path: &str) -> rusqlite::Result<()> {
    let page_id: Option<i64> = connection
        .prepare_cached("SELECT page_id FROM pages WHERE page_path = ?1")?
        .query_row([page_path], |row| row.get(0))
        .optional()?;
    let Some(page_id) = page_id else {
        return Ok(());
    };
    connection
        .prepare_cached("DELETE FROM page_search WHERE rowid = ?1")?
        .execute([page_id])?;
    connection
        .prepare_cached("DELETE FROM pages WHERE page_id = ?1")?
        .execute([page_id])?;
    Ok(())
}

/// Inserts the rows of one page. The page must have no rows.
fn insert_page_rows(
    connection: &Connection,
    page: &PagePath,
    file_modified: Timestamp,
    file_byte_size: usize,
    page_rows: &PageRows,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO pages (page_path, title, parent_folder, file_modified_at_ms, file_byte_size)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute((
            page.as_str(),
            page.title(),
            page.parent_folder().as_str(),
            file_modified.as_unix_milliseconds(),
            sql_integer(file_byte_size),
        ))?;
    let page_id = connection.last_insert_rowid();
    connection
        .prepare_cached("INSERT INTO page_search (rowid, title, body) VALUES (?1, ?2, ?3)")?
        .execute((page_id, page.title(), &page_rows.search_body))?;

    let mut insert_link = connection.prepare_cached(
        "INSERT INTO page_links (source_page_id, link_position, link_target, link_context)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (position, link) in page_rows.links.iter().enumerate() {
        insert_link.execute((page_id, sql_integer(position), &link.target, &link.context))?;
    }

    let mut insert_property_value = connection.prepare_cached(
        "INSERT INTO page_properties (page_id, property_name, value_position, text_value, number_value)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for value in &page_rows.property_values {
        insert_property_value.execute((
            page_id,
            &value.name,
            sql_integer(value.position),
            &value.text_value,
            value.number_value,
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::test_page_readers::{LinePageParser, TemporaryFolder};
    use crate::props::LosslessPropertiesEditor;

    fn open_writer(folder: &TemporaryFolder) -> IndexWriter {
        IndexWriter::open(
            &folder.path().join("index.db"),
            folder.path().join("vault"),
            Box::new(LinePageParser),
            Box::new(LosslessPropertiesEditor),
        )
        .unwrap()
    }

    fn count_rows(writer: &IndexWriter, table: &str) -> i64 {
        writer
            .connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn list_page_paths(writer: &IndexWriter) -> Vec<String> {
        writer
            .connection
            .prepare("SELECT page_path FROM pages ORDER BY page_path")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn index_page_writes_each_table_and_replaces_the_old_rows() {
        let folder = TemporaryFolder::new("index-page");
        let mut writer = open_writer(&folder);
        let page = PagePath::new("Projects/Plan.md").unwrap();
        let modified = Timestamp::from_unix_milliseconds(1_000);
        let page_text = "---\nStatus: Done\nTags: [home, shop]\n---\nSee [[Budget]] and [[Ana]]\n";
        writer.index_page(&page, page_text, modified).unwrap();

        let (title, parent_folder, size): (String, String, i64) = writer
            .connection
            .query_row(
                "SELECT title, parent_folder, file_byte_size FROM pages",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (title.as_str(), parent_folder.as_str(), size),
            ("Plan", "Projects", 67)
        );
        assert_eq!(count_rows(&writer, "page_search"), 1);
        assert_eq!(count_rows(&writer, "page_links"), 2);
        assert_eq!(count_rows(&writer, "page_properties"), 3);

        writer
            .index_page(&page, "No links now\n", modified)
            .unwrap();
        assert_eq!(count_rows(&writer, "pages"), 1);
        assert_eq!(count_rows(&writer, "page_search"), 1);
        assert_eq!(count_rows(&writer, "page_links"), 0);
        assert_eq!(count_rows(&writer, "page_properties"), 0);

        writer.remove_page_from_index(&page).unwrap();
        for table in ["pages", "page_search", "page_links", "page_properties"] {
            assert_eq!(count_rows(&writer, table), 0, "{table}");
        }
    }

    #[test]
    fn update_reads_only_changed_files_and_removes_deleted_pages() {
        let folder = TemporaryFolder::new("index-update");
        folder.write_file("vault/Plan.md", "Plan text\n");
        folder.write_file("vault/Old.md", "Old text\n");
        let mut writer = open_writer(&folder);
        writer.update_index_from_vault().unwrap();
        assert_eq!(list_page_paths(&writer), ["Old.md", "Plan.md"]);

        // A row that the vault does not have shows if the update reads the file again.
        writer
            .connection
            .execute("UPDATE page_search SET body = 'stale'", [])
            .unwrap();
        folder.remove_file("vault/Old.md");
        folder.write_file("vault/New.md", "New text\n");
        writer.update_index_from_vault().unwrap();

        assert_eq!(list_page_paths(&writer), ["New.md", "Plan.md"]);
        let stale_rows: i64 = writer
            .connection
            .query_row(
                "SELECT count(*) FROM page_search WHERE body = 'stale'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stale_rows, 1, "the update read the unchanged file again");
    }

    #[test]
    fn rebuild_reads_each_file_again() {
        let folder = TemporaryFolder::new("index-rebuild");
        folder.write_file("vault/Plan.md", "Plan text\n");
        let mut writer = open_writer(&folder);
        writer
            .index_page(
                &PagePath::new("Gone.md").unwrap(),
                "x",
                Timestamp::from_unix_milliseconds(0),
            )
            .unwrap();
        writer
            .connection
            .execute("UPDATE page_search SET body = 'stale'", [])
            .unwrap();
        writer.rebuild_index().unwrap();
        assert_eq!(list_page_paths(&writer), ["Plan.md"]);
        let body: String = writer
            .connection
            .query_row("SELECT body FROM page_search", [], |row| row.get(0))
            .unwrap();
        assert_eq!(body, "Plan text\n");
    }

    #[test]
    fn file_that_is_not_utf8_stays_out_of_the_index() {
        let folder = TemporaryFolder::new("index-not-utf8");
        folder.write_file("vault/Plan.md", "Plan text\n");
        fs::write(folder.path().join("vault/Binary.md"), [0xff, 0xfe, 0x00]).unwrap();
        let mut writer = open_writer(&folder);
        writer.update_index_from_vault().unwrap();
        assert_eq!(list_page_paths(&writer), ["Plan.md"]);
    }

    #[test]
    fn deleted_index_file_is_made_again_from_the_vault() {
        let folder = TemporaryFolder::new("index-deleted");
        folder.write_file("vault/Plan.md", "Plan text\n");
        let mut writer = open_writer(&folder);
        writer.update_index_from_vault().unwrap();
        drop(writer);

        for file in ["index.db", "index.db-wal", "index.db-shm"] {
            let _ = fs::remove_file(folder.path().join(file));
        }
        let mut writer = open_writer(&folder);
        assert!(list_page_paths(&writer).is_empty());
        writer.update_index_from_vault().unwrap();
        assert_eq!(list_page_paths(&writer), ["Plan.md"]);
    }

    #[test]
    fn file_that_is_not_an_index_of_this_version_is_replaced() {
        let not_a_database = TemporaryFolder::new("index-not-a-database");
        not_a_database.write_file("index.db", "This is not SQLite");

        let old_schema = TemporaryFolder::new("index-old-schema");
        Connection::open(old_schema.path().join("index.db"))
            .unwrap()
            .execute_batch("CREATE TABLE pages (page_path); PRAGMA user_version = 99;")
            .unwrap();

        for folder in [not_a_database, old_schema] {
            folder.write_file("vault/Plan.md", "Plan text\n");
            let mut writer = open_writer(&folder);
            writer.update_index_from_vault().unwrap();
            assert_eq!(list_page_paths(&writer), ["Plan.md"]);
        }
    }
}
