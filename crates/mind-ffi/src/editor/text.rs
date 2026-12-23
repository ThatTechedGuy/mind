//! What: This file is responsible for the edits of the text of one block: typed text, Enter,
//! Backspace at the start, paste, the styles, and the slash menu.
//! Why: the text view of iOS changes its own text, also for autocorrect, dictation, and an input
//! method. The core must get the same change, and do the rules that the text view does not know.
//! How: after each change, Swift gives the whole text of the block and the caret to `typed`, which
//! finds the part that changed. A typed space can complete a shortcut, such as "# ". It is its own
//! undo group, thus Undo gives the typed text back. A typed "/" opens the slash menu, which shows
//! while the caret is after it. The rules are in `mind_editor`: `block_keys`, `shortcut`, `format`,
//! and `table`.

use std::{ops::Range, sync::Arc, time::Instant};

use boltffi::*;
use mind_editor::{
    BlockKind, Caret, Op, Selection, Spans, block_keys, format, format::Paint, link, shortcut,
    table, utf16,
};
use uuid::Uuid;

use super::{Change, Editor, KindChoice, State, TextColour, TextMark, TextStyle};
use crate::lock;

#[export]
impl Editor {
    /// The text view changed the text of block `block` to `text`, and its caret is at `caret`.
    pub fn typed(&self, block: Uuid, text: String, caret: u32) -> Change {
        self.change(|state| state.typed(block, &text, caret as usize))
    }

    /// Enter, with the text from `start` to `end` selected. In code, and in a cell of a table with
    /// `line_break`, it adds a line break.
    pub fn enter(&self, block: Uuid, start: u32, end: u32, line_break: bool) -> Change {
        self.change(|state| {
            let selection = state.selection(block, start, end)?;
            let caret = state.delete(selection)?;
            let in_cell = state.document.blocks()[caret.block].kind().is_cell();
            let keys = match line_break && in_cell {
                true => None,
                false => block_keys::enter(&state.document, caret),
            };
            match keys {
                Some(keys) => state.edit_to(keys),
                None => Some(state.insert(caret, "\n")),
            }
        })
    }

    /// Backspace at the start of block `block`.
    pub fn backspace(&self, block: Uuid) -> Change {
        self.change(|state| {
            let caret = Caret::new(state.index(block)?, 0);
            let keys = block_keys::backspace_at_start(&state.document, caret)?;
            state.edit_to(keys)
        })
    }

    /// Puts `text` in the place of the text from `start` to `end`. Each line of it becomes a
    /// paragraph, but text with tabs goes into the cells of a table.
    pub fn paste(&self, block: Uuid, start: u32, end: u32, text: String) -> Change {
        self.change(|state| {
            let selection = state.selection(block, start, end)?;
            if let Some((ops, after)) = table::paste(&state.document, selection, &text) {
                state.edit(ops);
                return Some(after.head);
            }
            let pasted = selection.paste(&text, &state.document)?;
            state.edit_to(pasted)
        })
    }

    /// Goes from cell `block` to the next cell of its table, or to the cell before it for `back`.
    /// After the last cell comes a new row.
    pub fn next_cell(&self, block: Uuid, back: bool) -> Change {
        self.change(|state| {
            let caret = Caret::new(state.index(block)?, 0);
            let keys = table::tab(&state.document, caret, back)?;
            state.edit_to(keys)
        })
    }

    /// Gives `mark` to the text from `start` to `end`, or removes it when all of the text has it.
    /// With no selection, it does the same to the text that the user types next.
    pub fn toggle_mark(&self, block: Uuid, start: u32, end: u32, mark: TextMark) -> Change {
        self.change(|state| {
            let selection = state.selection(block, start, end)?;
            let mark = mark.into();
            if selection.is_empty() {
                let typed = state.typed_style.as_ref();
                state.typed_style =
                    format::toggle_typed(&state.document, selection.head, typed, mark);
                return None;
            }
            state.edit(format::toggle_mark(&state.document, selection, mark));
            None
        })
    }

    /// Gives the text from `start` to `end` the text colour `colour`, or the fill `colour` for
    /// `highlight`.
    pub fn paint(
        &self,
        block: Uuid,
        start: u32,
        end: u32,
        colour: TextColour,
        highlight: bool,
    ) -> Change {
        self.change(|state| {
            let selection = state.selection(block, start, end)?;
            let paint = match highlight {
                true => Paint::Highlight(colour.into()),
                false => Paint::Text(colour.into()),
            };
            state.edit(format::paint(&state.document, selection, paint));
            None
        })
    }

    /// Gives the text from `start` to `end` a link to the address `typed`, or removes the link for
    /// an empty address. An address that no tap can open changes nothing.
    pub fn set_link(&self, block: Uuid, start: u32, end: u32, typed: String) -> Change {
        self.change(|state| {
            let selection = state.selection(block, start, end)?;
            let address = match typed.trim().is_empty() {
                true => None,
                false => Some(Arc::from(link::address(&typed)?)),
            };
            state.edit(format::set_link(&state.document, selection, address));
            None
        })
    }

    /// The style that all of the text from `start` to `end` has. With no selection, it is the style
    /// of the text that the user types next.
    pub fn style_at(&self, block: Uuid, start: u32, end: u32) -> Option<TextStyle> {
        let state = lock(&self.state);
        let selection = state.selection(block, start, end)?;
        if selection.is_empty() {
            let style = state.typed_style.clone();
            let style =
                style.unwrap_or_else(|| format::typed_style(&state.document, selection.head));
            return Some((&style).into());
        }
        let marks = format::active_marks(&state.document, selection)?;
        let link = format::link(&state.document, selection);
        Some(TextStyle {
            marks: marks.iter().map(TextMark::from).collect(),
            colour: TextColour::Default,
            highlight: TextColour::Default,
            link: link.as_deref().map(str::to_owned),
        })
    }

