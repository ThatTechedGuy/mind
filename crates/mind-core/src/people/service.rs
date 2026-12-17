//! What: This file is responsible for the people service. The service gives the profile of the user
//! and the list of people who made pages. It holds the SQL of each call.
//! Why: the user sets the name that Mind shows for them, and the search filters the pages by
//! the person who made them.
//! How: as in the pages service, each method sends one job to the database thread and returns
//! a future at once.

use rusqlite::Connection;

use crate::{Database, Person, PersonId, Result};

/// The people API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct PeopleService {
    db: Database,
}

impl PeopleService {
    /// Makes the service of the people in `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Returns the person who uses this Mac. Its name is empty until `set_my_name` gives one.
    pub fn me(&self) -> impl Future<Output = Result<Person>> + use<> {
        self.db.call(|db: &mut Connection| {
            let person = db
                .prepare_cached("SELECT id, name FROM person WHERE me = 1")?
                .query_row([], |row| {
                    Ok(Person {
                        id: PersonId(row.get(0)?),
                        name: row.get(1)?,
                    })
                })?;
            Ok(person)
        })
    }

    /// Gives the person who uses this Mac a new name. All their pages show it at once.
    pub fn set_my_name(&self, name: &str) -> impl Future<Output = Result<()>> + use<> {
        let name = name.to_owned();
        self.db.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE person SET name = ?1 WHERE me = 1")?
                .execute([name])?;
            Ok(())
        })
    }
}
