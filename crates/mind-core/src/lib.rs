//! All logic of Mind: the vault, the editor model, the index, sync, and the agent tools.

#![forbid(unsafe_code)]

pub mod contract;
pub mod find;
pub mod git;
pub mod highlight;
pub mod index;
pub mod merge;
pub mod ops;
pub mod props;
pub mod vault;
#[cfg(not(target_os = "ios"))]
pub mod watch;
