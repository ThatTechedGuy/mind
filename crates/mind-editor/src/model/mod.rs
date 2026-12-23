//! What: This file is responsible for the model of a page. The model has the blocks, their text
//! and styles, the edits, and the undo history.
//! Why: all the other parts of the crate read or change this data, thus it is the lowest layer.
//! It uses no other folder of the crate, except `code` for the language of a code block.
//! How: `block` and `style` hold the data of one block. `document` holds the blocks of a page,
//! `op` holds one edit, and `history` holds the groups of edits for undo. A document applies
//! ops and an op names blocks, thus the two are in one layer.

mod block;
mod document;
mod history;
mod op;
mod style;

pub use block::{Artifact, AssetId, Block, BlockId, BlockKind, Picture, Table};
pub use document::Document;
pub use history::{History, Rename};
pub use op::Op;
pub use style::{Colour, InlineStyle, Mark, Marks, Span, Spans, link};
