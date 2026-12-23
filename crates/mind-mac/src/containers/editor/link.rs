//! What: This file is responsible for the links of the editor. It has the link field of ⌘K and of
//! the Link button, a click that opens a link, and the hand pointer over a link.
//! Why: as in Notion, the user gives the selected text a link in a small field below it, and a
//! click on a link opens it in the browser, or in Mind when it is a page. A link must not open a
//! file or run a script.
//! How: the field holds a GPUI Kit input with the address of the selected text. Enter gives the
//! text the address from `mind_editor::link::address`, and an empty address removes the link.
//! "Remove link" removes it, and Esc or a click outside closes the field. The field stays open
//! only for the selection that opened it. A mouse down on a link keeps the link, and the mouse
//! up opens it when no text is selected and `mind_editor::link::opens` allows it.

use std::sync::Arc;

use gpui_kit::base::input::InputState;
use mind_editor::{
    format,
    link::{address, opens, page_of},
};

use super::{format_bar::over_text, *};
use crate::{
    components::{
        OnClick,
        link_field::LinkField,
        popup_side::{Align, PopupSide},
    },
    containers::rename_popover::focus_once,
    theme::{LINK_FIELD_HEIGHT, SPACE},
};

/// The state of the links of the editor.
#[derive(Default)]
pub(super) struct Links {
    /// The link field, while it is open.
    edit: Option<LinkEdit>,
    /// The link under the mouse down, until the mouse up.
    pressed: Option<Arc<str>>,
    /// The block with the link that the pointer is on, which shows the hand pointer.
    hover: Option<usize>,
}

impl Links {
    /// True while the link field is open.
    pub(super) fn editing(&self) -> bool {
        self.edit.is_some()
    }

    /// True when the pointer is on a link in block `block`.
    pub(super) fn hand(&self, block: usize) -> bool {
        self.hover == Some(block)
    }
}

/// The open link field.
struct LinkEdit {
    /// The selection that the field gives the link.
    selection: Selection,
    /// The input of the address.
    input: Entity<InputState>,
    /// True when the selected text had a link, thus the field shows "Remove link".
    had_link: bool,
    /// True until the input gets the focus.
    needs_focus: Rc<Cell<bool>>,
    /// The listener for the input.
    _events: Subscription,
}

impl EditorView {
    /// Opens the link field for the selected text, with the address of its link. With no
    /// selected text that can show styles, it does nothing.
    pub(super) fn open_link_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self
            .selection
            .filter(|selection| !selection.is_empty() && self.focus.is_focused(window))
        else {
            return;
        };
        let document = self.note.read(cx).document();
        if format::active_marks(document, selection).is_none() {
            return;
        }
        let link = format::link(document, selection);
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Paste or type a link")
                .default_value(link.as_deref().unwrap_or_default().to_owned())
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => {
                    let typed = input.read(cx).value().to_string();
                    this.set_link(address(&typed).map(Arc::from), window, cx);
                }
                // A click outside closes the field.
                InputEvent::Blur => {
                    this.links.edit = None;
                    cx.notify();
                }
                _ => {}
            }
        });
        self.links.edit = Some(LinkEdit {
            selection,
            input,
            had_link: link.is_some(),
            needs_focus: Rc::new(Cell::new(true)),
            _events: events,
        });
        cx.notify();
    }

    /// Gives the text of the link field the link `link`, or removes its link, closes the
    /// field, and gives the focus back to the text.
    fn set_link(&mut self, link: Option<Arc<str>>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.links.edit.take() else {
            return;
        };
        if let Some(op) = format::set_link(self.note.read(cx).document(), edit.selection, link) {
            self.apply(vec![op], cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The link field below the selected text, or `None` when it is closed. It closes when the
    /// selection changed or went off the screen. It must run before the view forgets the
    /// layouts of the last frame.
    pub(super) fn link_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self
            .links
            .edit
            .as_ref()
            .is_some_and(|edit| Some(edit.selection) != self.selection)
        {
            self.links.edit = None;
        }
        let edit = self.links.edit.as_ref()?;
        let Some(trigger) = self.selection_bounds(edit.selection) else {
            // The input has the focus, thus a field that is not on the screen would take the
            // keys. The text gets the focus back.
            self.links.edit = None;
            window.focus(&self.focus, cx);
            return None;
        };
        let side = PopupSide::within(
            trigger,
            Align::Left,
            LINK_FIELD_HEIGHT,
            self.list.viewport_bounds(),
            window,
        );
        let view = cx.weak_entity();
        let on_remove = edit.had_link.then(|| {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.set_link(None, window, cx));
            }) as OnClick
        });
        let field = div()
            // The input does not use Esc, and sends it up to this element.
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                this.links.edit = None;
                window.focus(&this.focus, cx);
                cx.notify();
            }))
            .child(LinkField {
                input: edit.input.clone(),
                on_remove,
            })
            .child(focus_once(&edit.input, &edit.needs_focus));
        Some(over_text(field, trigger, side, SPACE, cx))
    }

    /// The link of the character under `position` in block `block`, in the layout of the last
    /// frame. Code, such as a code block or the HTML of an artifact, shows no links.
    fn link_at(&self, block: usize, position: Point<Pixels>, cx: &App) -> Option<Arc<str>> {
        let layout = self.layouts.borrow().get(&block)?.clone();
        let data = &self.note.read(cx).document().blocks()[block];
        if data.kind().is_code() {
            return None;
        }
        // `Ok` only when the point is on a character, not after the end of a line.
        let index = layout.index_for_position(position).ok()?;
        data.spans().style_before(index + 1).link
    }

    /// Keeps the link under a plain click, which the mouse up opens.
    pub(super) fn press_link(&mut self, block: usize, event: &MouseDownEvent, cx: &App) {
        let plain = event.click_count == 1 && !event.modifiers.shift;
        self.links.pressed = plain
            .then(|| self.link_at(block, event.position, cx))
            .flatten();
    }

    /// Opens the link of the mouse down, when the click selected no text: a page in Mind, and
    /// another address in the browser.
    pub(super) fn release_link(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self.links.pressed.take() else {
            return;
        };
        if !self.selection.is_some_and(|selection| selection.is_empty()) {
            return;
        }
        if let Some(page) = page_of(&link) {
            self.open_linked_page(page.into(), cx);
        } else if opens(&link) {
            cx.open_url(&link);
        }
    }

    /// Shows the hand pointer while the pointer is on a link that a click opens.
    pub(super) fn hover_link(
        &mut self,
        block: usize,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let on_link = self
            .link_at(block, position, cx)
            .is_some_and(|link| opens(&link) || page_of(&link).is_some());
        let hover = on_link.then_some(block);
        if hover != self.links.hover {
            self.links.hover = hover;
            cx.notify();
        }
    }
}
