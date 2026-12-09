//! What: the edits of the editor: typed text, Enter, Backspace, cut, paste, and undo.
//! Why: each edit is a list of `Op` values that the shared `Note` does, saves, and keeps for
//! undo, and the view then moves its caret and measures the blocks that changed.
//! How: methods of `EditorView`. The text input of macOS calls `replace`.

use super::*;

impl EditorView {
    /// Replaces the text in `range` of the block of the caret with `new`, and puts the caret
    /// after it. `range` is in UTF-16, as macOS gives it; `None` is the marked text, or else
    /// the selection. With `mark`, `new` becomes the marked text, and `selected`, a UTF-16
    /// range in `new`, is the selection after the change.
    pub(super) fn replace(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        mark: bool,
        selected: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) {
        let Some(mut caret) = self.caret() else {
            return;
        };
        if range.is_none() && self.marked.is_none() {
            caret = self.delete_selection(cx).unwrap_or(caret);
        }
        let block = &self.note.read(cx).document().blocks()[caret.block];
        let (id, text) = (block.id(), block.text());
        let range = match range {
            Some(range) => {
                utf16::byte_offset(text, range.start)..utf16::byte_offset(text, range.end)
            }
            None => self.marked.clone().unwrap_or(caret.offset..caret.offset),
        };
        let old = text[range.clone()].to_owned();
        // A block has no line breaks. Enter makes a new block.
        let new: String = new.chars().filter(|c| !matches!(c, '\n' | '\r')).collect();
        let at = |offset| Caret::new(caret.block, range.start + offset);
        let selected = selected.map_or(new.len()..new.len(), |selected| {
            utf16::byte_offset(&new, selected.start)..utf16::byte_offset(&new, selected.end)
        });
        self.selection = Some(Selection {
            anchor: at(selected.start),
            head: at(selected.end),
        });
        self.marked = (mark && !new.is_empty()).then(|| range.start..range.start + new.len());
        self.upstream = false;
        let by = cx.entity_id();
        self.note.update(cx, |note, cx| {
            if !old.is_empty() {
                let at = range.start;
                note.edit(
                    Op::DeleteText {
                        block: id,
                        at,
                        text: old,
                    },
                    by,
                    cx,
                );
            }
            if !new.is_empty() {
                let at = range.start;
                note.edit(
                    Op::InsertText {
                        block: id,
                        at,
                        text: new,
                    },
                    by,
                    cx,
                );
            }
        });
        self.list.remeasure_items(caret.block + 1..caret.block + 2);
        cx.notify();
    }

    /// Does `op`, which this view made, and puts the caret at `caret`.
    pub(super) fn edit(&mut self, op: Op, caret: Caret, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        let block = self
            .note
            .update(cx, |note, cx| note.edit(op.clone(), by, cx));
        self.show_edit(&op, block);
        self.move_to(caret, false, false, cx);
    }

    /// Removes the selected text, and returns the caret at its place. `None` when the view has
    /// no caret.
    pub(super) fn delete_selection(&mut self, cx: &mut Context<Self>) -> Option<Caret> {
        let selection = self.selection?;
        let ops = selection.delete(self.note.read(cx).document());
        self.apply(ops, cx);
        let caret = selection.ordered().0;
        self.selection = Some(Selection::caret(caret));
        Some(caret)
    }

    /// Does `ops`, which this view made, in their order.
    pub(super) fn apply(&mut self, ops: Vec<Op>, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        for op in ops {
            let block = self
                .note
                .update(cx, |note, cx| note.edit(op.clone(), by, cx));
            self.show_edit(&op, block);
        }
    }

    /// Puts the selected text on the clipboard as plain text. With `cut`, it also removes the
    /// text.
    pub(super) fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.filter(|selection| !selection.is_empty()) else {
            return;
        };
        let text = selection.text(self.note.read(cx).document());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if cut && let Some(caret) = self.delete_selection(cx) {
            self.move_to(caret, false, false, cx);
        }
    }

    /// Replaces the selection with the text on the clipboard. Each line of the text after the
    /// first becomes a new paragraph.
    pub(super) fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let (Some(selection), Some(text)) = (
            self.selection,
            cx.read_from_clipboard().and_then(|item| item.text()),
        ) else {
            return;
        };
        let (ops, caret) = selection.paste(&text, self.note.read(cx).document());
        self.apply(ops, cx);
        self.move_to(caret, false, false, cx);
    }

    /// Undoes the last change to the note, or with `redo`, does the last undone change again.
    /// The caret goes to the place of the change. The title input has its own undo.
    pub(super) fn undo(&mut self, redo: bool, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        let done = self.note.update(cx, |note, cx| note.undo(redo, by, cx));
        for (op, block) in &done {
            self.show_edit(op, *block);
        }
        if let Some((op, block)) = done.last() {
            self.move_to(Caret::end_of(op, *block), false, false, cx);
        }
    }

    /// Changes the list for `op`, which changed block `block`: a block that changed gets a
    /// new height, and a split or a join adds or removes an item. Item 0 is the title, thus
    /// block `n` is item `n + 1`.
    pub(super) fn show_edit(&self, op: &Op, block: usize) {
        let item = block + 1;
        match op {
            Op::SplitBlock { .. } => self.list.splice(item + 1..item + 1, 1),
            Op::JoinBlocks { .. } => self.list.splice(item + 1..item + 2, 0),
            Op::InsertText { .. } | Op::DeleteText { .. } => {}
        }
        self.list.remeasure_items(item..item + 1);
    }

    /// Cuts the block at the caret into two blocks, and puts the caret at the start of the
    /// second, as Enter does.
    pub(super) fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(caret) = self.delete_selection(cx) else {
            return;
        };
        let block = self.note.read(cx).document().blocks()[caret.block].id();
        let op = Op::SplitBlock {
            block,
            at: caret.offset,
            new: BlockId::new(),
        };
        self.edit(op, Caret::new(caret.block + 1, 0), cx);
    }

    /// Removes the character before the caret. At the start of a block, it joins the block to
    /// the block before it. When text is selected, it removes that text.
    pub(super) fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self.selection else {
            return;
        };
        if !selection.is_empty() {
            let caret = self.delete_selection(cx).unwrap_or(selection.head);
            self.move_to(caret, false, false, cx);
            return;
        }
        let caret = selection.head;
        let document = self.note.read(cx).document();
        if caret.offset == 0 && caret.block > 0 {
            let first = &document.blocks()[caret.block - 1];
            // shortcut: Backspace after a divider does nothing, because a join would put the
            // text into a block that shows no text. Step 2.5 adds the op that removes it.
            if !first.kind().has_text() {
                return;
            }
            let op = Op::JoinBlocks {
                block: first.id(),
                at: first.text().len(),
                second: document.blocks()[caret.block].id(),
            };
            let caret = Caret::new(caret.block - 1, first.text().len());
            self.edit(op, caret, cx);
            return;
        }
        let start = caret.left(document);
        if start.block == caret.block && start.offset < caret.offset {
            let text = self.note.read(cx).document().blocks()[caret.block].text();
            let utf16 = |offset| utf16::utf16_offset(text, offset);
            let range = utf16(start.offset)..utf16(caret.offset);
            self.replace(Some(range), "", false, None, cx);
        }
    }
}
