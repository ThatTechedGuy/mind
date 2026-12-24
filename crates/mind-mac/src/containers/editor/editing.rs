//! What: This file is responsible for the edits of the editor. They are typed text and its
//! shortcuts, Enter, Backspace, a click on a checkbox, cut, paste, and undo.
//! Why: each edit is a list of `Op` values that the shared `Note` does, saves, and keeps for
//! undo, and the view then moves its caret and measures the blocks that changed. The blocks of
//! the text ops next to each other are measured in one call, before the next frame.
//! How: methods of `EditorView`. The text input of macOS calls `replace`. A typed space can
//! complete a shortcut, such as "# ", and `mind_editor::shortcut` gives its ops. The rules of
//! Enter and of Backspace at the start of a block, such as the end of a list, are in
//! `mind_editor::block_keys`, thus the iPhone app gets the same rules.

use std::collections::HashSet;

use mind_editor::Block;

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
        // A selection that the rules do not let go, such as over two cells of a table, keeps
        // the typed text out.
        if range.is_none() && self.marked.is_none() {
            let Some(after) = self.delete_selection(cx) else {
                return;
            };
            caret = after;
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
        let new = block_keys::typed_text(kind, new).into_owned();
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
        let item = self.shown.borrow().item(caret.block);
        self.list.remeasure_items(item..item + 1);
        if !mark {
            // The name of a page after "[[" can have a "/".
            let slash = slash && self.link_menu.is_none();
            self.typed_in_slash(slash, caret.block, range.start, cx);
            self.typed_in_link(cx);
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
    /// no caret, or when the rules keep the text, such as over two cells of a table.
    pub(super) fn delete_selection(&mut self, cx: &mut Context<Self>) -> Option<Caret> {
        let selection = self.selection?;
        let ops = selection.delete(self.note.read(cx).document())?;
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
    /// text. A range of cells goes as text with tabs.
    pub(super) fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        if self.copy_cells(cut, cx) {
            return;
        }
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
    /// first becomes a new paragraph. A picture on the clipboard becomes a picture block. Text
    /// with tabs, or any text on a range of cells, goes into the cells of a table.
    pub(super) fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if self.paste_picture(cx) {
            return;
        }
        let (Some(selection), Some(text)) = (
            self.selection,
            cx.read_from_clipboard().and_then(|item| item.text()),
        ) else {
            return;
        };
        if self.paste_cells(&text, cx) {
            return;
        }
        let Some((ops, caret)) = selection.paste(&text, self.note.read(cx).document()) else {
            return;
        };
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

    /// Follows a change of the note. The event comes after the change, thus the view that made it
    /// already changed its own list. The other views change their lists, and keep their carets and
    /// the text that an input method still composes at their places in the text.
    pub(super) fn note_edited(&mut self, edit: &Edited, cx: &mut Context<Self>) {
        self.find_edited();
        if edit.by == cx.entity_id() {
            return;
        }
        // The indexes of the selected blocks can be wrong after the change.
        self.block_selection = None;
        self.show_edit(&edit.op, edit.block, cx);
        let document = self.note.read(cx).document();
        self.follow(|selection| selection.after(&edit.op, edit.block, document));
        cx.notify();
    }

    /// Moves the selection, and the text that an input method still composes, with `after`.
    fn follow(&mut self, after: impl Fn(Selection) -> Selection) {
        let marked = self.marked.take().zip(self.caret());
        self.marked = marked.and_then(|(marked, caret)| {
            let moved = after(Selection {
                anchor: Caret::new(caret.block, marked.start),
                head: Caret::new(caret.block, marked.end),
            });
            let same_block = moved.anchor.block == moved.head.block;
            same_block.then_some(moved.anchor.offset..moved.head.offset)
        });
        self.selection = self.selection.map(after);
    }

    /// Follows a change of another program, which can have many ops. The rows change one time for all of
    /// them.
    pub(super) fn note_merged(&mut self, change: &Merged, cx: &mut Context<Self>) {
        let Merged { before, ops } = change;
        self.find_edited();
        self.block_selection = None;
        self.format_bar.forget();
        self.measure_typed();
        let mut changed: HashSet<BlockId> = ops.iter().map(Op::block).collect();
        for op in ops {
            if let Op::RemoveBlocks { blocks, .. } = op {
                self.forget_removed(blocks);
            } else if let Op::InsertBlocks { blocks, .. } = op {
                changed.extend(blocks.iter().map(Block::id));
            }
        }
        let document = self.note.read(cx).document();
        let is_changed = |block: &Block| changed.contains(&block.id());
        let first = document.blocks().iter().position(is_changed);
        let last = document.blocks().iter().rposition(is_changed);
        let mut shown = self.shown.borrow_mut();
        shown.update(document, &self.list);
        if let (Some(first), Some(last)) = (first, last) {
            // A cell shows in the row of its table.
            let rows = shown.item(first)..shown.item(last) + 1;
            self.list.remeasure_items(rows);
        }
        self.list.remeasure_items(shown.len()..shown.len() + 1);
        drop(shown);
        self.numbers.take();
        self.follow(|selection| selection.after_turn(before, ops, document));
        cx.notify();
    }

    /// Forgets what the view keeps of `blocks`, which went.
    fn forget_removed(&mut self, blocks: &[Block]) {
        self.forget_blocks(blocks.iter().map(Block::id));
        // A removed table forgets its side scroll.
        for table in blocks.iter().filter(|block| block.kind().table().is_some()) {
            self.table_scroll.remove(&table.id());
        }
    }

    /// Changes the list for `op`, which changed block `block`: a block that changed gets a
    /// new height, and the rows that come or go, such as after a split or a click on a toggle,
    /// add or remove items. `rows` gives the item of a block. An op that is not typing can
    /// change the numbers of a list, thus the view counts them again at the next frame.
    pub(super) fn show_edit(&mut self, op: &Op, block: usize, cx: &App) {
        self.format_bar.forget();
        // Typed text changes no row: only its block can get a new height. The item joins the
        // items of the text ops just before it when it is next to them, as the cells of a paste
        // and of its undo are.
        if let Op::InsertText { .. } | Op::DeleteText { .. } = op {
            let item = self.shown.borrow().item(block);
            let items = match self.typed_items.take() {
                Some(items) if items.start <= item + 1 && item <= items.end => {
                    items.start.min(item)..items.end.max(item + 1)
                }
                other => {
                    if let Some(items) = other {
                        self.list.remeasure_items(items);
                    }
                    item..item + 1
                }
            };
            self.typed_items.set(Some(items));
            return;
        }
        // The rows can change, thus the items of the typed text are measured first.
        self.measure_typed();
        let document = self.note.read(cx).document();
        let mut shown = self.shown.borrow_mut();
        shown.update(document, &self.list);
        // The blocks whose rows can get a new height. The block before blocks that come or go
        // can become the last row, or stop being it, and the last row has more space below it.
        let changed = match op {
            Op::SplitBlock { .. } => block..block + 2,
            Op::JoinBlocks { second, .. } => {
                self.forget_blocks([*second].into_iter());
                block..block + 1
            }
            // A new kind can have a new height, such as a heading. Bold text is wider, thus it
            // can wrap on more lines.
            // New widths of a table can wrap the text of each row on more or fewer lines.
            Op::SetKinds { to, .. } if to.len() == 1 && to[0].table().is_some() => {
                block..document.children_end(block)
            }
            Op::SetKinds { to, .. } => block..block + to.len(),
            Op::SetStyles { to, .. } => block..block + to.len(),
            // A deeper block is narrower, thus its text can wrap on more lines.
            Op::Indent { count, .. } => block..block + count,
            Op::InsertBlocks { blocks, .. } => block.saturating_sub(1)..block + blocks.len(),
            Op::RemoveBlocks { blocks, .. } => {
                drop(shown);
                self.forget_removed(blocks);
                shown = self.shown.borrow_mut();
                block.saturating_sub(1)..block
            }
            // The blocks from the old place to the new place change places.
            Op::MoveBlocks { from, count, .. } => {
                let old = document.index_before_move(*from, block, *count);
                old.min(block)..old.max(block) + count
            }
            // Each row of the table gets a new height, because its cells changed.
            Op::InsertColumn { .. } | Op::MoveColumn { .. } => block..document.children_end(block),
            Op::RemoveColumn { cells, .. } => {
                self.forget_blocks(cells.iter().map(|cell| cell.id()));
                block..document.children_end(block)
            }
            // The rows of the table change places, thus each of them can get a new height.
            Op::ReorderChildren { .. } => block..document.children_end(block),
            Op::InsertText { .. } | Op::DeleteText { .. } => unreachable!("typing returned above"),
        };
        self.list.remeasure_items(shown.items(changed));
        let last = shown.len();
        self.list.remeasure_items(last..last + 1);
        self.numbers.take();
    }

    /// Tells the list to measure again the items whose text changed, in one call.
    pub(super) fn measure_typed(&self) {
        if let Some(items) = self.typed_items.take() {
            self.list.remeasure_items(items);
        }
    }

    /// Enter: the rules are in `mind_editor::block_keys::enter`. In a code block, and with
    /// Shift in a cell of a table, it adds a line break.
    pub(super) fn enter(&mut self, action: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(caret) = self.delete_selection(cx) else {
            return;
        };
        let document = self.note.read(cx).document();
        let in_cell = document.blocks()[caret.block].kind().is_cell();
        let keys = match action.shift && in_cell {
            true => None,
            false => block_keys::enter(document, caret),
        };
        match keys {
            Some((ops, after)) => self.apply_keys(ops, caret, after, cx),
            None => self.replace(None, "\n", false, None, cx),
        }
    }

    /// Backspace: removes or clears a range of cells, or removes the selected text, or else the character
    /// before the caret. At the
    /// start of a block, the rules are in `mind_editor::block_keys::backspace_at_start`.
    pub(super) fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self.selection else {
            return;
        };
        if self.delete_cells(cx) {
            return;
        }
        if !selection.is_empty() {
            if let Some(caret) = self.delete_selection(cx) {
                self.move_to(caret, false, false, cx);
            }
            return;
        }
        let caret = selection.head;
        let document = self.note.read(cx).document();
        if let Some((ops, after)) = block_keys::backspace_at_start(document, caret) {
            self.apply_keys(ops, caret, after, cx);
            return;
        }
        let start = caret.left(document);
        if start.block == caret.block && start.offset < caret.offset {
            let text = document.blocks()[caret.block].text();
            let utf16 = |offset| utf16::utf16_offset(text, offset);
            let range = utf16(start.offset)..utf16(caret.offset);
            self.replace(Some(range), "", false, None, cx);
        }
    }

    /// Does the ops of a key, from `block_keys`, and moves the caret from `caret` to `after`.
    /// A caret that stays keeps the style for the next typed text.
    pub(super) fn apply_keys(
        &mut self,
        ops: Vec<Op>,
        caret: Caret,
        after: Caret,
        cx: &mut Context<Self>,
    ) {
        self.apply(ops, cx);
        if after == caret {
            cx.notify();
        } else {
            self.move_to(after, false, false, cx);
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
        | Op::RemoveBlocks { .. }
        | Op::InsertColumn { .. }
        | Op::RemoveColumn { .. }
        | Op::MoveColumn { .. }
        | Op::ReorderChildren { .. } => return None,
    };
    Some(block..block + count)
}
