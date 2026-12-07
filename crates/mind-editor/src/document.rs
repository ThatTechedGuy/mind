//! What: a document, its blocks, and the id of a block.
//! Why: a page is a list of paragraphs. Each one must have an id that does not change, thus a
//! change to one paragraph saves one row, and a later sync can match the rows of two devices.
//! How: a `Vec` of blocks, and each block holds one `String`. A view draws only the blocks on
//! the screen, thus a long document costs only its memory.

use uuid::Uuid;

/// The id of a block. It does not change for the life of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(Uuid);

impl BlockId {
    /// Makes a block id from the UUID that the store keeps.
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

/// One paragraph of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    id: BlockId,
    text: String,
}

impl Block {
    /// Makes a block with this id and text.
    pub fn new(id: BlockId, text: String) -> Self {
        Self { id, text }
    }

    /// The id of the block.
    pub fn id(&self) -> BlockId {
        self.id
    }

    /// The text of the block. It has no line breaks.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The blocks of one page, in their order on the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    blocks: Vec<Block>,
}

impl Document {
    /// Makes a document from its blocks, in their order on the page.
    pub fn new(blocks: Vec<Block>) -> Self {
        Self { blocks }
    }

    /// The blocks, in their order on the page.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }
}
