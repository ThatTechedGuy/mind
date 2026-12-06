//! Test data for Mind: generators for a vault, a long page, a database, and fuzzer files.
//!
//! The generators write files and text, not core types, because `mind-core` uses this crate in
//! its tests. The same [`Seed`] gives the same bytes. Thus speed tests can compare runs.

mod assets;
mod block_markdown;
mod block_sequence;
pub mod database;
pub mod fuzz;
mod inline;
pub mod page;
mod random;
pub mod vault;
mod words;

pub use random::Seed;
