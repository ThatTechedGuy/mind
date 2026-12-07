//! What: the text model of a page: its blocks and their text.
//! Why: the Mac app, and later the iPhone app, show and change the same model. It does no I/O
//! and has no UI code, thus the compiler keeps the disk and the screen out of it.
//! How: a `Document` is a list of blocks. The store makes a document from the database, and a
//! view draws it.

mod document;

pub use document::{Block, BlockId, Document};
