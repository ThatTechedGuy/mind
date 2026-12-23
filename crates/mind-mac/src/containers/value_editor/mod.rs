//! What: This file is responsible for the edit of one value of a database. The value is the value of a
//! row, or the value that a filter tests with. The editor is an input in the place of the value. A panel
//! under the input has the choices, the pages, or the calendar.
//! Why: a cell of a table, the fields of a row that is open as a page, and a filter change a value in
//! the same way. One editor keeps the keys and the messages the same.
//! How: the view that shows the value makes the editor and puts it in the place of the value.
//! `mind-core` reads the typed text as a value of the type of the field. When it does not fit, such as
//! letters in a number, the editor stays open and tells why. The editor saves the value itself, and
//! emits `ValueEditorEvent` when the edit is over. Enter saves and goes down, Tab saves and goes to the
//! side, and Esc keeps the old value. A click outside saves also, but then a text that does not fit
//! goes away, because the input can not keep the keyboard. A checkbox has no editor: a click changes
//! it.
//!
//! `open` keeps the editor of a view. `picks` picks from a list, and changes the choices of a field. `panel` draws the parts under the
//! input.

mod open;
mod panel;
mod picks;

pub use open::OpenEditor;

use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable as _, Subscription,
    TestSupportExt as _, Window,
    base::input::{
        Backspace, Enter, Escape, IndentInline, InputEvent, InputState, MoveDown, MoveUp,
        OutdentInline,
    },
    component::calendar::{CalendarEvent, CalendarState, Date},
    div,
    prelude::*,
};
use mind_core::{Change, Field, FieldId, FieldKind, Filter, PageId, Value, ViewId};

use crate::{
    components::popup_side::{Align, beside},
    services::{database::OpenDatabase, library::Library},
    theme::{Theme, VALUE_PANEL_HEIGHT},
};

/// Where the value of an editor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueOf {
    /// The value of the field on this row.
    Row(PageId),
    /// The value of the filter at this index of the view.
    Filter(ViewId, usize),
}

/// The end of an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueEditorEvent {
    /// The user ended the edit with a key or a pick. The keyboard goes back to the values, and moves by
    /// this number of rows and columns.
    Done(isize, isize),
    /// The user clicked in another place, which has the keyboard now.
    Left,
}

/// The part under the input.
enum Panel {
    /// No panel: the user types the value.
    Text,
    /// A calendar. The user can also type the day.
    Day(Entity<CalendarState>),
    /// The list of the choices or the pages.
    List(picks::Picks),
}

/// The editor of one value, while it is open.
pub struct ValueEditor {
    /// The pages of the app, with the titles of the rows.
    library: Entity<Library>,
    /// The database of the field.
    database: Entity<OpenDatabase>,
    /// Where the value is.
    of: ValueOf,
    /// The field of the value.
    field: FieldId,
    /// The filter that has the value, or `None` for the value of a row: see `follow_filter`.
    filter: Option<Filter>,
    /// The input: the text of the value, or the text that the user looks for in a list.
    input: Entity<InputState>,
    /// The part under the input.
    panel: Panel,
    /// Why the text is not a value of the field, after the user tried to save it.
    problem: Option<String>,
    /// True after the end of the edit. The input then loses the focus, which must not save again.
    done: bool,
    /// The listeners for the input, the calendar, and the content.
    _events: Vec<Subscription>,
}

impl ValueEditor {
    /// Opens the editor of the value `of` of `field`, with the keyboard in it. With `typed`, that text
    /// takes the place of the value.
    pub fn new(
        (library, database): (Entity<Library>, Entity<OpenDatabase>),
        of: ValueOf,
        field: &Field,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let mut events = vec![cx.subscribe_in(&input, window, Self::on_input)];
        let panel = match field.kind {
            FieldKind::Title | FieldKind::Text | FieldKind::Number | FieldKind::Link => Panel::Text,
            // The views change a checkbox at a click.
            FieldKind::Checkbox => Panel::Text,
            FieldKind::Date => {
                let calendar = cx.new(|cx| CalendarState::new(window, cx));
                events.push(cx.subscribe_in(&calendar, window, Self::on_day));
                Panel::Day(calendar)
            }
            FieldKind::Choice | FieldKind::Choices | FieldKind::Relation(_) => {
                // A choice can get a new name, or go, while the list is open.
                events.push(cx.observe(&database, |this, _, cx| this.find_options(cx)));
                Panel::List(picks::Picks::default())
            }
        };
        if let ValueOf::Filter(..) = of {
            events.push(cx.observe(&database, |this, _, cx| this.follow_filter(cx)));
        }
        let filter = filter_at(of, &database, cx).cloned();
        let mut this = Self {
            library,
            database,
            of,
            field: field.id,
            filter,
            input: input.clone(),
            panel,
            problem: None,
            done: false,
            _events: events,
        };
        let text = match (&this.panel, typed) {
            (_, Some(typed)) => typed.to_owned(),
            (Panel::Text | Panel::Day(_), None) => this.text(field, cx),
            // The text of a list is what the user looks for.
            (Panel::List(_), None) => String::new(),
        };
        if let (Panel::Day(calendar), Some(Value::Date(day))) = (&this.panel, this.value(cx)) {
            let day = *day;
            calendar.clone().update(cx, |calendar, cx| {
                calendar.set_date(Date::Single(Some(day)), window, cx);
            });
        }
        // This puts the caret at the end of the text.
        input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        this.find_options(cx);
        this
    }

