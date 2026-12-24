//! What: This file is responsible for the database. It is the one owner of the database file.
//! Why: each SQLite call can wait for the disk. One thread makes all the calls, thus the UI
//! thread never waits, and the database has one writer.
//! How: `Database` is a handle that sends jobs through a channel to the database thread. Each
//! job returns its result through a one-shot channel, which the caller awaits as a future. The
//! thread stops when the last handle is dropped. The repositories of the features send the
//! jobs; the apps only open the database and give it to the services.

mod migrations;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use futures_channel::oneshot;
use rusqlite::{Connection, TransactionBehavior, functions::FunctionFlags};
use uuid::Uuid;

use crate::{
    Error, RequestId, Result, assistants,
    pages::{linked_pages, search_words},
    reading::reading,
    sync,
};

/// A job for the database thread. It gets the one connection to the database.
type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// A handle to the database thread. A clone is cheap and sends to the same thread.
#[derive(Debug, Clone)]
pub struct Database {
    jobs: mpsc::Sender<Job>,
    /// The assistant that uses this handle, or `None` for the user.
    author: Option<Arc<str>>,
    /// The request that the user said yes to, for one change in the mode "ask".
    request: Option<RequestId>,
    /// What the assistant does with this handle, such as "Rename “Plan” to “Goals”".
    summary: Option<Arc<str>>,
}

impl Database {
    /// The file of the notes of the user with the home folder `home`. The Mac app and the `mind` command
    /// must open the same file.
    pub fn file_of(home: &Path) -> PathBuf {
        // macOS keeps the data of apps in this folder.
        home.join("Library/Application Support/Mind/mind.db")
    }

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
        Ok(Self {
            jobs,
            author: None,
            request: None,
            summary: None,
        })
    }

    /// The same database for the assistant `author`, such as "Claude Code". The history of the pages
    /// gives its name to each change of the services that get this handle.
    pub fn by(&self, author: &str) -> Self {
        Self {
            author: Some(author.into()),
            ..self.clone()
        }
    }

    /// The same database for the change of an assistant that `summary` tells. The list of the changes shows
    /// the text.
    pub fn with_summary(&self, summary: &str) -> Self {
        Self {
            summary: Some(summary.into()),
            ..self.clone()
        }
    }

    /// The same database for the one change that the user allowed with `request`.
    pub fn with_request(&self, request: RequestId) -> Self {
        Self {
            request: Some(request),
            ..self.clone()
        }
    }

    /// The same database for the work that follows from a change and is no change of its own, such as the
    /// new title in the links to a renamed page.
    pub(crate) fn unguarded(&self) -> Self {
        Self {
            author: None,
            request: None,
            ..self.clone()
        }
    }

    /// The assistant that uses this handle, or `None` for the user.
    pub(crate) fn author(&self) -> Option<Arc<str>> {
        self.author.clone()
    }

    /// A number that is new after each change that another program made to the file, such as the `mind`
    /// command. A change from this handle or its clones keeps it. The call reads no table, thus an app
    /// can ask some times each second.
    pub fn outside_changes(&self) -> impl Future<Output = Result<i64>> + use<> {
        self.call(|db: &mut Connection| {
            Ok(db.pragma_query_value(None, "data_version", |row| row.get(0))?)
        })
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

    /// As `write`, for a job that only the user can do. It fails for an assistant.
    pub(crate) fn write_as_user<T, F>(&self, job: F) -> impl Future<Output = Result<T>> + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        let by_user = self.author.is_none();
        self.unguarded()
            .write(move |db: &Connection| match by_user {
                true => job(db),
                false => Err(Error::OnlyTheUser),
            })
    }

    /// Sends `job`, which changes the database, to the database thread, and returns a future with its
    /// result. The job runs in one transaction, thus a crash or an error leaves none of its changes.
    /// A change of an assistant must have the access that the user gave, and is kept for Undo.
    pub(crate) fn write<T, F>(&self, job: F) -> impl Future<Output = Result<T>> + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        let (author, request, summary) = (self.author(), self.request, self.summary.clone());
        self.call(move |db: &mut Connection| {
            // The write lock at the start. A transaction that takes it at its first write fails at
            // once, with no wait, when another program, such as the `mind` command, wrote after the
            // transaction started to read.
            let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let result = match author {
                Some(author) => {
                    let summary = summary.as_deref().unwrap_or_default();
                    assistants::guard(&transaction, (&author, summary), request, job)?
                }
                None => job(&transaction)?,
            };
            transaction.commit()?;
            Ok(result)
        })
    }
}

/// Opens the file and makes it ready for the queries: on the database thread, and for the sync, which has
/// its own connection.
pub(crate) fn connect(path: &Path) -> Result<Connection> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut db = Connection::open(path)?;
    // Some programs that change pages of thousands of blocks at once wait some seconds for each other. The 5 seconds of
    // `rusqlite` can be too short on a slow Mac. A write that waits tries again each millisecond, for about
    // 60 s, thus a save starts as soon as the sync ends a write of a picture. The timeout of SQLite waits up to
    // 100 ms between two tries.
    db.busy_handler(Some(|tries: i32| {
        std::thread::sleep(Duration::from_millis(1));
        tries < 60_000
    }))?;
    // SQLite checks the `REFERENCES` rules only when this is on, and only for this connection.
    db.pragma_update(None, "foreign_keys", true)?;
    // An `INSERT OR REPLACE` that removes a row then runs the triggers of the removal, thus sync and the
    // search index see it.
    db.pragma_update(None, "recursive_triggers", true)?;
    // With the write-ahead log, a commit appends to one file and does not wait for readers,
    // thus the saves while the user types are short. A crash keeps each commit or none of it.
    // The mode stays in the file.
    // This pragma returns the new mode as a row.
    db.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    add_functions(&db)?;
    migrations::migrate(&mut db)?;
    sync::refresh(&mut db)?;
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

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(Box::new(error))
    }
}
