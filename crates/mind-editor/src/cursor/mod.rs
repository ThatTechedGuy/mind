//! What: This file is responsible for the places in the text of a document. A place is the
//! caret, a selection of text, or a selection of whole blocks.
//! Why: the keys, the mouse, and the commands start at a place in the text. The Mac app and the
//! iPhone app must move and select in the same way.
//! How: `caret` holds the place where typed text goes, `selection` the text between two places,
//! and `block_selection` a range of whole blocks. `utf16` changes the offsets that the text input
//! of macOS uses. These types use only the `model`.

mod block_selection;
mod caret;
mod selection;
pub mod utf16;

pub use block_selection::BlockSelection;
pub use caret::Caret;
pub use selection::Selection;
