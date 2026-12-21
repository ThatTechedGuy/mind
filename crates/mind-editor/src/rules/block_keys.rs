//! What: This file is responsible for the rules of the keys that change blocks. These keys are
//! Enter, Backspace at the start of a block, and the text that a key types into a block.
//! Why: as in Notion, Enter ends a list and Backspace turns a block back into a paragraph. The
//! Mac app and the iPhone app must follow the same rules, thus they are here and not in a view.
//! How: each function reads the document and gives the ops and the caret after them. The view
//! does the ops as one undo group and moves the caret. The text edits inside a block, such as
//! the removal of one character, stay with the view, because they need the UTF-16 offsets and
//! the marked text of the input method.

use std::borrow::Cow;

use crate::{BlockId, BlockKind, Caret, Document, Op, fold, outline, table};

/// The ops of Enter at `caret`, and the caret after them. The caller removes the selected text
/// first. `None` in code, such as a code block or an artifact: there Enter types a line break.
///
/// After a list item, the new block is the next item at the same depth. Enter in an empty
/// nested item moves it one level back, and Enter in an empty item at the left edge makes it a
/// paragraph, thus the list ends. At the start of the text, the text keeps its kind, and the
/// empty block above it gets the kind of a new block. A checked to-do stays checked. In a
/// toggle after the start, `fold::enter` gives the place of the new block. In a cell of a
/// table, `table::enter` goes to the cell below.
pub fn enter(document: &Document, caret: Caret) -> Option<(Vec<Op>, Caret)> {
    let block = &document.blocks()[caret.block];
    let kind = block.kind();
    if kind.is_code() {
        return None;
    }
    if kind == BlockKind::TableCell {
        return table::enter(document, caret);
    }
    if kind.is_list_item() && block.text().is_empty() {
        // At the left edge, or in a tab where the item cannot move back, it becomes a paragraph.
        let mut ops = outdent(document, caret.block);
        if ops.is_empty() {
            ops.push(paragraph(document, caret.block));
        }
        return Some((ops, caret));
    }
    if let Some(toggle) = fold::enter(document, caret) {
        return Some(toggle);
    }
    let at_start = caret.offset == 0 && !block.text().is_empty();
    let mut ops = vec![Op::SplitBlock {
        block: block.id(),
        at: caret.offset,
        new: BlockId::new(),
        kind: if at_start { kind } else { kind.after_enter() },
        depth: block.depth(),
    }];
    if at_start && kind.after_enter() != kind {
        ops.push(Op::SetKinds {
            block: block.id(),
            from: vec![kind],
            to: vec![kind.after_enter()],
        });
    }
    Some((ops, Caret::new(caret.block + 1, 0)))
}

/// The ops of Backspace at `caret`, at the start of a block, and the caret after them. `None`
/// when the caret is not at the start of a block, or at the start of the first paragraph at
/// the left edge: then Backspace removes the character before the caret, if one is there.
///
/// A block that is not a paragraph becomes a paragraph. A nested paragraph moves one level
/// back. A divider before the block goes. Else the block joins the block before it, when that
/// block shows. At the start of a cell of a table, nothing changes, because the cell must stay
/// a cell.
pub fn backspace_at_start(document: &Document, caret: Caret) -> Option<(Vec<Op>, Caret)> {
    if caret.offset != 0 {
        return None;
    }
    let blocks = document.blocks();
    let block = &blocks[caret.block];
    if block.kind() == BlockKind::TableCell {
        return Some((Vec::new(), caret));
    }
    if block.kind() != BlockKind::Paragraph {
        return Some((vec![paragraph(document, caret.block)], caret));
    }
    // A join or the removal of a divider before a nested block would put its children two
    // levels below the block before them, thus it moves one level back first. In a tab, the
    // rules do not let a block move back, thus it joins.
    if block.depth() > 0 {
        let ops = outdent(document, caret.block);
        if !ops.is_empty() {
            return Some((ops, caret));
        }
    }
    let before = caret.block.checked_sub(1)?;
    // The block before does not show, such as the tab of the first block of a tab: nothing
    // changes.
    if document.shown_block(before) != before {
        return Some((Vec::new(), caret));
    }
    let first = &blocks[before];
    // A join would put the text into a block that shows no text. The divider goes, and the
    // caret stays at the start of its block.
    if !first.kind().has_text() {
        let op = Op::RemoveBlocks {
            after: caret.block.checked_sub(2).map(|i| blocks[i].id()),
            blocks: vec![first.clone()],
        };
        return Some((vec![op], Caret::new(caret.block - 1, 0)));
    }
    let op = Op::JoinBlocks {
        block: first.id(),
        at: first.text().len(),
        second: block.id(),
        kind: block.kind(),
        depth: block.depth(),
    };
    Some((vec![op], Caret::new(caret.block - 1, first.text().len())))
}

/// The text that `typed` puts into a block of kind `kind`. Only code and a cell of a table keep
/// line breaks, as "\n": in a cell, ⇧Enter types one. In the other blocks, Enter makes a new
/// block, thus a pasted line break goes.
pub fn typed_text(kind: BlockKind, typed: &str) -> Cow<'_, str> {
    match kind.is_code() || kind == BlockKind::TableCell {
        true => match typed.contains("\r\n") {
            true => Cow::Owned(typed.replace("\r\n", "\n")),
            false => Cow::Borrowed(typed),
        },
        false if typed.contains(['\n', '\r']) => Cow::Owned(
            typed
                .chars()
                .filter(|c| !matches!(c, '\n' | '\r'))
                .collect(),
        ),
        false => Cow::Borrowed(typed),
    }
}

/// The op that makes block `index` a paragraph.
fn paragraph(document: &Document, index: usize) -> Op {
    let block = &document.blocks()[index];
    Op::SetKinds {
        block: block.id(),
        from: vec![block.kind()],
        to: vec![BlockKind::Paragraph],
    }
}

/// The op that moves block `index` and its children one level back, when the rules let it.
fn outdent(document: &Document, index: usize) -> Vec<Op> {
    outline::indent(document, outline::with_children(document, index), -1)
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::typed_text;
    use crate::BlockKind;

    #[test]
    fn only_code_and_cells_keep_line_breaks() {
        let code = BlockKind::Code { language: None };
        assert_eq!(typed_text(code, "a\r\nb\nc"), "a\nb\nc");
        assert_eq!(typed_text(BlockKind::TableCell, "\n"), "\n");
        assert_eq!(typed_text(BlockKind::Paragraph, "a\r\nb\rc\n"), "abc");
        assert_eq!(typed_text(BlockKind::Paragraph, "plain"), "plain");
    }
}
