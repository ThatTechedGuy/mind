//! What: This file is responsible for the edit of a value in its cell. Enter, a double-click, or typed
//! text opens the edit. Enter saves and goes down, Tab saves and goes to the side, and Esc keeps the
//! old value.
//! Why: as in a spreadsheet, the user changes a value where it is, and goes on with the keyboard.
//! How: the cell shows an input with the text of its value. `mind-core` reads the text as a value of the
//! type of the field. When it does not fit, such as letters in a number, the input stays open and tells
//! why. A click outside saves also, but then a text that does not fit goes away, because the input
//! can not keep the keyboard. A checkbox has no input: it changes at once.

use gpui_kit::{
    Focusable as _,
    base::input::{Enter, Escape, IndentInline, InputState, MoveDown, MoveUp, OutdentInline},
    deferred,
};
use mind_core::{Change, FieldKind};

use super::*;
use crate::{
    components::controls::floating_panel,
    theme::{SPACE, TABLE_ROW_HEIGHT, TEXT_SMALL},
};

/// The edit of one cell, while its input is open.
pub(super) struct CellEdit {
    /// The cell.
    cell: CellId,
    /// The input in the cell.
    input: Entity<InputState>,
    /// Why the text is not a value of the field, after the user tried to save it.
    problem: Option<String>,
    /// The listener for the input.
    _events: Subscription,
}

impl DatabaseView {
    /// Opens the edit of `cell`, or changes its checkbox. With `typed`, that text takes the place of the
    /// value.
    pub(super) fn open_cell(
        &mut self,
        cell: CellId,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (row, id) = cell;
        let content = self.database.read(cx).content();
        let Some(field) = content.field(id) else {
            return;
        };
        match field.kind {
            FieldKind::Checkbox => {
                // Of the typed keys, only the space bar changes a checkbox.
                if typed.is_none_or(|typed| typed == " ") {
                    self.toggle_checkbox(cell, cx);
                }
            }
            FieldKind::Title
            | FieldKind::Text
            | FieldKind::Number
            | FieldKind::Date
            | FieldKind::Link => {
                let text = match typed {
                    Some(typed) => typed.to_owned(),
                    None => content.text(self.library.read(cx).tree(), row, field),
                };
                let input = cx.new(|cx| InputState::new(window, cx));
                let events = cx.subscribe_in(&input, window, move |this, _, event, window, cx| {
                    match event {
                        // A new text gets a new try.
                        InputEvent::Change => {
                            if let Some(edit) = &mut this.cell_edit {
                                edit.problem = None;
                                cx.notify();
                            }
                        }
                        InputEvent::Blur if this.edits(cell) => {
                            this.save_edit(window, cx);
                            this.cell_edit = None;
                            cx.notify();
                        }
                        InputEvent::Blur | InputEvent::Focus | InputEvent::PressEnter { .. } => {}
                    }
                });
                // This puts the caret at the end of the text.
                input.update(cx, |input, cx| {
                    input.set_value(text, window, cx);
                    input.focus(window, cx);
                });
                self.selection = Some((cell, cell));
                self.cell_edit = Some(CellEdit {
                    cell,
                    input,
                    problem: None,
                    _events: events,
                });
                cx.notify();
            }
            FieldKind::Choice | FieldKind::Choices | FieldKind::Relation(_) => {}
        }
    }

    /// Whether `cell` has the open input.
    pub(super) fn edits(&self, cell: CellId) -> bool {
        self.cell_edit
            .as_ref()
            .is_some_and(|edit| edit.cell == cell)
    }

    /// Checks the checkbox of `cell`, or unchecks it.
    pub(super) fn toggle_checkbox(&mut self, (row, field): CellId, cx: &mut Context<Self>) {
        let checked = self.database.read(cx).content().value(row, field).is_some();
        let value = (!checked).then_some(Value::Checked);
        self.database.update(cx, |database, cx| {
            database.change(vec![Change::Value(row, field, value)], Vec::new(), cx);
        });
    }

    /// Saves the text of the open input, and closes it. Returns false when the text is not a value of
    /// the field: then the input stays open and tells why.
    fn save_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(edit) = &mut self.cell_edit else {
            return true;
        };
        let (row, id) = edit.cell;
        let text = edit.input.read(cx).value().to_string();
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        // Undo in another view can remove the field while its cell is open.
        if let Some(field) = content.field(id) {
            let (mut changes, mut titles) = (Vec::new(), Vec::new());
            // A text that did not change does not need a new save, and a day keeps its value.
            if text != content.text(tree, row, field) {
                match content.read(tree, field, &text) {
                    Ok(_) if field.kind == FieldKind::Title => titles.push((row, text)),
                    Ok(value) => changes.push(Change::Value(row, id, value)),
                    Err(problem) => {
                        edit.problem = Some(problem);
                        cx.notify();
                        return false;
                    }
                }
            }
            if !changes.is_empty() || !titles.is_empty() {
                self.database
                    .update(cx, |database, cx| database.change(changes, titles, cx));
            }
        }
        self.close_edit(window, cx);
        true
    }

    /// Closes the open input and keeps the value of the cell. The cells get the keys again.
    fn close_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The value goes first: the input tells that it lost the focus, which would save its text.
        if self
            .cell_edit
            .take()
            .is_some_and(|edit| edit.input.focus_handle(cx).is_focused(window))
        {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Saves the open input, and moves the keys by `lines` rows and `columns` columns.
    fn save_and_step(&mut self, by: (isize, isize), window: &mut Window, cx: &mut Context<Self>) {
        if self.save_edit(window, cx) {
            self.step(by, false, window, cx);
        }
    }

    /// The input of the open edit, in the place of the value of its cell.
    pub(super) fn edit_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let edit = self.cell_edit.as_ref()?;
        let palette = Theme::global(cx).palette();
        edit.input
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        let problem = edit.problem.clone().map(|problem| {
            deferred(
                floating_panel("database-cell-problem", palette)
                    .absolute()
                    .top(TABLE_ROW_HEIGHT)
                    .left_0()
                    .px(SPACE)
                    .py(SPACE_XS)
                    .text_size(TEXT_SMALL)
                    .whitespace_nowrap()
                    .child(problem.clone())
                    .test_support()
                    .aria_label(problem),
            )
        });
        Some(
            div()
                .id("database-cell-edit")
                .flex_1()
                .min_w_0()
                // An input of one line keeps ↑ and ↓ and does nothing with them, thus the cell takes
                // them first. The input sends Enter, Tab, and Esc up.
                .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                    cx.stop_propagation();
                    this.save_and_step((-1, 0), window, cx);
                }))
                .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                    cx.stop_propagation();
                    this.save_and_step((1, 0), window, cx);
                }))
                .on_action(cx.listener(|this, _: &Enter, window, cx| {
                    this.save_and_step((1, 0), window, cx);
                }))
                .on_action(cx.listener(|this, _: &IndentInline, window, cx| {
                    this.save_and_step((0, 1), window, cx);
                }))
                .on_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                    this.save_and_step((0, -1), window, cx);
                }))
                .on_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.close_edit(window, cx);
                }))
                .child(edit.input.clone())
                .children(problem)
                .test_support()
                .aria_label(edit.input.read(cx).value().to_string())
                .into_any_element(),
        )
    }
}
