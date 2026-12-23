//! What: This file is responsible for the list of an open value: the choices of the field, or the rows of
//! the linked database. It picks them with the keys and the mouse, makes a new choice from the typed
//! text, and changes the name and the colour of a choice.
//! Why: the user must pick without the mouse, and must not leave the value to make a choice or to give
//! it a colour.
//! How: `mind-core` gives the options for the typed text, and the value after a pick. A pick of one
//! choice ends the edit. In a list with many values, each pick is one step of Undo, and the list stays
//! open. The `…` button of a choice shows an input with its name in place of the list. The name saves
//! when the user leaves that input.

use gpui_kit::{ScrollStrategy, UniformListScrollHandle};
use mind_core::{ChoiceId, DatabaseContent, PickOption};
use mind_editor::Colour;

use super::*;

/// The list of an open value.
#[derive(Default)]
pub(super) struct Picks {
    /// The options for the typed text.
    pub(super) options: Vec<PickOption>,
    /// The index of the option that Enter picks. `None` before the user types or moves, thus Enter on
    /// an empty value does not pick the first option by accident.
    pub(super) active: Option<usize>,
    /// The scroll position of the options.
    pub(super) scroll: UniformListScrollHandle,
    /// The choice that the user changes, while its name is open.
    pub(super) choice: Option<ChoiceEdit>,
}

/// The change of a choice.
pub(super) struct ChoiceEdit {
    /// The choice.
    pub(super) id: ChoiceId,
    /// The input with its name.
    pub(super) input: Entity<InputState>,
    /// The listener for the input.
    _events: Subscription,
}

impl ValueEditor {
    /// The list, when the value has one.
    fn picks(&mut self) -> Option<&mut Picks> {
        match &mut self.panel {
            Panel::List(picks) => Some(picks),
            Panel::Text | Panel::Day(_) => None,
        }
    }

    /// The input of the name of a choice, while it is open.
    pub(super) fn choice_input(&self) -> Option<&Entity<InputState>> {
        match &self.panel {
            Panel::List(picks) => picks.choice.as_ref().map(|choice| &choice.input),
            Panel::Text | Panel::Day(_) => None,
        }
    }

    /// Whether the name of a choice is open in the place of the list.
    pub(super) fn edits_choice(&self) -> bool {
        matches!(&self.panel, Panel::List(picks) if picks.choice.is_some())
    }

    /// Whether the value is one option at most. A filter can have many also for a field with one
    /// choice: it shows the rows with one of them.
    fn picks_one(&self, cx: &App) -> bool {
        let one = |field: &Field| field.kind == FieldKind::Choice;
        matches!(self.of, ValueOf::Row(_)) && self.field(cx).is_some_and(one)
    }

    /// Finds the options for the typed text again.
    pub(super) fn find_options(&mut self, cx: &mut Context<Self>) {
        let Panel::List(_) = self.panel else {
            return;
        };
        let typed = self.input.read(cx).value().to_string();
        let can_make = matches!(self.of, ValueOf::Row(_));
        let options = self.field(cx).map_or_else(Vec::new, |field| {
            let content = self.database.read(cx).content();
            content.pick_options(self.library.read(cx).tree(), field, &typed, can_make)
        });
        let picked = match self.picks_one(cx) {
            true => options
                .iter()
                .position(|option| option.is_in(self.value(cx))),
            false => None,
        };
        let Some(picks) = self.picks() else {
            return;
        };
        picks.active = match (typed.trim().is_empty(), options.len()) {
            (_, 0) => None,
            // The first option is the best one for a new text.
            (false, _) if picks.active.is_none() || picks.options != options => Some(0),
            (_, count) => picks.active.or(picked).map(|index| index.min(count - 1)),
        };
        picks.options = options;
        cx.notify();
    }

    /// Makes the option `by` lines up or down the active one, and shows it. It goes around at the ends.
    pub(super) fn move_active(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(picks) = self.picks().filter(|picks| !picks.options.is_empty()) else {
            return;
        };
        let count = picks.options.len();
        let active = match picks.active {
            Some(active) => (active + count).wrapping_add_signed(by) % count,
            None if by < 0 => count - 1,
            None => 0,
        };
        picks.active = Some(active);
        picks.scroll.scroll_to_item(active, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Picks the active option. With none, the edit is over.
    pub(super) fn pick_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self
            .picks()
            .and_then(|picks| picks.options.get(picks.active?).cloned());
        match active {
            Some(option) => self.pick(&option, window, cx),
            None => self.finish((0, 0), cx),
        }
    }

    /// Picks `option`, or takes it out of a value with many. One choice ends the edit.
    pub(super) fn pick(
        &mut self,
        option: &PickOption,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let one = self.picks_one(cx);
        let content = self.database.read(cx).content();
        let old = self.value(cx);
        let (value, first) = content.pick(self.field, old, option, one);
        if value.as_ref() != old {
            self.set(value, first, cx);
        }
        if one {
            return self.finish((0, 0), cx);
        }
        // The next search starts with no text.
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.find_options(cx);
    }

    /// Takes the last option out of the value when the text of the list is empty. False when there is
    /// text, which the input then deletes.
    pub(super) fn remove_last(&mut self, cx: &mut Context<Self>) -> bool {
        let in_list = matches!(self.panel, Panel::List(_)) && !self.edits_choice();
        if !in_list || !self.input.read(cx).value().is_empty() {
            return false;
        }
        let old = self.value(cx);
        let value = DatabaseContent::without_last(old);
        if value.as_ref() != old {
            self.set(value, Vec::new(), cx);
        }
        true
    }

    /// Opens the name and the colours of the choice `id` in the place of the list.
    pub(super) fn edit_choice(
        &mut self,
        id: ChoiceId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = self.database.read(cx).content();
        let Some(name) = content.choice(id).map(|choice| choice.name.clone()) else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe_in(&input, window, |this, _, event, _, cx| {
            // The user clicked outside of the editor.
            if matches!(event, InputEvent::Blur) && this.edits_choice() {
                this.close(cx);
            }
        });
        input.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.focus(window, cx);
        });
        if let Some(picks) = self.picks() {
            picks.choice = Some(ChoiceEdit {
                id,
                input,
                _events: events,
            });
        }
        cx.notify();
    }

    /// Saves the typed name of the open choice, and `colour` when the user picked one.
    pub(super) fn save_choice(&mut self, colour: Option<Colour>, cx: &mut Context<Self>) {
        let Some(edit) = self.picks().and_then(|picks| picks.choice.as_ref()) else {
            return;
        };
        let (id, name) = (edit.id, edit.input.read(cx).value().to_string());
        self.database.update(cx, |database, cx| {
            let content = database.content();
            let colour = colour.or_else(|| Some(content.choice(id)?.colour));
            let changes = colour.map(|colour| content.edit_choice(id, &name, colour));
            database.change(changes.unwrap_or_default(), Vec::new(), cx);
        });
    }

    /// Goes back from the open choice to the list.
    pub(super) fn close_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(picks) = self.picks() {
            picks.choice = None;
        }
        self.input.update(cx, |input, cx| input.focus(window, cx));
        self.find_options(cx);
    }

    /// Removes the open choice from the field, and goes back to the list. Undo brings it back on each
    /// row.
    pub(super) fn remove_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self
            .picks()
            .and_then(|picks| Some(picks.choice.as_ref()?.id))
        {
            self.database.update(cx, |database, cx| {
                let changes = database.content().remove_choice(id);
                database.change(changes, Vec::new(), cx);
            });
        }
        self.close_choice(window, cx);
    }
}