    /// The field, or `None` when Undo in another view removed it.
    fn field<'a>(&self, cx: &'a App) -> Option<&'a Field> {
        self.database.read(cx).content().field(self.field)
    }

    /// The value now. The title of a row is not a value: see `text`.
    fn value<'a>(&self, cx: &'a App) -> Option<&'a Value> {
        let content = self.database.read(cx).content();
        match self.of {
            ValueOf::Row(row) => content.value(row, self.field),
            ValueOf::Filter(..) => filter_at(self.of, &self.database, cx)?.value.as_ref(),
        }
    }

    /// The text of the value now.
    fn text(&self, field: &Field, cx: &App) -> String {
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        match self.of {
            ValueOf::Row(row) => content.text(tree, row, field),
            ValueOf::Filter(..) => self
                .value(cx)
                .map_or_else(String::new, |value| content.value_text(tree, value)),
        }
    }

    /// Saves `value` after the changes `first`, in one step that Undo takes back.
    fn set(&mut self, value: Option<Value>, first: Vec<Change>, cx: &mut Context<Self>) {
        let (of, field) = (self.of, self.field);
        self.database.update(cx, |database, cx| {
            let content = database.content();
            let (mut changes, mut titles) = (first, Vec::new());
            match (of, value) {
                (ValueOf::Row(row), value)
                    if content
                        .field(field)
                        .is_some_and(|field| field.kind == FieldKind::Title) =>
                {
                    let title = match value {
                        Some(Value::Text(title)) => title,
                        _ => String::new(),
                    };
                    titles.push((row, title));
                }
                (ValueOf::Row(row), value) => changes.push(Change::Value(row, field, value)),
                (ValueOf::Filter(view, index), value) => {
                    changes.extend(content.edit_view(view, |view| {
                        if let Some(filter) = view.settings.filters.get_mut(index) {
                            filter.value = value;
                        }
                    }));
                }
            }
            database.change(changes, titles, cx);
        });
        self.filter = filter_at(of, &self.database, cx).cloned();
    }

    /// Ends the edit without a save when the filter is not the one that the user edits. An Undo in
    /// another view can put a different filter in its place, also one of the same field.
    fn follow_filter(&mut self, cx: &mut Context<Self>) {
        if filter_at(self.of, &self.database, cx) != self.filter.as_ref() {
            self.end(ValueEditorEvent::Left, cx);
        }
    }

    /// Follows the input: a new text gets a new try, and a click outside ends the edit.
    fn on_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.problem = None;
                self.find_options(cx);
                cx.notify();
            }
            // The input of the name of a choice takes the focus, and then the edit goes on.
            InputEvent::Blur if !self.edits_choice() => {
                self.close(cx);
            }
            InputEvent::Blur | InputEvent::Focus | InputEvent::PressEnter { .. } => {}
        }
    }

    /// Saves the day that the user picked in the calendar.
    fn on_day(
        &mut self,
        _: &Entity<CalendarState>,
        event: &CalendarEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let CalendarEvent::Selected(Date::Single(Some(day))) = event else {
            return;
        };
        self.set(Some(Value::Date(*day)), Vec::new(), cx);
        self.finish((0, 0), cx);
    }

    /// Saves the typed text. Returns false when it is not a value of the field, and tells why. The text
    /// of a list is not a value.
    fn save(&mut self, cx: &mut Context<Self>) -> bool {
        if let Panel::List(_) = self.panel {
            return true;
        }
        let Some(field) = self.field(cx) else {
            return true;
        };
        let text = self.input.read(cx).value().to_string();
        // A text that did not change does not need a new save, and a day keeps its value. The value of a
        // filter can have the type that the field had before: a save gives it the new type.
        if matches!(self.of, ValueOf::Row(_)) && text == self.text(field, cx) {
            return true;
        }
        let tree = self.library.read(cx).tree();
        match self.database.read(cx).content().read(tree, field, &text) {
            Ok(value) => {
                self.set(value, Vec::new(), cx);
                true
            }
            Err(problem) => {
                self.problem = Some(problem);
                cx.notify();
                false
            }
        }
    }

    /// Ends the edit. The keyboard goes back to the values, `step` rows and columns further.
    fn finish(&mut self, (rows, columns): (isize, isize), cx: &mut Context<Self>) {
        self.end(ValueEditorEvent::Done(rows, columns), cx);
    }

    /// Saves the typed text and ends the edit, because the user went to another place. A text that is not
    /// a value goes away.
    fn close(&mut self, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        match self.edits_choice() {
            true => self.save_choice(None, cx),
            false => drop(self.save(cx)),
        }
        self.end(ValueEditorEvent::Left, cx);
    }

    /// Whether `focus` is the keyboard focus of an input of the editor.
    fn has(&self, focus: &FocusHandle, cx: &App) -> bool {
        let inputs = [Some(&self.input), self.choice_input()];
        let mut inputs = inputs.into_iter().flatten();
        inputs.any(|input| input.focus_handle(cx) == *focus)
    }

    /// Ends the edit one time, and tells it with `event`.
    fn end(&mut self, event: ValueEditorEvent, cx: &mut Context<Self>) {
        if !self.done {
            self.done = true;
            cx.emit(event);
        }
    }

    /// Saves the typed text, and ends the edit when it is a value.
    fn save_and_step(&mut self, step: (isize, isize), cx: &mut Context<Self>) {
        if self.save(cx) {
            self.finish(step, cx);
        }
    }

    /// Goes one line up or down in the list. With no list, it saves and goes to the row there.
    fn up_or_down(&mut self, by: isize, cx: &mut Context<Self>) {
        cx.stop_propagation();
        match self.panel {
            Panel::List(_) => self.move_active(by, cx),
            Panel::Text | Panel::Day(_) => self.save_and_step((by, 0), cx),
        }
    }
}

