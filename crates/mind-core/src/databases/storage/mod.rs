//! What: This file is responsible for the SQL of the databases. It groups the load, the save, and the
//! copy of a database.
//! Why: the service stays short, and each file has one job.
//! How: `load` reads the content of a database. `save` writes the `Change`s, `values` turns a value
//! into a value of SQLite and back, and `copy` copies the fields and the rows of a database, and the
//! values of a row. The functions get the connection, and the service has the transaction.

mod copy;
mod load;
mod save;
mod values;

pub(crate) use copy::copy_fields;
pub(super) use load::{check, load};
pub(super) use save::{save_with_titles, values_fit, write};
pub(crate) use values::from_sql;
