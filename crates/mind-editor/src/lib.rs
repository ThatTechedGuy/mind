//! What: This file is responsible for the text model of a page. The model has the blocks and their
//! text.
//! Why: the Mac app, and later the iPhone app, show and change the same model. It does no I/O
//! and has no UI code, thus the compiler keeps the disk and the screen out of it.
//! How: a `Document` is a flat list of blocks, each with a kind and a depth. The database
//! makes a document from its rows, and a view draws it. Each edit is an `Op`, a `Caret` is the
//! place where the next edit goes, a `Selection` is the text that the next edit replaces, and
//! a `History` keeps the edits for undo. `shortcut` reads the typed shortcuts, such as "# ",
//! and `outline` holds the rules of the depth. `block_keys` holds the rules of
//! Enter and Backspace. A `BlockSelection` is a range of whole blocks.
//! `style` holds the styles of the text, such as bold, as ranges next to the plain text, and
//! `format` holds the commands that change them.
//! `code` holds the languages of a code block and the colours of its text.

mod block;
pub mod block_keys;
mod block_selection;
mod caret;
pub mod code;
mod document;
pub mod format;
mod history;
mod op;
pub mod outline;
mod selection;
pub mod shortcut;
mod style;
pub mod utf16;

pub use block::{Block, BlockId, BlockKind};
pub use block_selection::BlockSelection;
pub use caret::Caret;
pub use document::Document;
pub use history::History;
pub use op::Op;
pub use selection::Selection;
pub use style::{Colour, InlineStyle, Mark, Marks, Span, Spans, link};
