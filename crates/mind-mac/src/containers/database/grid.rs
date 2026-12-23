//! What: This file is responsible for the selected cells of a table view, and for the keys on them. A board
//! has the same keys for its cards, and `board` moves between them. The
//! arrows move the selection, ⇧ with an arrow makes it larger, ⌘C, ⌘X, and ⌘V copy and paste the
//! values, Backspace clears them, and ⌘Z takes the last change back.
//! Why: the user works in a table with the keys of a spreadsheet, with no mouse.
//! How: the grid has the key context of the text inputs, thus it gets the same keys. The selection
//! keeps the row and the field of its two ends, thus it stays on the same cells after a sort. A frame
//! finds their places one time in `selected`. `mind-core` reads and writes the text of the cells, with a
//! tab between two cells, thus a copy goes into a spreadsheet and back. A key that comes from an input
//! in a cell stays in that input: see `while_focused`.

use std::ops::RangeInclusive;

use super::*;
use gpui_kit::{
    ClipboardItem, Div, KeyDownEvent, PromptLevel, ScrollStrategy, Stateful,
    base::{
        actions::{SelectDown, SelectLeft, SelectRight, SelectUp},
        input::{
            Backspace, Copy, Cut, Delete, Enter, Escape, IndentInline, MoveDown, MoveLeft,
            MoveRight, MoveUp, OutdentInline, Paste, Redo, SelectAll, Undo,
        },
    },
    point, px,
};

/// The key context of the GPUI Kit text inputs. With it, the grid gets the same editing keys.
pub(super) const INPUT_CONTEXT: &str = "Input";

/// The places of the selected cells in the lines and the columns that show.
pub(super) struct SelectedCells {
    /// The lines from the first to the last one. Some can be the header of a group.
    pub(super) lines: RangeInclusive<usize>,
    /// The columns from the first to the last one.
    pub(super) columns: RangeInclusive<usize>,
    /// The line and the column of the cell with the keys.
    pub(super) active: (usize, usize),
}

impl DatabaseView {
    /// The places of the selected cells among `fields`, the fields that show. `None` when no cell is
    /// selected, or when the view does not show one of the two ends now.
    pub(super) fn selected(&self, fields: &[Field]) -> Option<SelectedCells> {
        let (anchor, head) = self.selection?;
        let place = |(row, field): CellId| {
            let line = self.lines.iter().position(|line| *line == Line::Row(row))?;
            let column = fields.iter().position(|shown| shown.id == field)?;
            Some((line, column))
        };
        let (anchor, head) = (place(anchor)?, place(head)?);
        Some(SelectedCells {
            lines: anchor.0.min(head.0)..=anchor.0.max(head.0),
            columns: anchor.1.min(head.1)..=anchor.1.max(head.1),
            active: head,
        })
    }

    /// The rows in `lines`, in their order.
    fn rows_in(&self, lines: RangeInclusive<usize>) -> Vec<PageId> {
        self.lines[lines]
            .iter()
            .filter_map(|line| match line {
                Line::Row(row) => Some(*row),
                Line::Group(_) | Line::Add | Line::NoMatch => None,
            })
            .collect()
    }

    /// The rows with a selected cell, in their order.
    pub(super) fn selected_rows(&self, cx: &App) -> Vec<PageId> {
        self.selected(&self.fields(cx))
            .map_or_else(Vec::new, |cells| self.rows_in(cells.lines))
    }

    /// Selects `cell`. With `extend`, the selection goes from its first cell to `cell`.
    pub(super) fn select(
        &mut self,
        cell: CellId,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let anchor = match self.selection {
            Some((anchor, _)) if extend => anchor,
            _ => cell,
        };
        self.selection = Some((anchor, cell));
        window.focus(&self.focus, cx);
        self.reveal(cx);
        cx.notify();
    }

    /// Moves the cell with the keys by `lines` rows and `columns` columns. At an edge of the table, it
    /// stays. With no selected cell, the first cell gets the keys.
    pub(super) fn step(
        &mut self,
        (lines, columns): (isize, isize),
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The rows are at the end of the view, thus in a low window the keys show all of them.
        self.page_scroll.scroll_to_bottom();
        if self.is_board(cx) {
            return self.step_card((lines, columns), extend, window, cx);
        }
        let fields = self.fields(cx);
        let rows = |line: &Line| match line {
            Line::Row(row) => Some(*row),
            Line::Group(_) | Line::Add | Line::NoMatch => None,
        };
        let cell = match self.selected(&fields) {
            Some(SelectedCells {
                active: (line, column),
                ..
            }) => {
                // The headers of the groups are lines also, and the keys go past them.
                let row = match lines {
                    0 => None,
                    1.. => self.lines[line + 1..].iter().find_map(rows),
                    _ => self.lines[..line].iter().rev().find_map(rows),
                };
                let row = row.or_else(|| rows(&self.lines[line]));
                let column = column.saturating_add_signed(columns).min(fields.len() - 1);
                row.map(|row| (row, fields[column].id))
            }
            None => self
                .lines
                .iter()
                .find_map(rows)
                .zip(fields.first().map(|field| field.id)),
        };
        if let Some(cell) = cell {
            self.select(cell, extend, window, cx);
        }
    }

