//! What: This file is responsible for the edits that the view of a database opens: the value of a cell, the
//! value of a filter, and the name of a field or a view.
//! Why: as in a spreadsheet, the user changes a value where it is, and goes on with the keyboard.
//! How: the view keeps one open `ValueEditor` and draws it in the place of its value. The editor saves the
//! value. When it is done, the cells get the keyboard again, and the keys go to the next cell. A checkbox
//! changes at once. `ask` opens an input with a name, which saves at Enter and at a click outside.

use gpui_kit::{
    Focusable as _,
    base::input::{Escape, InputState},
};
use mind_core::{Change, FieldKind};

use super::*;
use crate::containers::value_editor::{ValueEditor, ValueEditorEvent, ValueOf};

/// The open editor of a value.
pub(super) struct OpenEditor {
    /// The value.
    of: ValueOf,
    /// The field of the value.
    field: FieldId,
    /// The editor.
    editor: Entity<ValueEditor>,
    /// The listener for its end.
    _events: Subscription,
}

/// What has the open name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AskFor {
    /// A field.
    FieldName(FieldId),
    /// A view of the database.
    ViewName(ViewId),
}

/// The open input of a name.
pub(super) struct Ask {
    /// What has the name.
    pub(super) what: AskFor,
    /// The input.
    pub(super) input: Entity<InputState>,
    /// The listener for the input.
    _events: Subscription,
}

impl DatabaseView {
    /// Opens the editor of `cell`, or changes its checkbox. With `typed`, that text takes the place of
    /// the value.
    pub(super) fn open_cell(
        &mut self,
        cell: CellId,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (row, id) = cell;
        let content = self.database.read(cx).content();
        let kind = content.field(id).map(|field| field.kind);
        match kind {
            // Of the typed keys, only the space bar changes a checkbox.
            Some(FieldKind::Checkbox) if typed.is_none_or(|typed| typed == " ") => {
                self.toggle_checkbox(cell, cx);
            }
            Some(FieldKind::Checkbox) | None => {}
            Some(_) => {
                self.selection = Some((cell, cell));
                self.reveal(cx);
                self.open_editor(ValueOf::Row(row), id, typed, window, cx);
            }
        }
    }

    /// Opens the editor of the value `of` of the field `field`.
    pub(super) fn open_editor(
        &mut self,
        of: ValueOf,
        field: FieldId,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = self.database.read(cx).content().field(field).cloned() else {
            return;
        };
        let shared = (self.library.clone(), self.database.clone());
        let editor = cx.new(|cx| ValueEditor::new(shared, of, &shown, typed, window, cx));
        let events = cx.subscribe_in(&editor, window, move |this, editor, event, window, cx| {
            // A click in another value can open its editor before this event comes.
            if this
                .editor
                .as_ref()
                .is_none_or(|open| open.editor != *editor)
            {
                return;
            }
            this.editor = None;
            if let ValueEditorEvent::Done(rows, columns) = *event {
                window.focus(&this.focus, cx);
                if matches!(of, ValueOf::Row(_)) && (rows, columns) != (0, 0) {
                    this.step((rows, columns), false, window, cx);
                }
            }
            cx.notify();
        });
        self.editor = Some(OpenEditor {
            of,
            field,
            editor,
            _events: events,
        });
        cx.notify();
    }

    /// The open editor of the value `of` of `field`, to draw in the place of the value.
    pub(super) fn editor_of(&self, of: ValueOf, field: FieldId) -> Option<Entity<ValueEditor>> {
        self.editor
            .as_ref()
            .filter(|open| (open.of, open.field) == (of, field))
            .map(|open| open.editor.clone())
    }

    /// Checks the checkbox of `cell`, or unchecks it.
    pub(super) fn toggle_checkbox(&mut self, (row, field): CellId, cx: &mut Context<Self>) {
        self.database
            .update(cx, |database, cx| database.toggle_checkbox(row, field, cx));
    }

    /// Opens the input of the name of `what`, with all the name selected.
    pub(super) fn ask(&mut self, what: AskFor, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let name = match what {
            AskFor::FieldName(id) => content.field(id).map(|field| field.name.clone()),
            AskFor::ViewName(id) => content.view(id).map(|view| view.name.clone()),
        };
        let Some(name) = name else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                this.end_ask(true, window, cx);
            }
        });
        let style = Theme::global(cx).palette().input_style();
        input.update(cx, |input, cx| {
            input.set_editor_style(style);
            input.set_value(name, window, cx);
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.ask = Some(Ask {
            what,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// The open input `ask`, to draw in the place of the name.
    pub(super) fn name_input(&self, ask: &Ask, cx: &Context<Self>) -> AnyElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("database-name")
            .text_color(palette.content_primary)
            // A click in the input does not open the menu of the field.
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_action(cx.listener(|this, _: &Escape, window, cx| this.end_ask(false, window, cx)))
            .child(ask.input.clone())
            .test_support()
            .aria_label(ask.input.read(cx).value().to_string())
            .into_any_element()
    }

    /// Closes the open name, and saves it with `save`. An empty name keeps the old one.
    pub(super) fn end_ask(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The input goes first: it tells that it lost the focus, which would save the name again.
        let Some(ask) = self.ask.take() else {
            return;
        };
        if save {
            let name = ask.input.read(cx).value().to_string();
            self.change(cx, |content| match ask.what {
                AskFor::FieldName(id) => content.rename_field(id, &name),
                AskFor::ViewName(id) => content.rename_view(id, &name),
            });
        }
        if ask.input.focus_handle(cx).is_focused(window) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Does the changes that `change` makes from the content, in one step that Undo takes back.
    pub(super) fn change(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&DatabaseContent) -> Vec<Change>,
    ) {
        self.database.update(cx, |database, cx| {
            let changes = change(database.content());
            database.change(changes, Vec::new(), cx);
        });
    }

    /// Changes the view that shows with `edit`, such as its filters.
    pub(super) fn change_view(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut View)) {
        let id = self.view(self.database.read(cx).content()).id;
        self.change(cx, |content| content.edit_view(id, edit));
    }
}