/// The filter that has the value `of`, or `None` for the value of a row.
fn filter_at<'a>(of: ValueOf, database: &Entity<OpenDatabase>, cx: &'a App) -> Option<&'a Filter> {
    let ValueOf::Filter(view, index) = of else {
        return None;
    };
    let content = database.read(cx).content();
    content.view(view)?.settings.filters.get(index)
}

// Lets the view of the value close the editor.
impl EventEmitter<ValueEditorEvent> for ValueEditor {}

impl Render for ValueEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The theme can have changed since the last render.
        self.input
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        let (input, panel) = (self.input.clone(), self.panel_view(cx));
        let picked = self.picked_view(cx);
        div()
            .id("value-editor")
            .flex_1()
            .min_w_0()
            .h_full()
            // An input of one line keeps ↑ and ↓ and does nothing with them, thus the editor takes
            // them first. The input sends Enter, Tab, and Esc up.
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.up_or_down(-1, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.up_or_down(1, cx)))
            .capture_action(cx.listener(|this, _: &Backspace, _, cx| {
                // In the empty text of a list, there is nothing for the input to do.
                match this.remove_last(cx) {
                    true => cx.stop_propagation(),
                    false => cx.propagate(),
                }
            }))
            .on_action(cx.listener(|this, _: &Enter, window, cx| match this.panel {
                Panel::List(_) => this.pick_active(window, cx),
                Panel::Text | Panel::Day(_) => this.save_and_step((1, 0), cx),
            }))
            .on_action(cx.listener(|this, _: &IndentInline, _, cx| this.save_and_step((0, 1), cx)))
            .on_action(
                cx.listener(|this, _: &OutdentInline, _, cx| this.save_and_step((0, -1), cx)),
            )
            .on_action(cx.listener(|this, _: &Escape, _, cx| this.finish((0, 0), cx)))
            .child(
                beside("value-panel-side", Align::Left, VALUE_PANEL_HEIGHT, {
                    move |side| {
                        div()
                            .relative()
                            .size_full()
                            .flex()
                            .items_center()
                            .children(picked)
                            .child(div().flex_1().min_w_0().child(input))
                            .children(panel.map(|panel| panel(side)))
                    }
                })
                .size_full(),
            )
            .test_support()
            .aria_label(self.input.read(cx).value().to_string())
    }
}
