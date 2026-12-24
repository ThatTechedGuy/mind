//! What: This file is responsible for the keys of the editor. It has the listener of each action
//! that a key sends.
//! Why: the editor gets the editing keys of the GPUI Kit text inputs, the keys of the slash menu and
//! the link menu, and the keys of a block selection. One list shows which method does each key.
//! How: `listen_keys` adds a listener for each action to the editor element. The menus and the block
//! selection capture their keys before the text gets them, and send them on when they do nothing
//! with them.

use gpui_kit::{Div, Stateful};
use mind_editor::table::CellStep;

use super::*;
use crate::app::commands::FindInPage;

impl EditorView {
    /// Adds the listeners of the keys to the editor element.
    pub(super) fn listen_keys(element: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        element
            // While the slash menu or the menu of the pages is open, it gets these keys before the
            // text.
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.slash_step(-1, cx) || this.link_step(-1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.slash_step(1, cx) || this.link_step(1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                if this.slash_enter(cx) || this.link_enter(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                // The title input sends Esc here also. Only the text of the blocks uses it.
                let blocks = this.focus.is_focused(window);
                if this.close_colour_menu(cx)
                    || this.close_fill_menu(cx)
                    || this.slash_escape(cx)
                    || this.link_escape(cx)
                    || (blocks && this.escape_blocks(cx))
                {
                    cx.stop_propagation();
                }
            }))
            // While blocks are selected, ⇧↑ and ⇧↓ select more blocks, not text. The title
            // input also sends the keys of a block selection here, and it keeps them.
            .capture_action(cx.listener(|this, _: &SelectUp, window, cx| {
                if this.focus.is_focused(window) && this.extend_blocks(false, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &SelectDown, window, cx| {
                if this.focus.is_focused(window) && this.extend_blocks(true, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                if this.focus.is_focused(window) && this.remove_blocks(cx) {
                    cx.stop_propagation();
                }
            }))
            // The editor with the focus opens its own find bar, also in the side peek.
            .on_action(cx.listener(|this, _: &FindInPage, window, cx| this.open_find(window, cx)))
            // The inputs in the editor, such as the title and the link field, send the keys
            // that they do not use on to here, such as Backspace at the start of their text.
            // Only the text of the blocks uses them.
            .on_action(Self::in_text(cx, |this, _: &MoveBlocksUp, _, cx| {
                this.move_blocks(false, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveBlocksDown, _, cx| {
                this.move_blocks(true, cx);
            }))
            .on_action(Self::in_text(cx, Self::backspace))
            // Delete removes or clears a range of cells, as Backspace does.
            .on_action(Self::in_text(cx, |this, _: &Delete, _, cx| {
                this.delete_cells(cx);
            }))
            .on_action(Self::in_text(cx, Self::enter))
            .on_action(Self::in_text(cx, Self::paste))
            // In a cell of a table, Tab and ⇧Tab move to the next cell and to the cell before.
            .on_action(Self::in_text(cx, |this, _: &IndentInline, _, cx| {
                if !this.cell_tab(false, cx) {
                    this.indent(1, cx);
                }
            }))
            .on_action(Self::in_text(cx, |this, _: &OutdentInline, _, cx| {
                if !this.cell_tab(true, cx) {
                    this.indent(-1, cx);
                }
            }))
            .on_action(Self::in_text(cx, |this, _: &Copy, _, cx| {
                this.copy(false, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &Cut, _, cx| {
                this.copy(true, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &Undo, _, cx| {
                this.undo(false, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &Redo, _, cx| {
                this.undo(true, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveLeft, _, cx| {
                this.move_side(false, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveRight, _, cx| {
                this.move_side(true, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveToPreviousWord, _, cx| {
                this.step(Caret::word_left, false, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveToNextWord, _, cx| {
                this.step(Caret::word_right, false, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveToStart, _, cx| {
                this.step(|_, document| Caret::document_start(document), false, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveToEnd, _, cx| {
                this.step(|_, document| Caret::document_end(document), false, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveUp, _, cx| {
                this.move_line(false, false, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveDown, _, cx| {
                this.move_line(true, false, cx)
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveHome, _, cx| {
                this.move_line_edge(false, false, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &MoveEnd, _, cx| {
                this.move_line_edge(true, false, cx);
            }))
            // Shift with a move moves only the head of the selection. In a table, the arrows
            // can move it by whole cells.
            .on_action(Self::in_text(cx, |this, _: &SelectLeft, _, cx| {
                if !this.extend_cells(CellStep::Left, cx) {
                    this.step(Caret::left, true, cx);
                }
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectRight, _, cx| {
                if !this.extend_cells(CellStep::Right, cx) {
                    this.step(Caret::right, true, cx);
                }
            }))
            .on_action(Self::in_text(
                cx,
                |this, _: &SelectToPreviousWordStart, _, cx| {
                    this.step(Caret::word_left, true, cx);
                },
            ))
            .on_action(Self::in_text(cx, |this, _: &SelectToNextWordEnd, _, cx| {
                this.step(Caret::word_right, true, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectToStart, _, cx| {
                this.step(|_, document| Caret::document_start(document), true, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectToEnd, _, cx| {
                this.step(|_, document| Caret::document_end(document), true, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectUp, _, cx| {
                if !this.extend_cells(CellStep::Up, cx) {
                    this.move_line(false, true, cx);
                }
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectDown, _, cx| {
                if !this.extend_cells(CellStep::Down, cx) {
                    this.move_line(true, true, cx);
                }
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectToStartOfLine, _, cx| {
                this.move_line_edge(false, true, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectToEndOfLine, _, cx| {
                this.move_line_edge(true, true, cx);
            }))
            .on_action(Self::in_text(cx, |this, _: &SelectAll, _, cx| {
                this.select_all(cx);
            }))
    }

    /// The listener of an action that runs `run` only while the text of the blocks has the
    /// focus.
    fn in_text<A: 'static>(
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &A, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |this, action: &A, window, cx| {
            if this.focus.is_focused(window) {
                run(this, action, window, cx);
            }
        })
    }
}