    /// The kinds of the slash menu for the caret at `caret` in block `block`: the ones that match
    /// the text after the "/". Empty when the menu is closed.
    pub fn slash_menu(&self, block: Uuid, caret: u32) -> Vec<KindChoice> {
        let state = lock(&self.state);
        let Some((index, typed)) = state.slash_text(block, caret) else {
            return Vec::new();
        };
        let query = &state.document.blocks()[index].text()[typed][1..];
        BlockKind::ALL
            .into_iter()
            .filter(|kind| kind.matches(query))
            .map(KindChoice::from)
            .collect()
    }

    /// Picks `kind` in the slash menu: the "/" and the text after it go, and the block gets the
    /// kind.
    pub fn pick_slash(&self, block: Uuid, caret: u32, kind: KindChoice) -> Change {
        self.change(|state| {
            let (index, typed) = state.slash_text(block, caret)?;
            state.slash = None;
            let turned = shortcut::turn_into(&state.document, index, typed, kind.into());
            state.edit_to(turned)
        })
    }

    /// Closes the slash menu, and keeps the typed text.
    pub fn close_slash(&self) {
        lock(&self.state).slash = None;
    }
}

/// Whether the app opens the address `address` of a link in the text.
#[export]
pub fn opens_link(address: &str) -> bool {
    link::opens(address)
}

impl State {
    /// Does the change of the text of block `id` to `text`. `caret` is in UTF-16.
    fn typed(&mut self, id: Uuid, text: &str, caret: usize) -> Option<Caret> {
        let index = self.index(id)?;
        let block = &self.document.blocks()[index];
        let kind = block.kind();
        let (old, new) = difference(block.text(), text, utf16::byte_offset(text, caret));
        let at = old.start;
        // Most blocks have no line breaks, thus the ones of a dictation go.
        let new = block_keys::typed_text(kind, new).into_owned();
        let style = self
            .typed_style
            .take()
            .unwrap_or_else(|| format::typed_style(&self.document, Caret::new(index, at)));
        let block = block.id();
        self.delete(Selection {
            anchor: Caret::new(index, old.start),
            head: Caret::new(index, old.end),
        });
        if !new.is_empty() {
            self.edit([Op::InsertText {
                block,
                at,
                spans: Spans::whole(new.len(), style),
                text: new.clone(),
            }]);
        }
        if new == "/" && !kind.is_code() && !kind.is_cell() {
            self.slash = Some((block, at));
        }
        if new != " " {
            return None;
        }
        let shortcut = shortcut::after_space(&self.document, Caret::new(index, at + 1))?;
        self.history.close(Instant::now());
        self.edit_to(shortcut)
    }

    /// Removes the text of `selection`, and returns the caret in its place. `None` when the rules
    /// keep the text.
    fn delete(&mut self, selection: Selection) -> Option<Caret> {
        self.edit(selection.delete(&self.document)?);
        Some(selection.ordered().0)
    }

    /// Puts `text` at `caret`, and returns the caret after it.
    fn insert(&mut self, caret: Caret, text: &str) -> Caret {
        self.edit([Op::InsertText {
            block: self.document.blocks()[caret.block].id(),
            at: caret.offset,
            text: text.to_owned(),
            spans: Spans::whole(text.len(), format::typed_style(&self.document, caret)),
        }]);
        Caret::new(caret.block, caret.offset + text.len())
    }

    /// The index of block `id`, and the bytes of the "/" and the text after it up to `caret`.
    /// `None` when the slash menu is closed, or the caret is not after the "/".
    fn slash_text(&self, id: Uuid, caret: u32) -> Option<(usize, Range<usize>)> {
        let (slash, start) = self.slash?;
        let index = self.index(id).filter(|_| slash.uuid() == id)?;
        let text = self.document.blocks()[index].text();
        let typed = start..utf16::byte_offset(text, caret as usize);
        let open = text.get(typed.clone())?.starts_with('/');
        open.then_some((index, typed))
    }
}

/// The bytes of `old` that changed, and the text of `new` in their place. The text after the caret
/// at byte `caret` of `new` did not change when `old` ends with it. This finds the exact place of a
/// letter that is typed next to the same letter, thus the letter gets the style of its place.
fn difference<'a>(old: &str, new: &'a str, caret: usize) -> (Range<usize>, &'a str) {
    let after = &new[caret..];
    let (old_end, new_end) = match old.ends_with(after) {
        true => (old.len() - after.len(), caret),
        false => (old.len(), new.len()),
    };
    let (old_part, new_part) = (&old[..old_end], &new[..new_end]);
    let same = |(a, b): &(char, char)| a == b;
    let length = |(letter, _): (char, char)| letter.len_utf8();
    let start: usize = old_part
        .chars()
        .zip(new_part.chars())
        .take_while(same)
        .map(length)
        .sum();
    let (old_part, new_part) = (&old_part[start..], &new_part[start..]);
    let end: usize = old_part
        .chars()
        .rev()
        .zip(new_part.chars().rev())
        .take_while(same)
        .map(length)
        .sum();
    (
        start..start + old_part.len() - end,
        &new_part[..new_part.len() - end],
    )
}
