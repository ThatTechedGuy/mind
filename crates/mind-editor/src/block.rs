//! What: a block, one paragraph of a document, and the id of a block.
//! Why: a page is a list of paragraphs. Each one must have an id that does not change, thus a
//! change to one paragraph saves one row, and a later sync can match the rows of two devices.
//! How: a block holds its id and one `String`.

use uuid::Uuid;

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

/// One paragraph of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    id: BlockId,
    pub(crate) text: String,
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
