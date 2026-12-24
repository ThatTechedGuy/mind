//! What: This file is responsible for the text model of a page. The model has the blocks and their
//! text.
//! Why: the Mac app, and later the iPhone app, show and change the same model. It does no I/O
//! and has no UI code, thus the compiler keeps the disk and the screen out of it.
//! How: the folders are layers, and a higher layer uses only the layers below it. `rules` holds
//! what a key or a command does, such as Enter, "# ", and ⌘B. `cursor` holds the places in the
//! text: the `Caret`, a `Selection`, and a `BlockSelection`. `model` holds the data: a `Document`
//! is a flat list of blocks, each with a kind and a depth, each edit is an `Op`, and a `History`
//! keeps the edits for undo. `code` holds the languages of a code block and the colours of its
//! text. The paths of the public API do not show the folders.

pub mod code;
mod cursor;
mod model;
mod rules;

pub use cursor::{BlockSelection, Caret, Selection, utf16};
pub use model::{
    Artifact, AssetId, Block, BlockId, BlockKind, Colour, Document, History, InlineStyle, Mark,
    Marks, Op, Picture, Rename, Span, Spans, Table, link,
};
pub use rules::{
    artifact, block_keys, find, fold, format, merge::common, merge::merge, merge::texts_meet,
    merge::try_merge, merge::turn, outline, page_links, pictures, replace::replace, shortcut,
    table, tabs,
};
