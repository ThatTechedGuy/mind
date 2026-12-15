//! What: the edits of the editor: typed text and its shortcuts, Enter, Backspace, a click on
//! a checkbox, cut, paste, and undo.
//! Why: each edit is a list of `Op` values that the shared `Note` does, saves, and keeps for
//! undo, and the view then moves its caret and measures the blocks that changed.
//! How: methods of `EditorView`. The text input of macOS calls `replace`. A typed space can
//! complete a shortcut, such as "# ", and `mind_editor::shortcut` gives its ops. As in Notion,
//! Enter in a list item makes the next item. Enter in an empty nested item moves it one level
//! back. Enter in an empty item at the left edge, or Backspace at the start of a block that is
//! not a paragraph, makes it a paragraph. Backspace at the start of a nested paragraph moves it
//! one level back. Backspace at the start of a block after a divider removes the divider.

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
        let document = self.note.read(cx).document();
        let block = &document.blocks()[caret.block];
        let (id, text, spans, kind) = (block.id(), block.text(), block.spans(), block.kind());
        let range = match range {
            Some(range) => {
                utf16::byte_offset(text, range.start)..utf16::byte_offset(text, range.end)
            }
            None => self.marked.clone().unwrap_or(caret.offset..caret.offset),
        };
        let old = text[range.clone()].to_owned();
        let old_spans = spans.slice(range.clone());
        // A style key with no selection sets the style of the next typed text. Text that an
        // input method still composes keeps it for the text that ends the composition.
        let style = match mark {
            true => self.typed_style.clone(),
            false => self.typed_style.take(),
        }
        .unwrap_or_else(|| {
            mind_editor::format::typed_style(document, Caret::new(caret.block, range.start))
        });
        // Only code has line breaks. In the other blocks, Enter makes a new block.
        let new: String = match kind {
            BlockKind::Code { .. } => new.replace("\r\n", "\n"),
            _ => new.chars().filter(|c| !matches!(c, '\n' | '\r')).collect(),
        };
        // Only a typed space completes a shortcut, not text that an input method composes.
        let space = !mark && new == " ";
        let slash = new == "/";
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
                        spans: old_spans,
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
                        spans: Spans::whole(new.len(), style),
                        text: new,
                    },
                    by,
                    cx,
                );
            }
        });
        self.list.remeasure_items(caret.block + 1..caret.block + 2);
        if !mark {
            self.typed_in_slash(slash, caret.block, range.start, cx);
        }
        cx.notify();
        if space {
            self.typed_shortcut(cx);
        }
    }

    /// Does the shortcut that the space before the caret completes, such as "# " for a
    /// heading. It is its own undo group, thus ⌘Z takes back the shortcut, and the typed text
    /// comes back.
    fn typed_shortcut(&mut self, cx: &mut Context<Self>) {
        let Some(caret) = self.caret() else {
            return;
        };
        let document = self.note.read(cx).document();
        let Some((ops, caret)) = shortcut::after_space(document, caret) else {
            return;
        };
        self.note.update(cx, |note, cx| note.end_action(cx));
        self.apply(ops, cx);
        self.move_to(caret, false, false, cx);
    }

    /// Gives block `block` the kind `kind`. The caret stays.
    pub(super) fn set_kind(&mut self, block: usize, kind: BlockKind, cx: &mut Context<Self>) {
        let old = &self.note.read(cx).document().blocks()[block];
        let op = Op::SetKinds {
            block: old.id(),
            from: vec![old.kind()],
            to: vec![kind],
        };
        self.apply(vec![op], cx);
        cx.notify();
    }

    /// Checks the to-do `block`, or takes its check away, as a click on its checkbox does.
    pub(super) fn toggle_check(&mut self, block: usize, cx: &mut Context<Self>) {
        let kind = self.note.read(cx).document().blocks()[block].kind();
        if let BlockKind::Todo { checked } = kind {
            let checked = !checked;
            self.set_kind(block, BlockKind::Todo { checked }, cx);
        }
    }

    /// Does `op`, which this view made, and puts the caret at `caret`.
    pub(super) fn edit(&mut self, op: Op, caret: Caret, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        let block = self
            .note
            .update(cx, |note, cx| note.edit(op.clone(), by, cx));
        self.show_edit(&op, block, cx);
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
            self.show_edit(&op, block, cx);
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
            self.show_edit(op, *block, cx);
        }
        // While blocks are selected, the blocks that the undo changed stay selected, as in
        // Notion, thus the next action changes them again.
        if self.block_selection.is_some()
            && let Some(blocks) = done
                .iter()
                .filter_map(|(op, block)| whole_blocks(op, *block))
                .reduce(|a, b| a.start.min(b.start)..a.end.max(b.end))
        {
            self.select_blocks(
                BlockSelection {
                    anchor: blocks.start,
                    head: blocks.end - 1,
                },
                cx,
            );
            return;
        }
        if let Some((op, block)) = done.last() {
            let caret = Caret::end_of(op, *block, self.note.read(cx).document());
            self.move_to(caret, false, false, cx);
        }
    }

    /// Changes the list for `op`, which changed block `block`: a block that changed gets a
    /// new height, and a split, a join, and whole blocks that come or go add or remove items.
    /// Item 0 is the title, thus block `n` is item `n + 1`. An op that is not typing can
    /// change the numbers of a list, thus the view counts them again at the next frame.
    pub(super) fn show_edit(&self, op: &Op, block: usize, cx: &App) {
        self.format_bar.forget();
        let item = block + 1;
        match op {
            Op::SplitBlock { .. } => self.list.splice(item + 1..item + 1, 1),
            Op::JoinBlocks { second, .. } => {
                self.list.splice(item + 1..item + 2, 0);
                self.forget_blocks([*second].into_iter());
            }
            // A new kind can have a new height, such as a heading.
            Op::SetKinds { to, .. } => self.list.remeasure_items(item..item + to.len()),
            // Bold text is wider, thus it can wrap on more lines.
            Op::SetStyles { to, .. } => self.list.remeasure_items(item..item + to.len()),
            // A deeper block is narrower, thus its text can wrap on more lines.
            Op::Indent { count, .. } => self.list.remeasure_items(item..item + count),
            // The block before them can become the last block, or stop being it, and the last
            // block has more space below it.
            Op::InsertBlocks { blocks, .. } => {
                self.list.splice(item..item, blocks.len());
                self.list.remeasure_items(item - 1..item);
            }
            Op::RemoveBlocks { blocks, .. } => {
                self.list.splice(item..item + blocks.len(), 0);
                self.list.remeasure_items(item - 1..item);
                self.forget_blocks(blocks.iter().map(|block| block.id()));
            }
            // The blocks from the old place to the new place change places, and the number of
            // items stays. The last block can change, and it has more space below it.
            Op::MoveBlocks { from, count, .. } => {
                let document = self.note.read(cx).document();
                let old = document.index_before_move(*from, block, *count) + 1;
                self.list
                    .remeasure_items(old.min(item)..old.max(item) + count);
            }
            Op::InsertText { .. } | Op::DeleteText { .. } => {}
        }
        self.list.remeasure_items(item..item + 1);
        // Text does not change the numbers of a list. Each other op can.
        if !matches!(op, Op::InsertText { .. } | Op::DeleteText { .. }) {
            self.numbers.take();
        }
    }

    /// Cuts the block at the caret into two blocks, and puts the caret at the start of the
    /// second, as Enter does. In a code block, it adds a line break. After a list item, the new block is the next item at the same
    /// depth. As in Notion, Enter in an empty nested item moves it one level back, and Enter
    /// in an empty item at the left edge makes it a paragraph, thus the list ends.
    pub(super) fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(caret) = self.delete_selection(cx) else {
            return;
        };
        let block = &self.note.read(cx).document().blocks()[caret.block];
        let kind = block.kind();
        // Code keeps its lines in one block.
        if matches!(kind, BlockKind::Code { .. }) {
            self.replace(None, "\n", false, None, cx);
            return;
        }
        if kind.is_list_item() && block.text().is_empty() {
            match block.depth() {
                0 => self.set_kind(caret.block, BlockKind::Paragraph, cx),
                _ => self.indent(-1, cx),
            }
            return;
        }
        // At the start of the text, the text keeps its kind, and the empty block above it
        // gets the kind of a new block, as in Notion. A checked to-do stays checked.
        let at_start = caret.offset == 0 && !block.text().is_empty();
        let split = Op::SplitBlock {
            block: block.id(),
            at: caret.offset,
            new: BlockId::new(),
            kind: if at_start { kind } else { kind.after_enter() },
            depth: block.depth(),
        };
        let mut ops = vec![split];
        if at_start && kind.after_enter() != kind {
            ops.push(Op::SetKinds {
                block: block.id(),
                from: vec![kind],
                to: vec![kind.after_enter()],
            });
        }
        self.apply(ops, cx);
        self.move_to(Caret::new(caret.block + 1, 0), false, false, cx);
    }

    /// Removes the character before the caret. At the start of a block that is not a
    /// paragraph, it makes the block a paragraph, as in Notion. At the start of a nested
    /// paragraph, it moves the paragraph one level back. At the start of a paragraph at the left
    /// edge, it joins the paragraph to the block before it. When text is selected, it removes
    /// that text.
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
        let block = &document.blocks()[caret.block];
        if caret.offset == 0 && block.kind() != BlockKind::Paragraph {
            self.set_kind(caret.block, BlockKind::Paragraph, cx);
            return;
        }
        // As in Notion, a nested block moves one level back first. A join or the removal of a
        // divider before it would put its children two levels below the block before them.
        if caret.offset == 0 && block.depth() > 0 {
            self.indent(-1, cx);
            return;
        }
        if caret.offset == 0 && caret.block > 0 {
            let first = &document.blocks()[caret.block - 1];
            // A join would put the text into a block that shows no text. As in Notion, the
            // divider goes, and the caret stays at the start of its block.
            if !first.kind().has_text() {
                let op = Op::RemoveBlocks {
                    after: caret
                        .block
                        .checked_sub(2)
                        .map(|i| document.blocks()[i].id()),
                    blocks: vec![first.clone()],
                };
                self.edit(op, Caret::new(caret.block - 1, 0), cx);
                return;
            }
            let op = Op::JoinBlocks {
                block: first.id(),
                at: first.text().len(),
                second: block.id(),
                kind: block.kind(),
                depth: block.depth(),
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

/// The whole blocks that `op` changed at index `block`, after the op: the blocks that a change
/// of kinds, an indent, a move, or an insert changed. `None` for the other ops.
fn whole_blocks(op: &Op, block: usize) -> Option<Range<usize>> {
    let count = match op {
        Op::SetKinds { to, .. } => to.len(),
        Op::Indent { count, .. } | Op::MoveBlocks { count, .. } => *count,
        Op::InsertBlocks { blocks, .. } => blocks.len(),
        Op::InsertText { .. }
        | Op::DeleteText { .. }
        | Op::SplitBlock { .. }
        | Op::JoinBlocks { .. }
        | Op::SetStyles { .. }
        | Op::RemoveBlocks { .. } => return None,
    };
    Some(block..block + count)
}