    /// Scrolls the cell with the keys onto the screen: up or down by its line, and to the side by its
    /// column. A column that is wider than the room shows its left part.
    pub(super) fn reveal(&self, cx: &App) {
        if self.is_board(cx) {
            return self.reveal_card(cx);
        }
        let columns = self.columns(cx);
        let fields: Vec<Field> = columns.iter().map(|(field, _)| field.clone()).collect();
        let Some((line, column)) = self.selected(&fields).map(|cells| cells.active) else {
            return;
        };
        self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        let theme = Theme::global(cx);
        let width = |columns: &[(Field, gpui_kit::Rems)]| {
            columns
                .iter()
                .fold(px(0.), |sum, (_, width)| sum + theme.to_px(*width))
        };
        self.reveal_side(width(&columns[..column]), width(&columns[..=column]));
    }

    /// Scrolls the columns to the side until the part from `left` to `right` is on the screen.
    pub(super) fn reveal_side(&self, left: Pixels, right: Pixels) {
        let old = -self.side_scroll.offset().x;
        let room = self.side_scroll.bounds().size.width;
        let new = old.max(right - room).min(left);
        if new != old {
            self.side_scroll.set_offset(point(-new, px(0.)));
        }
    }

    /// Selects all the cells of the view.
    fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.is_board(cx) {
            return;
        }
        let fields = self.fields(cx);
        let rows: Vec<PageId> = self
            .groups
            .iter()
            .flat_map(|group| &group.rows)
            .copied()
            .collect();
        if let (Some(first), Some(last)) = (rows.first(), rows.last())
            && let (Some(left), Some(right)) = (fields.first(), fields.last())
        {
            self.selection = Some(((*first, left.id), (*last, right.id)));
            cx.notify();
        }
    }

    /// Puts the values of the selected cells on the clipboard as text. With `cut`, it also clears them.
    fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let fields = self.fields(cx);
        let Some(cells) = self.selected(&fields) else {
            return;
        };
        let rows = self.rows_in(cells.lines);
        let text = self.database.read(cx).content().copy(
            self.library.read(cx).tree(),
            &rows,
            &fields[cells.columns],
        );
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if cut {
            self.clear(cx);
        }
    }

    /// Clears the selected cells, in one step that Undo takes back.
    fn clear(&mut self, cx: &mut Context<Self>) {
        let fields = self.fields(cx);
        let Some(cells) = self.selected(&fields) else {
            return;
        };
        let (rows, fields) = (self.rows_in(cells.lines), &fields[cells.columns]);
        let size = (rows.len(), fields.len());
        // An empty text clears each type of value.
        let empty = self.database.read(cx).content().paste(
            self.library.read(cx).tree(),
            (&rows, fields),
            size,
            "",
        );
        self.database.update(cx, |database, cx| {
            database.change(empty.changes, empty.titles, cx);
        });
    }

    /// Puts the text of the clipboard into the cells from the first selected one, and selects the cells
    /// that it covers. Tells the user when some text does not fit the type of its cell.
    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let fields = self.fields(cx);
        let Some(cells) = self.selected(&fields) else {
            return;
        };
        let (line, column) = (*cells.lines.start(), *cells.columns.start());
        let rows = self.rows_in(line..=self.lines.len() - 1);
        let size = (self.rows_in(cells.lines).len(), cells.columns.count());
        let paste = self.database.read(cx).content().paste(
            self.library.read(cx).tree(),
            (&rows, &fields[column..]),
            size,
            &text,
        );
        let (height, width) = paste.size;
        self.database.update(cx, |database, cx| {
            database.change(paste.changes, paste.titles, cx);
        });
        if height > 0 && width > 0 {
            let first = (rows[0], fields[column].id);
            let last = (rows[height - 1], fields[column + width - 1].id);
            self.selection = Some((first, last));
            cx.notify();
        }
        if paste.misfits > 0 {
            let cells = match paste.misfits {
                1 => "1 cell keeps its value".to_owned(),
                count => format!("{count} cells keep their values"),
            };
            tell(
                &cells,
                "The text on the clipboard does not fit the type of the field.",
                window,
                cx,
            );
        }
    }

    /// Takes the last change to the database back, or with `redo`, does it again.
    fn undo(&mut self, redo: bool, cx: &mut Context<Self>) {
        self.database
            .update(cx, |database, cx| database.undo(redo, cx));
    }

    /// Adds the keys of the cells to `grid`, the element of the table.
    pub(super) fn listen_keys(&self, grid: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let step = |lines, columns, extend| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.step((lines, columns), extend, window, cx);
            }
        };
        let (up, down, left, right) = (
            step(-1, 0, false),
            step(1, 0, false),
            step(0, -1, false),
            step(0, 1, false),
        );
        let (more_up, more_down, more_left, more_right) = (
            step(-1, 0, true),
            step(1, 0, true),
            step(0, -1, true),
            step(0, 1, true),
        );
        let focus = &self.focus;
        grid.key_context(INPUT_CONTEXT)
            .track_focus(&self.focus)
            .on_action(while_focused::<MoveUp, _>(focus, cx, up))
            .on_action(while_focused::<MoveDown, _>(focus, cx, down))
            .on_action(while_focused::<MoveLeft, _>(focus, cx, left))
            .on_action(while_focused::<MoveRight, _>(focus, cx, right))
            .on_action(while_focused::<OutdentInline, _>(focus, cx, left))
            .on_action(while_focused::<IndentInline, _>(focus, cx, right))
            .on_action(while_focused::<SelectUp, _>(focus, cx, more_up))
            .on_action(while_focused::<SelectDown, _>(focus, cx, more_down))
            .on_action(while_focused::<SelectLeft, _>(focus, cx, more_left))
            .on_action(while_focused::<SelectRight, _>(focus, cx, more_right))
            .on_action(while_focused::<SelectAll, _>(focus, cx, |this, _, cx| {
                this.select_all(cx)
            }))
            .on_action(while_focused::<Copy, _>(focus, cx, |this, _, cx| {
                this.copy(false, cx)
            }))
            .on_action(while_focused::<Cut, _>(focus, cx, |this, _, cx| {
                this.copy(true, cx)
            }))
            .on_action(while_focused::<Paste, _>(focus, cx, Self::paste))
            .on_action(while_focused::<Backspace, _>(focus, cx, |this, _, cx| {
                this.clear(cx)
            }))
            .on_action(while_focused::<Delete, _>(focus, cx, |this, _, cx| {
                this.clear(cx)
            }))
            .on_action(while_focused::<Undo, _>(focus, cx, |this, _, cx| {
                this.undo(false, cx)
            }))
            .on_action(while_focused::<Redo, _>(focus, cx, |this, _, cx| {
                this.undo(true, cx)
            }))
            .on_action(while_focused::<Enter, _>(
                focus,
                cx,
                |this, window, cx| match this.selection {
                    Some((_, (row, _))) if this.is_board(cx) => this.open_row(row, cx),
                    Some((_, cell)) => this.open_cell(cell, None, window, cx),
                    None => {}
                },
            ))
            .on_action(while_focused::<Escape, _>(focus, cx, |this, _, cx| {
                // With no selected cell, Esc goes on to the window, such as to close the side peek.
                match this.selection.take() {
                    Some(_) => cx.notify(),
                    None => cx.propagate(),
                }
            }))
            // Typed text starts an edit that replaces the value of the cell.
            // shortcut: an accent from two keys, such as ⌥E and E, does not start an edit. Make the
            // grid a text input of macOS when that is a problem. Enter first starts it now.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                let command = keys.modifiers.platform || keys.modifiers.control;
                let typed = keys
                    .key_char
                    .as_deref()
                    .filter(|text| !command && !text.chars().any(char::is_control));
                if let (Some(typed), Some((_, cell))) = (typed, this.selection)
                    && this.focus.is_focused(window)
                    && !this.is_board(cx)
                {
                    cx.stop_propagation();
                    this.open_cell(cell, Some(typed), window, cx);
                }
            }))
    }
}

/// The listener of the action `A` that runs `run` only while `focus` has the keyboard. An input in a
/// cell or in a field sends the keys that it does not use up to its view, and they are not for the view.
pub(super) fn while_focused<A: 'static, V: 'static>(
    focus: &FocusHandle,
    cx: &mut Context<V>,
    run: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    let focus = focus.clone();
    cx.listener(
        move |this, _: &A, window, cx| match focus.is_focused(window) {
            true => run(this, window, cx),
            false => cx.propagate(),
        },
    )
}

/// Tells the user `message`, with `detail` under it, such as the number of values that a change removed.
pub(super) fn tell(message: &str, detail: &str, window: &mut Window, cx: &mut App) {
    // The one answer changes nothing, thus nobody waits for it.
    drop(window.prompt(PromptLevel::Info, message, Some(detail), &["OK"], cx));
}
