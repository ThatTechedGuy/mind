//! What: the typed shortcuts at the start of a block, such as "#", "-", and "[]" with a space
//! after them.
//! Why: as in Notion, the user makes a heading, a list item, a to-do, a quote, or a divider
//! with the keyboard only. The Mac app and the iPhone app must know the same shortcuts.
//! How: `PREFIXES` is the one list of the shortcuts. When the user types a space and the text
//! before the caret is a prefix and that space, `after_space` gives the ops: they remove the
//! prefix and the space, and change the kind of the block. A divider holds no text, thus the
//! text after the caret goes into a new paragraph below the divider. The caller makes these
//! ops their own undo group, thus ⌘Z gives the typed prefix back.

use crate::{BlockId, BlockKind, Caret, Document, Op};

/// Each prefix, and the kind that it gives when a space comes after it.
const PREFIXES: [(&str, BlockKind); 10] = [
    ("#", BlockKind::Heading1),
    ("##", BlockKind::Heading2),
    ("###", BlockKind::Heading3),
    ("####", BlockKind::Heading4),
    ("-", BlockKind::BulletItem),
    ("1.", BlockKind::NumberedItem),
    ("[]", BlockKind::Todo { checked: false }),
    (">", BlockKind::Quote),
    ("--", BlockKind::Divider),
    ("__", BlockKind::Divider),
];

/// The ops of the shortcut that the space just before `caret` completes, and the caret after
/// them. `None` when the text before the caret is not a prefix and a space, or when the block
/// already has the kind of the prefix: then the text stays as the user typed it.
pub fn after_space(document: &Document, caret: Caret) -> Option<(Vec<Op>, Caret)> {
    let block = &document.blocks()[caret.block];
    let typed = block.text()[..caret.offset].strip_suffix(' ')?;
    let (_, kind) = PREFIXES.into_iter().find(|(prefix, _)| *prefix == typed)?;
    if kind == block.kind() {
        return None;
    }
    let id = block.id();
    let mut ops = vec![
        Op::DeleteText {
            block: id,
            at: 0,
            text: block.text()[..caret.offset].to_owned(),
        },
        Op::SetKinds {
            block: id,
            from: vec![block.kind()],
            to: vec![kind],
        },
    ];
    if kind.has_text() {
        return Some((ops, Caret::new(caret.block, 0)));
    }
    // The split is the last op, thus a redo also puts the caret in the new paragraph.
    ops.push(Op::SplitBlock {
        block: id,
        at: 0,
        new: BlockId::new(),
        kind: BlockKind::Paragraph,
        depth: block.depth(),
    });
    Some((ops, Caret::new(caret.block + 1, 0)))
}
