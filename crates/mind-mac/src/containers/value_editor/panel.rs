//! What: This file is responsible for the drawing of the parts under the input of an open value: the list
//! of the options, the change of a choice, the calendar, and the message about a text that does not fit.
//! Why: the parts float over the rows below the value, and must stay in the window.
//! In a list, the input has the text that the user looks for, thus the value itself shows in front of it.
//! How: `panel_view` gives a function that draws the part on the side of the input with room for it. A
//! press on a part does not take the keyboard from the input, thus the edit stays open. The list draws
//! only the options on the screen, because a linked database can have 10,000 rows.

use std::{ops::Range, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, Div, MouseButton, Stateful, anchored, assets::IconName,
    base::POPUP_PRIORITY, component::calendar::Calendar, deferred, relative, uniform_list,
};
use mind_core::PickOption;
use mind_editor::{Colour, format::Paint};

use super::{picks::ChoiceEdit, *};
use crate::{
    components::{
        OnPick,
        colour_menu::fill_row,
        controls::{ShowOnHover as _, field_box, floating_panel, icon_button},
        database_cell::{cell_content, choice_chip},
        option_row::{OPTION_GROUP, option_row},
        popup_side::PopupSide,
        shown_title,
    },
    containers::value_content::{cell_of, group_of},
    theme::{
        CALENDAR_WIDTH, CONTROL_HEIGHT, ICON_BUTTON, OPTION_LIST_ROWS, RED, ROW_HEIGHT, SPACE,
        SPACE_XS, TEXT_SMALL, VALUE_PANEL_WIDTH,
    },
};

/// The part of the width that the value in front of the text of a list can take. The user must also see the
/// text.
const PICKED_SHARE: f32 = 0.6;

/// Draws a part on its side of the input.
pub(super) type PanelView = Box<dyn FnOnce(PopupSide) -> AnyElement>;

impl ValueEditor {
    /// The value now, in front of the text of a list. `None` when it is empty, or when there is no list.
    pub(super) fn picked_view(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let Panel::List(_) = self.panel else {
            return None;
        };
        let theme = Theme::global(cx);
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let field = self.field(cx)?;
        let value = match self.of {
            ValueOf::Row(row) => cell_of(content, tree, row, field)?,
            ValueOf::Filter(..) => group_of(content, tree, field, Some(self.value(cx)?)),
        };
        Some(
            div()
                .id("value-picked")
                .flex_none()
                .max_w(relative(PICKED_SHARE))
                .overflow_hidden()
                .mr(SPACE_XS)
                .child(cell_content(value, theme.palette(), theme.is_dark()))
                .test_support()
                .aria_label(self.text(field, cx)),
        )
    }

    /// The part under the input, or `None` when there is none.
    pub(super) fn panel_view(&self, cx: &mut Context<Self>) -> Option<PanelView> {
        let palette = Theme::global(cx).palette();
        let part = if let Some(problem) = self.problem.clone() {
            floating_panel("value-problem", palette)
                .px(SPACE)
                .py(SPACE_XS)
                .text_size(TEXT_SMALL)
                .whitespace_nowrap()
                .child(problem)
        } else {
            match &self.panel {
                Panel::Text => return None,
                Panel::Day(calendar) => floating_panel("value-calendar", palette)
                    .child(Calendar::new(calendar).w(CALENDAR_WIDTH).border_0()),
                Panel::List(picks) => match &picks.choice {
                    Some(edit) => self.choice_view(edit, cx),
                    None => self.list_view(picks.options.len(), cx)?,
                },
            }
        };
        let margin = Theme::global(cx).to_px(SPACE);
        let part = part
            // The input keeps the keyboard. The parts of the panel must not take it either.
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .test_support()
            .aria_label(self.problem.clone().unwrap_or_default());
        Some(Box::new(move |side| {
            div()
                .absolute()
                .left_0()
                .map(|this| match side.anchor == Anchor::TopLeft {
                    true => this.top_full(),
                    false => this.bottom_full(),
                })
                .child(
                    deferred(
                        anchored()
                            .anchor(side.anchor)
                            .snap_to_window_with_margin(margin)
                            .child(part),
                    )
                    .with_priority(POPUP_PRIORITY),
                )
                .into_any_element()
        }))
    }

