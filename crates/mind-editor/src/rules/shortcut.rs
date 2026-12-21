//! What: This file is responsible for the typed shortcuts at the start of a block, such as "#",
//! "-", and "[]" with a space after them.
//! Why: as in Notion, the user makes a heading, a list item, a to-do, a quote, a divider, or code
//! with the keyboard only. The Mac app and the iPhone app must know the same shortcuts.
//! How: `PREFIXES` is the one list of the shortcuts. When the user types a space and the text
//! before the caret is a prefix and that space, `after_space` gives the ops: they remove the
//! prefix and the space, and change the kind of the block. A divider holds no text, thus the
//! text after the caret goes into a new paragraph below the divider. `turn_into` makes these
//! ops, and the slash menu also uses it. The caller makes these ops their own undo group,
//! thus ⌘Z gives the typed text back.

use std::ops::Range;

use crate::{BlockId, BlockKind, Caret, Document, Op, table, tabs};

/// Each prefix, and the kind that it gives when a space comes after it.
const PREFIXES: [(&str, BlockKind); 11] = [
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
    ("```", BlockKind::Code { language: None }),
];

/// The ops of the shortcut that the space just before `caret` completes, and the caret after
/// them. `None` when the text before the caret is not a prefix and a space, or when the block
/// already has the kind of the prefix: then the text stays as the user typed it.
pub fn after_space(document: &Document, caret: Caret) -> Option<(Vec<Op>, Caret)> {
    let block = &document.blocks()[caret.block];
    let typed = block.text()[..caret.offset].strip_suffix(' ')?;
    let (_, kind) = PREFIXES.into_iter().find(|(prefix, _)| *prefix == typed)?;
    // A checked to-do keeps its check and a code block its language, thus they also stay.
    if kind.turn(block.kind()) == block.kind() {
        return None;
    }
    Some(turn_into(document, caret.block, 0..caret.offset, kind))
}

/// The ops that remove the typed text in the byte range `typed` of block `block`, such as a
/// prefix or "/head" from the slash menu, and give the block the kind `kind`. Also returns the
/// caret after them. A divider holds no text, thus the text after `typed` goes into a new
/// paragraph below the divider, and the caret goes there. When text comes before `typed`, it
/// stays in the block, and the divider is a new block after it. A to-do keeps its check. No
/// ops when the block already has the kind and no text is typed. A tabs block comes from
/// `tabs::make`, and `tabs::turn` makes the tabs of a tabs block that gets another kind
/// paragraphs. A table comes from `table::make`, and a part of a table never changes.
pub fn turn_into(
    document: &Document,
    block: usize,
    typed: Range<usize>,
    kind: BlockKind,
) -> (Vec<Op>, Caret) {
    if document.blocks()[block].kind().is_table() {
        return (Vec::new(), Caret::new(block, typed.start));
    }
    // A tabs block and a table have children of their own kinds, thus their own rules make them.
    if kind.active_tab().is_some() {
        return tabs::make(document, block, typed);
    }
    if kind.table().is_some() {
        return table::make(document, block, typed);
    }
    let data = &document.blocks()[block];
    let (id, at, depth) = (data.id(), typed.start, data.depth());
    let kind = kind.turn(data.kind());
    let mut ops = Vec::new();
    // A divider that becomes a divider stays as it is, with no new paragraph after it.
    if kind == data.kind() && typed.is_empty() {
        return (ops, Caret::new(block, at));
    }
    if !typed.is_empty() {
        ops.push(Op::DeleteText {
            block: id,
            at,
            text: data.text()[typed.clone()].to_owned(),
            spans: data.spans().slice(typed),
        });
    }
    let split = |block, at, kind| Op::SplitBlock {
        block,
        at,
        new: BlockId::new(),
        kind,
        depth,
    };
    if kind.has_text() || at == 0 {
        if kind != data.kind() {
            ops.push(tabs::turn(document, block, kind));
        }
        if kind.has_text() {
            return (ops, Caret::new(block, at));
        }
        // The split is the last op, thus a redo also puts the caret in the new paragraph.
        ops.push(split(id, 0, BlockKind::Paragraph));
        return (ops, Caret::new(block + 1, 0));
    }
    // The text before `typed` stays. The divider and the paragraph come after it.
    let divider = BlockId::new();
    ops.push(Op::SplitBlock {
        block: id,
        at,
        new: divider,
        kind: BlockKind::Divider,
        depth,
    });
    ops.push(split(divider, 0, BlockKind::Paragraph));
    (ops, Caret::new(block + 2, 0))
}
