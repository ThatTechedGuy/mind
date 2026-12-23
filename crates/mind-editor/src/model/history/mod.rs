//! What: This file is responsible for the undo history of a document. It keeps the groups of ops.
//! ⌘Z undoes a group and ⇧⌘Z does it again.
//! Why: one user action, such as a paste over a selection, is many ops, and ⌘Z must undo all
//! of them. Fast typing is many actions, and ⌘Z must undo the typed text as one, as in TextEdit.
//! How: the note gives each op that it does to `push`. When the action ends, `close` makes its
//! ops one group. A typing action in one block within `TYPING_GAP` of the typing before it goes
//! into the same group. Each op has an exact inverse, thus an undo does the inverses of a group
//! in the opposite order. A new action removes the groups that an undo took back.
//!
//! A rename of a page changes the text of the links to it, and the user must not have to undo it.
//! Its group is above the groups of the user, and an undo or a redo takes it back first, because
//! the ops of the user fit only the text from before it. `rules::page_links::undo` then does the
//! rename again on the new text.

use std::time::{Duration, Instant};

use uuid::Uuid;

use crate::{BlockId, Op};

/// The longest pause in fast typing. Typing after a longer pause starts a new group.
const TYPING_GAP: Duration = Duration::from_secs(1);

/// A new title of a page, which the links to the page get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    /// The page.
    pub page: Uuid,
    /// The old title.
    pub from: String,
    /// The new title.
    pub to: String,
}

/// One group of ops that one undo removes.
#[derive(Debug)]
struct Group {
    /// The ops, in the order that they were done.
    ops: Vec<Op>,
    /// When the group only typed text in one block: the block, and the time of the last
    /// typing. Typing in the same block soon after goes into this group.
    typing: Option<(BlockId, Instant)>,
    /// The rename that made the ops, or `None` for an action of the user.
    rename: Option<Rename>,
}

/// A group that undo took back.
#[derive(Debug)]
struct Undone {
    ops: Vec<Op>,
    /// The number of renames at the end of the groups now that came after the ops, or that were
    /// taken back before them. A redo takes them back first.
    renames: usize,
}

/// The undo history of a document.
#[derive(Debug, Default)]
pub struct History {
    /// The groups that undo can remove, the last at the end.
    done: Vec<Group>,
    /// The groups that undo removed, which redo can do again, the last undo at the end.
    undone: Vec<Undone>,
    /// The ops of the action that did not end yet.
    open: Vec<Op>,
    /// The renames that the last undo or redo took back, in their order, until the caller does them
    /// again.
    floating: Vec<Rename>,
}

impl History {
    /// Adds `op`, which the document did, to the current action. Returns true when it starts
    /// the action: then the caller must `close` it when the action ends.
    pub fn push(&mut self, op: Op) -> bool {
        self.undone.clear();
        let starts = self.open.is_empty();
        add(&mut self.open, op);
        starts
    }

    /// Ends the current action at `now`, and makes its ops a group, or adds them to the last
    /// group when both only typed in the same block with no long pause.
    pub fn close(&mut self, now: Instant) {
        if self.open.is_empty() {
            return;
        }
        let ops = std::mem::take(&mut self.open);
        let typing = typing_block(&ops).map(|block| (block, now));
        if let (Some((block, _)), Some(last)) = (typing, self.done.last_mut())
            && let Some((last_block, at)) = last.typing
            && last_block == block
            && now.saturating_duration_since(at) < TYPING_GAP
        {
            for op in ops {
                add(&mut last.ops, op);
            }
            last.typing = typing;
            return;
        }
        self.done.push(Group {
            ops,
            typing,
            rename: None,
        });
    }

    /// Ends the current action at `now`, and also the fast typing. Thus the next action is a group
    /// of its own, also when it only puts text in the same block, such as a link to a page.
    pub fn end_typing(&mut self, now: Instant) {
        self.close(now);
        if let Some(last) = self.done.last_mut() {
            last.typing = None;
        }
    }

    /// Adds `ops`, which `rename` made in the document. Undo does not take them back alone.
    pub fn push_rename(&mut self, rename: Rename, ops: Vec<Op>) {
        self.close_for_undo();
        for undone in &mut self.undone {
            undone.renames += 1;
        }
        self.put_floating(rename, ops);
    }

