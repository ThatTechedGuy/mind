//! What: This file is responsible for the open editor of a view. A view shows many values, and at most one
//! of them has an editor.
//! Why: a table, a board, the filters, and the fields of a row all keep an editor in the same way. A
//! click in another value can open its editor before the old one tells its end, and that end must not
//! close the new one.
//! How: `OpenEditor` holds the editor, its value, and the listener for its end. The view keeps it in an
//! `Option`, which `slot` gives. At the end, the slot empties, and then `done` gets the step of the
//! keyboard.

use gpui_kit::{AppContext as _, Context, Entity, Subscription, Window};
use mind_core::{Field, FieldId};

use super::{ValueEditor, ValueEditorEvent, ValueOf};
use crate::services::{database::OpenDatabase, library::Library};

/// The open editor of a view.
pub struct OpenEditor {
    /// The value.
    of: ValueOf,
    /// The field of the value.
    field: FieldId,
    /// The editor.
    editor: Entity<ValueEditor>,
    /// The listener for its end.
    _events: Subscription,
}

impl OpenEditor {
    /// Opens the editor of the value `of` of `field` for a view. `typed` takes the place of the value.
    /// `slot` gives the place in the view that keeps this. `done` runs when the edit ends with a key or a
    /// pick, and gets the rows and the columns that the keyboard moves by.
    pub fn new<V: 'static>(
        shared: (Entity<Library>, Entity<OpenDatabase>),
        (of, field, typed): (ValueOf, &Field, Option<&str>),
        slot: fn(&mut V) -> &mut Option<Self>,
        done: impl Fn(&mut V, (isize, isize), &mut Window, &mut Context<V>) + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let editor = cx.new(|cx| ValueEditor::new(shared, of, field, typed, window, cx));
        let events = cx.subscribe_in(&editor, window, move |view, editor, event, window, cx| {
            let slot = slot(view);
            if slot.as_ref().is_none_or(|open| open.editor != *editor) {
                return;
            }
            *slot = None;
            if let ValueEditorEvent::Done(rows, columns) = *event {
                done(view, (rows, columns), window, cx);
            }
            cx.notify();
        });
        Self {
            of,
            field: field.id,
            editor,
            _events: events,
        }
    }

    /// The editor, when it is the one of the value `of` of `field`.
    pub fn at(&self, of: ValueOf, field: FieldId) -> Option<Entity<ValueEditor>> {
        ((self.of, self.field) == (of, field)).then(|| self.editor.clone())
    }
}
