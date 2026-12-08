//! What: the repository of the people: the SQL of `PeopleService`, one method for each query.
//! Why: the SQL of the people stays in this file, out of the service and out of the public API.
//! How: each method sends one job to the database thread, as in the repository of the pages.

use rusqlite::Connection;

use crate::{Database, Person, PersonId, Result};

/// The SQL of the people. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub(crate) struct PeopleRepository {
    pub(super) db: Database,
}

impl PeopleRepository {
    /// Returns the person who uses this Mac.
    pub(crate) fn me(&self) -> impl Future<Output = Result<Person>> + use<> {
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

    /// Gives the person who uses this Mac a new name.
    pub(crate) fn set_my_name(&self, name: String) -> impl Future<Output = Result<()>> + use<> {
        self.db.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE person SET name = ?1 WHERE me = 1")?
                .execute([name])?;
            Ok(())
        })
    }

    /// Returns all the people, in the order of their names.
    pub(crate) fn list(&self) -> impl Future<Output = Result<Vec<Person>>> + use<> {
        self.db.call(|db: &mut Connection| {
            let people = db
                .prepare_cached("SELECT id, name FROM person ORDER BY name COLLATE NOCASE")?
                .query_map([], |row| {
                    Ok(Person {
                        id: PersonId(row.get(0)?),
                        name: row.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(people)
        })
    }
}
