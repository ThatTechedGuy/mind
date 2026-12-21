//! What: This file is responsible for a block, one paragraph of a document. It also defines the id
//! of a block.
//! Why: a page is a list of blocks. Each one must have an id that does not change, thus a
//! change to one block saves one row, and a later sync can match the rows of two devices.
//! How: a block holds its id, one `String`, the styled ranges of the text, its kind, and its
//! depth. The page stays one flat
//! list: the depth is the level of the indent, and the blocks after a block that are deeper
//! are its children. The kind and the depth are small values, thus they need no allocation.
//! `kind` holds the list of the kinds, and `asset` the id of a file, such as a picture.

mod asset;
mod kind;

pub use asset::AssetId;
pub use kind::{Artifact, BlockKind, Picture, Table};

use uuid::Uuid;

use crate::Spans;

/// The id of a block. It does not change for the life of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(Uuid);

impl Default for BlockId {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockId {
    /// Makes the id of a new block.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    /// Makes a block id from the UUID that the database keeps.
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// The UUID of the block, for the database.
    pub fn uuid(self) -> Uuid {
        self.0
    }
}

/// One block of a document: a paragraph, a heading, a list item, and the other kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    id: BlockId,
    pub(crate) text: String,
    pub(crate) spans: Spans,
    pub(crate) kind: BlockKind,
    pub(crate) depth: u8,
}

impl Block {
    /// Makes a paragraph with this id and plain text, with no indent.
    pub fn new(id: BlockId, text: String) -> Self {
        Self {
            id,
            text,
            spans: Spans::default(),
            kind: BlockKind::Paragraph,
            depth: 0,
        }
    }

    /// The same block with this kind and this depth.
    pub fn with_kind(self, kind: BlockKind, depth: u8) -> Self {
        Self {
            kind,
            depth,
            ..self
        }
    }

    /// The same block with the styles `spans`. Each span must end at or before the end of the
    /// text, at a character boundary.
    pub fn with_spans(self, spans: Spans) -> Self {
        debug_assert!(
            spans
                .iter()
                .all(|span| self.text.get(span.range.clone()).is_some())
        );
        Self { spans, ..self }
    }

    /// The id of the block.
    pub fn id(&self) -> BlockId {
        self.id
    }

    /// The text of the block. Only the text of a code block has line breaks, and of a block
    /// that was a code block. A divider has no text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The styled ranges of the text.
    pub fn spans(&self) -> &Spans {
        &self.spans
    }

    /// The kind of the block.
    pub fn kind(&self) -> BlockKind {
        self.kind
    }

    /// The level of the indent: 0 at the left edge of the page. A block is a child of the
    /// nearest block before it with a smaller depth.
    pub fn depth(&self) -> u8 {
        self.depth
    }
}