    /// Takes back the last action of the user, and returns the ops that undo it, in their order.
    /// `None` when no action is left. The renames after the action are also taken back:
    /// `take_floating` gives them.
    pub(crate) fn undo(&mut self) -> Option<Vec<Op>> {
        self.close_for_undo();
        let last = self.done.iter().rposition(|group| group.rename.is_none())?;
        let renames = self.done.len() - last - 1;
        let mut inverse = self.take_renames(renames);
        let group = self.done.pop()?;
        inverse.extend(group.ops.iter().rev().map(Op::inverse));
        self.undone.push(Undone {
            ops: group.ops,
            renames,
        });
        Some(inverse)
    }

    /// Does the last undone action again, and returns its ops, in their order. `None` when no undo
    /// is left to take back. As with `undo`, `take_floating` gives the renames to do again.
    pub(crate) fn redo(&mut self) -> Option<Vec<Op>> {
        self.close_for_undo();
        let Undone { ops, renames } = self.undone.pop()?;
        let mut all = self.take_renames(renames);
        all.extend(ops.iter().cloned());
        // Typing after a redo starts a new group.
        self.done.push(Group {
            ops,
            typing: None,
            rename: None,
        });
        Some(all)
    }

    /// Takes back the last `count` groups, which are renames, and returns the ops that undo them.
    fn take_renames(&mut self, count: usize) -> Vec<Op> {
        let groups = self.done.split_off(self.done.len() - count);
        let undo = groups.iter().rev();
        let undo = undo.flat_map(|group| group.ops.iter().rev().map(Op::inverse));
        let undo = undo.collect();
        self.floating = groups
            .into_iter()
            .filter_map(|group| group.rename)
            .collect();
        undo
    }

    /// The renames that the last undo or redo took back, in their order. The caller must do each
    /// one again, and give it back to `put_floating`.
    pub(crate) fn take_floating(&mut self) -> Vec<Rename> {
        std::mem::take(&mut self.floating)
    }

    /// Adds `ops`, which `rename` made again after an undo or a redo.
    pub(crate) fn put_floating(&mut self, rename: Rename, ops: Vec<Op>) {
        self.done.push(Group {
            ops,
            typing: None,
            rename: Some(rename),
        });
    }

    /// Makes an action that did not end a group of its own, thus undo and redo see it.
    fn close_for_undo(&mut self) {
        if !self.open.is_empty() {
            let ops = std::mem::take(&mut self.open);
            self.done.push(Group {
                ops,
                typing: None,
                rename: None,
            });
        }
    }
}

/// Adds `op` to `ops`. Text typed right after the text of the last op, or removed right before
/// it, joins that op, thus fast typing keeps one op, not one for each character. The joined
/// op has the same exact inverse.
fn add(ops: &mut Vec<Op>, op: Op) {
    match (ops.last_mut(), op) {
        (
            Some(Op::InsertText {
                block,
                at,
                text,
                spans,
            }),
            Op::InsertText {
                block: new_block,
                at: new_at,
                text: new,
                spans: new_spans,
            },
        ) if *block == new_block && new_at == *at + text.len() => {
            spans.append(text.len(), &new_spans, new.len());
            text.push_str(&new);
        }
        (
            Some(Op::DeleteText {
                block,
                at,
                text,
                spans,
            }),
            Op::DeleteText {
                block: new_block,
                at: new_at,
                text: new,
                spans: mut new_spans,
            },
        ) if *block == new_block && new_at + new.len() == *at => {
            new_spans.append(new.len(), spans, text.len());
            *spans = new_spans;
            text.insert_str(0, &new);
            *at = new_at;
        }
        (_, op) => ops.push(op),
    }
}

/// The block of `ops` when they only put text into one block or remove text from it.
fn typing_block(ops: &[Op]) -> Option<BlockId> {
    let block = ops.first()?.block();
    ops.iter()
        .all(|op| {
            matches!(op, Op::InsertText { .. } | Op::DeleteText { .. }) && op.block() == block
        })
        .then_some(block)
}

#[cfg(test)]
mod tests;
