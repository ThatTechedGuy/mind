//! The contract of `mind-core`: the types of a page, and the signatures of each core module.
//!
//! A trait in this module gives the functions of one core module. The module implements the
//! trait, and each caller asks for the trait. Thus a task can build its module before the other
//! modules are complete. Only the merge thread changes these files.

pub mod agent_changes;
pub mod agent_permissions;
pub mod authors;
pub mod blocks;
pub mod code_colours;
pub mod content_colours;
pub mod databases;
pub mod file_watch;
pub mod git_history;
pub mod index_database;
pub mod inlines;
pub mod local_database_error;
pub mod markdown_shortcuts;
pub mod operations;
pub mod page_editing;
pub mod page_links;
pub mod page_markdown;
pub mod page_merge;
pub mod page_properties;
pub mod page_sources;
pub mod pages;
pub mod paths;
pub mod sort_direction;
pub mod state_database;
pub mod sync_log;
pub mod sync_store;
pub mod table_editing;
pub mod tables;
pub mod timestamp;
pub mod vault_file_error;
pub mod vault_index;
pub mod vault_tree;
pub mod vault_writes;
