//! What: This file is responsible for the style keys of the editor, such as ⌘B, the Format menu,
//! and a pick in the colour menu.
//! Why: the rule of a style command is in `mind-editor`, thus the iPhone app gets the same
//! result. The view only sends the command and shows its result.
//! How: with selected text, `mind_editor::format` gives one op for all the selected blocks,
//! and the note does it, thus one ⌘Z takes it back. With no selection, the view keeps the
//! style of the text that the user types next, until the caret moves.

use gpui_kit::{Div, Stateful};
use mind_editor::{
    Mark,
    format::{self, Paint},
};

use super::*;
use crate::app::commands::{
    EditLink, ToggleBold, ToggleCode, ToggleItalic, ToggleStrikethrough, ToggleUnderline,
};

impl EditorView {
    /// Adds the listeners of the style keys to the editor element.
    pub(super) fn listen_format_keys(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(|this, _: &ToggleBold, window, cx| {
                this.toggle_mark(Mark::Bold, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleItalic, window, cx| {
                this.toggle_mark(Mark::Italic, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleUnderline, window, cx| {
                this.toggle_mark(Mark::Underline, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleStrikethrough, window, cx| {
                this.toggle_mark(Mark::Strikethrough, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleCode, window, cx| {
                this.toggle_mark(Mark::Code, window, cx);
            }))
            .on_action(cx.listener(|this, _: &EditLink, window, cx| {
                this.open_link_field(window, cx);
            }))
    }

    /// Gives `mark` to the selected text, or removes it when all of the text has it. With no
    /// selection, it does the same to the style of the text that the user types next. The
    /// title input has no styles.
    pub(super) fn toggle_mark(&mut self, mark: Mark, window: &Window, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.filter(|_| self.focus.is_focused(window)) else {
            return;
        };
        let document = self.note.read(cx).document();
        if selection.is_empty() {
            self.typed_style =
                format::toggle_typed(document, selection.head, self.typed_style.as_ref(), mark);
            return;
        }
        if let Some(op) = format::toggle_mark(document, selection, mark) {
            self.apply(vec![op], cx);
            cx.notify();
        }
    }

    /// Gives the selected text the colour of `paint`. With no selection, it does nothing.
    pub(super) fn paint(&mut self, paint: Paint, window: &Window, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.filter(|_| self.focus.is_focused(window)) else {
            return;
        };
        if let Some(op) = format::paint(self.note.read(cx).document(), selection, paint) {
            self.apply(vec![op], cx);
            cx.notify();
        }
    }
}
