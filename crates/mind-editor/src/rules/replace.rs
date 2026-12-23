//! What: This file is responsible for the ops that turn the text of a page into another text, such as
//! an old version of the page.
//! Why: an open note must get the old text as a change that each view follows and that ⌘Z takes back.
//! A view, a caret, and the undo history all know only ops.
//! How: the blocks that are equal at the start and at the end of the two texts stay, thus a view keeps
//! its place there. The blocks between them go, and the new ones come. An old version has the block ids
//! of the page, thus the old blocks must go first. When no block stays, an empty block holds the page
//! open in between, because a caret needs a block.

use crate::{Block, BlockId, Document, Op};

/// The ops that turn `document` into `new`. No ops when they are equal.
pub fn replace(document: &Document, new: &Document) -> Vec<Op> {
    let (old, new) = (document.blocks(), new.blocks());
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let most = old.len().min(new.len()) - start;
    let ends = old.iter().rev().zip(new.iter().rev()).take(most);
    let end = ends.take_while(|(a, b)| a == b).count();
    let (gone, come) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    let after = start.checked_sub(1).map(|index| old[index].id());

    let mut ops = Vec::new();
    if !gone.is_empty() {
        ops.push(Op::RemoveBlocks {
            after,
            blocks: gone.to_vec(),
        });
    }
    if !come.is_empty() {
        ops.push(Op::InsertBlocks {
            after,
            blocks: come.to_vec(),
        });
    }
    if let (0, [.., last_old], [.., last_new]) = (start + end, gone, come) {
        let hold = vec![Block::new(BlockId::new(), String::new())];
        ops.insert(
            0,
            Op::InsertBlocks {
                after: Some(last_old.id()),
                blocks: hold.clone(),
            },
        );
        ops.push(Op::RemoveBlocks {
            after: Some(last_new.id()),
            blocks: hold,
        });
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::replace;
    use crate::{Block, BlockId, BlockKind, Caret, Document};

    /// 3,000 pairs of small texts at random. The two texts share some block ids, in other orders and with
    /// other texts. The ops give exactly the new text, their inverses give the old one back, the page
    /// always has a block, and a caret stays in the text.
    #[test]
    fn the_ops_give_the_new_text_and_undo_gives_the_old_one() {
        let mut seed = 9_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        let ids: Vec<BlockId> = (0..6).map(|_| BlockId::new()).collect();
        let mut held = 0;
        for _ in 0..3_000 {
            let mut text = || {
                let mut left = ids.clone();
                let blocks = (0..1 + below(ids.len())).map(|_| {
                    let id = left.remove(below(left.len()));
                    Block::new(id, ["", "a", "b"][below(3)].to_owned())
                        .with_kind(BlockKind::BulletItem, below(2) as u8)
                });
                Document::new(blocks.collect())
            };
            let (old, new) = (text(), text());
            let ops = replace(&old, &new);
            held += usize::from(ops.len() == 4);
            let mut document = old.clone();
            let mut caret = Caret::new(old.blocks().len() - 1, 0);
            for op in &ops {
                let block = document.apply(op);
                assert!(!document.blocks().is_empty());
                caret = caret.after(op, block, &document);
                assert!(caret.block < document.blocks().len());
            }
            assert_eq!(document.blocks(), new.blocks());
            for op in ops.iter().rev() {
                document.apply(&op.inverse());
            }
            assert_eq!(document.blocks(), old.blocks());
            assert_eq!(ops.is_empty(), old.blocks() == new.blocks());
        }
        assert!(
            held > 100,
            "the test must reach the texts with no equal end"
        );
    }
}
