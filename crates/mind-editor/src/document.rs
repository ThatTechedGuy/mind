//! What: a document: the blocks of one page, in their order on the page.
//! Why: the views draw a page and the database saves it as one list of blocks.
//! How: a `Vec` of blocks. A view draws only the blocks on the screen, thus a long document
//! costs only its memory. Each change is an `Op`, which `apply` does.

use crate::{Block, BlockId, Op};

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

    /// The index of the block with this id, when the document has it.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|block| block.id() == id)
    }

    /// Does `op`, and returns the index of the block that it changed.
    ///
    /// # Panics
    ///
    /// When the document does not have the block of the op, or the offset of the op is not at a
    /// character boundary of the text, or the block after a joined block is not `second`. The editor makes each op from this document, thus a
    /// panic is an error in the editor.
    pub fn apply(&mut self, op: &Op) -> usize {
        let index = self
            .index_of(op.block())
            .expect("the document has the block of the op");
        let text = &mut self.blocks[index].text;
        match op {
            Op::InsertText { at, text: new, .. } => text.insert_str(*at, new),
            Op::DeleteText { at, text: old, .. } => {
                debug_assert_eq!(&text[*at..*at + old.len()], old);
                text.replace_range(*at..*at + old.len(), "");
            }
            Op::SplitBlock { at, new, .. } => {
                let rest = text.split_off(*at);
                self.blocks.insert(index + 1, Block::new(*new, rest));
            }
            Op::JoinBlocks { second: id, .. } => {
                let second = self.blocks.remove(index + 1);
                debug_assert_eq!(second.id(), *id);
                self.blocks[index].text.push_str(second.text());
            }
        }
        index
    }
}
