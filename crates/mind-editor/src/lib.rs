//! What: the text model of a page: its blocks and their text.
//! Why: the Mac app, and later the iPhone app, show and change the same model. It does no I/O
//! and has no UI code, thus the compiler keeps the disk and the screen out of it.
//! How: a `Document` is a list of blocks. The database makes a document from its rows, and a
//! view draws it. Each edit is an `Op`, and a `Caret` is the place where the next edit goes.

mod block;
mod caret;
mod document;
mod op;
pub mod utf16;

pub use block::{Block, BlockId};
pub use caret::Caret;
pub use document::Document;
pub use op::Op;
