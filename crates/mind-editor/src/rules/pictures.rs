//! What: This file is responsible for the place of a new picture on the page. A paste, a drop of a
//! file, and "Add an image" give a picture to a block.
//! Why: the Mac app and the iPhone app must put a picture at the same place. The app saves the
//! file first, and only then makes the block, thus a failed save makes no block.
//! How: `place` gives the ops. An empty picture block and an empty paragraph with no children
//! become the picture, with one `SetKinds`. After another block, the picture is a new block after
//! the block and its children, at the same depth, with one `InsertBlocks`. Thus ⌘Z takes back the
//! picture in one step. A picture for a part of a table goes after the table, thus the table stays
//! whole.

use crate::{Block, BlockId, BlockKind, Document, Op, Picture, table};

/// The ops that give `picture` to block `block`, or put it after the block, and the index of the
/// picture block after them.
pub fn place(document: &Document, block: usize, picture: Picture) -> (Vec<Op>, usize) {
    let block = table::table_of(document, block).unwrap_or(block);
    let data = &document.blocks()[block];
    let kind = BlockKind::Image(picture);
    let empty = match data.kind().picture() {
        Some(old) => old.asset.is_none(),
        None => {
            data.kind() == BlockKind::Paragraph
                && data.text().is_empty()
                && document.children_end(block) == block + 1
        }
    };
    if empty {
        let op = Op::SetKinds {
            block: data.id(),
            from: vec![data.kind()],
            to: vec![kind],
        };
        return (vec![op], block);
    }
    let end = document.children_end(block);
    let op = Op::InsertBlocks {
        after: Some(document.blocks()[end - 1].id()),
        blocks: vec![Block::new(BlockId::new(), String::new()).with_kind(kind, data.depth())],
    };
    (vec![op], end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssetId;

    /// The kinds of the blocks after `ops`.
    fn kinds_after(mut document: Document, ops: Vec<Op>) -> Vec<BlockKind> {
        for op in &ops {
            document.apply(op);
        }
        document.blocks().iter().map(Block::kind).collect()
    }

    #[test]
    fn a_picture_fills_an_empty_block_or_comes_after_the_block_and_its_children() {
        let picture = Picture::new(AssetId::new(), (200, 100));
        let image = BlockKind::Image(picture);
        let block = |text: &str, depth| {
            Block::new(BlockId::new(), text.to_owned()).with_kind(BlockKind::Paragraph, depth)
        };
        // An empty paragraph becomes the picture.
        let page = Document::new(vec![block("a", 0), block("", 0)]);
        let (ops, at) = place(&page, 1, picture);
        assert_eq!(at, 1);
        assert_eq!(kinds_after(page, ops), [BlockKind::Paragraph, image]);
        // A paragraph with text keeps it, and the picture comes after its child.
        let page = Document::new(vec![block("a", 0), block("child", 1), block("b", 0)]);
        let (ops, at) = place(&page, 0, picture);
        assert_eq!(at, 2);
        let para = BlockKind::Paragraph;
        assert_eq!(kinds_after(page, ops), [para, para, image, para]);
        // An empty paragraph with a child is not empty: the child stays under it.
        let page = Document::new(vec![block("", 0), block("child", 1)]);
        assert_eq!(place(&page, 0, picture).1, 2);
    }
}
