//! What: This file is responsible for the database. It is the one owner of the database file.
//! Why: each SQLite call can wait for the disk. One thread makes all the calls, thus the UI
//! thread never waits, and the database has one writer.
//! How: `Database` is a handle that sends jobs through a channel to the database thread. Each
//! job returns its result through a one-shot channel, which the caller awaits as a future. The
//! thread stops when the last handle is dropped. The repositories of the features send the
//! jobs; the apps only open the database and give it to the services.

mod migrations;

use std::{cmp::Ordering, fs, path::Path, sync::mpsc, thread};

use futures_channel::oneshot;
use rusqlite::{Connection, functions::FunctionFlags};
use uuid::Uuid;

use crate::{
    Error, Result,
    pages::{linked_pages, search_words},
};

/// A job for the database thread. It gets the one connection to the database.
type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// A handle to the database thread. A clone is cheap and sends to the same thread.
#[derive(Debug, Clone)]
pub struct Database {
    jobs: mpsc::Sender<Job>,
}

impl Database {
    /// Opens the database at `path`. It makes the file and its folder if they are not there,
    /// and brings an older schema up to date.
    ///
    /// This call waits until the file is open, thus an app calls it one time, before its first
    /// window. All the other calls return a future at once.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_owned();
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (opened_tx, opened_rx) = mpsc::channel();
        thread::Builder::new()
            .name("mind-store".into())
            .spawn(move || {
                let mut db = match connect(&path) {
                    Ok(db) => db,
                    Err(error) => {
                        let _ = opened_tx.send(Err(error));
                        return;
                    }
                };
                let _ = opened_tx.send(Ok(()));
                // The loop ends when all the handles are dropped. Then the connection closes.
                for job in inbox {
                    job(&mut db);
                }
            })?;
        // A closed channel with no message means that the thread stopped before it replied.
        opened_rx.recv().map_err(|_| Error::DatabaseStopped)??;
        Ok(Self { jobs })
    }

    /// Sends `job` to the database thread, and returns a future with its result.
    /// The future does not borrow `self`.
    pub(crate) fn call<T, F>(&self, job: F) -> impl Future<Output = Result<T>> + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let (reply, answer) = oneshot::channel();
        let sent = self
            .jobs
            .send(Box::new(move |db: &mut Connection| {
                // When the caller dropped the future, no one wants the result.
                let _ = reply.send(job(db));
            }))
            .is_ok();
        async move {
            if !sent {
                return Err(Error::DatabaseStopped);
            }
            // The answer is cancelled when the thread stopped before the job ran.
            answer.await.map_err(|_| Error::DatabaseStopped)?
        }
    }
}

/// Opens the file on the database thread and makes it ready for the queries.
fn connect(path: &Path) -> Result<Connection> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut db = Connection::open(path)?;
    // SQLite checks the `REFERENCES` rules only when this is on, and only for this connection.
    db.pragma_update(None, "foreign_keys", true)?;
    // With the write-ahead log, a commit appends to one file and does not wait for readers,
    // thus the saves while the user types are short. A crash keeps each commit or none of it.
    // The mode stays in the file.
    // This pragma returns the new mode as a row.
    db.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    add_functions(&db)?;
    migrations::migrate(&mut db)?;
    Ok(db)
}

/// Adds the SQL functions and the orders of text that the queries and the migrations use.
fn add_functions(db: &Connection) -> Result<()> {
    // `uuid7_ms(id)` gives the time, in milliseconds since 1970, in the first 6 bytes of a
    // UUIDv7: the time that the page was made. The migrations use it.
    db.create_scalar_function(
        "uuid7_ms",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context| {
            let id: Uuid = context.get(0)?;
            Ok(id.get_timestamp().map_or(0, |time| {
                let (seconds, nanoseconds) = time.to_unix();
                seconds as i64 * 1000 + i64::from(nanoseconds / 1_000_000)
            }))
        },
    )?;
    // `COLLATE reading` sorts titles as a person reads them: "Note 2" before "Note 10".
    db.create_collation("reading", reading)?;
    // `uuid_v7()` gives a new id to each row of a query, thus one statement can copy many
    // rows. Each call gives a different id, thus the function is not marked deterministic.
    db.create_scalar_function("uuid_v7", 0, FunctionFlags::SQLITE_UTF8, |_| {
        Ok(Uuid::now_v7())
    })?;
    // The triggers of the `link` and `search_word` tables use these two, which give JSON lists.
    let pure = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("linked_pages", 1, pure, |context| {
        Ok(linked_pages(context.get_raw(0).as_blob()?))
    })?;
    db.create_scalar_function("search_words", 1, pure, |context| {
        Ok(search_words(context.get_raw(0).as_str()?))
    })?;
    Ok(())
}

/// Compares two titles as a person reads them: with no difference between capital and small
/// letters, and each run of digits as one number, thus "Note 2" comes before "Note 10".
pub(crate) fn reading(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (x, y) = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            // The longer number, without its leading zeros, is the larger one. Numbers of the
            // same length compare as text.
            let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                let mut digits = String::new();
                while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                    digits.push(digit);
                }
                digits.trim_start_matches('0').to_owned()
            };
            let (x, y) = (number(&mut a), number(&mut b));
            x.len().cmp(&y.len()).then(x.cmp(&y))
        } else {
            a.next();
            b.next();
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(Box::new(error))
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::reading;

    #[test]
    fn reading_order_reads_numbers_as_numbers_and_ignores_case() {
        assert_eq!(reading("Note 2", "Note 10"), Ordering::Less);
        assert_eq!(reading("Note 10", "Note 9b"), Ordering::Greater);
        assert_eq!(reading("beta", "Alpha"), Ordering::Greater);
        assert_eq!(reading("Note 007", "note 7"), Ordering::Equal);
        assert_eq!(reading("Note", "Note 1"), Ordering::Less);
    }
}