    /// The list of `count` options.
    fn list_view(&self, count: usize, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let Panel::List(picks) = &self.panel else {
            return None;
        };
        let palette = Theme::global(cx).palette();
        let panel = floating_panel("value-options", palette)
            .w(VALUE_PANEL_WIDTH)
            .p(SPACE_XS);
        if count == 0 {
            let hint = match self.field(cx)?.kind.has_choices() {
                true if matches!(self.of, ValueOf::Row(_)) => "Type a name to make a choice",
                true => "No choice has this name",
                false => "No page has this title",
            };
            return Some(
                panel
                    .px(SPACE)
                    .text_color(palette.content_tertiary)
                    .child(hint),
            );
        }
        let rows = count.min(OPTION_LIST_ROWS) as f32;
        Some(
            panel.child(
                uniform_list(
                    "value-option-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        range
                            .filter_map(|index| this.option_view(index, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&picks.scroll)
                .h(ROW_HEIGHT * rows),
            ),
        )
    }

    /// The option at `index` of the list.
    fn option_view(&self, index: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Panel::List(picks) = &self.panel else {
            return None;
        };
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let option = picks.options.get(index)?.clone();
        let content = self.database.read(cx).content();
        let (label, value) = match &option {
            PickOption::Choice(id) => {
                let choice = content.choice(*id)?;
                let chip = choice_chip(choice.name.clone().into(), choice.colour, palette, dark);
                (choice.name.clone(), chip)
            }
            PickOption::Page(id) => {
                let title = shown_title(self.library.read(cx).tree().page(*id)?.title());
                (title.to_owned(), div().truncate().child(title.to_owned()))
            }
            PickOption::New(name) => {
                let chip = choice_chip(name.clone().into(), Colour::Default, palette, dark);
                let line = div().flex().items_center().gap(SPACE).min_w_0();
                (format!("Make “{name}”"), line.child("Make").child(chip))
            }
        };
        let change = match (&option, self.of) {
            (PickOption::Choice(id), ValueOf::Row(_)) => Some(*id),
            _ => None,
        };
        let change = change.map(|id| {
            icon_button(
                ("value-option-edit", index as u64),
                IconName::Ellipsis,
                ICON_BUTTON,
                palette,
            )
            .show_on_hover(OPTION_GROUP)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.edit_choice(id, window, cx);
            }))
            .test_support()
            .aria_label("Change the choice")
        });
        let picked = option.is_in(self.value(cx));
        Some(
            option_row(
                ("value-option", index as u64),
                value,
                picks.active == Some(index),
                picked,
                palette,
            )
            .children(change)
            .on_click(cx.listener(move |this, _, window, cx| this.pick(&option, window, cx)))
            .test_support()
            .aria_label(label)
            .aria_selected(picked)
            .into_any_element(),
        )
    }

    /// The name and the colours of the choice that `edit` changes, and the button that removes it.
    fn choice_view(&self, edit: &ChoiceEdit, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        edit.input
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        let view = cx.weak_entity();
        let on_pick: OnPick<Paint> = Rc::new(move |paint, _, cx| {
            if let Paint::Highlight(colour) = paint {
                let _ = view.update(cx, |this, cx| this.save_choice(Some(colour), cx));
            }
        });
        floating_panel("value-choice", palette)
            .w(VALUE_PANEL_WIDTH)
            .p(SPACE_XS)
            .flex()
            .flex_col()
            .gap(SPACE_XS)
            // The input of the name sends Enter and Esc up. They go back to the list, and not further.
            .on_action(cx.listener(|this, _: &Enter, window, cx| {
                cx.stop_propagation();
                this.save_choice(None, cx);
                this.close_choice(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.close_choice(window, cx);
            }))
            .child(
                field_box("value-choice-name", palette)
                    .h(CONTROL_HEIGHT)
                    .bg(palette.bg_base)
                    .child(edit.input.clone())
                    .test_support()
                    .aria_label(edit.input.read(cx).value().to_string()),
            )
            .child(fill_row(true, &on_pick, palette, dark))
            .child(
                option_row(
                    "value-choice-remove",
                    div().text_color(RED).child("Delete choice"),
                    false,
                    false,
                    palette,
                )
                .on_click(cx.listener(|this, _, window, cx| this.remove_choice(window, cx)))
                .test_support(),
            )
    }
}
