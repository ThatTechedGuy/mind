//! What: This file is responsible for the Trash screen. The panel lists the pages in the Trash, finds
//! them by title, takes them out, and deletes them for ever.
//! Why: Undo takes back only the last step. After it, this screen is the only way back for a page, and
//! the only way to remove a page before its 30 days end.
//! How: the database gives one row for each step, thus a page and the pages that went with it, or a
//! database and its rows, are one row. Restore and "Delete for ever" go to the library, which tells all
//! the windows, and each open Trash screen then loads its rows again. A delete asks first.

use std::{ops::Range, rc::Rc, time::SystemTime};

use gpui_kit::{
    AnyElement, App, Context, Entity, PromptLevel, SharedString, Subscription, TestSupportExt as _,
    UniformListScrollHandle, Window,
    assets::IconName,
    base::input::{InputEvent, InputState},
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    uniform_list,
};
use mind_core::{TRASH_DAYS, TrashedPage};

use crate::{
    components::{
        controls::{destructive, modal_panel},
        page_row::page_icon,
        panel_row::PanelRow,
        scroll_fades::scroll_fades,
        search_parts::SearchField,
        shown_title,
        wait_message::WaitMessage,
    },
    containers::{
        load::{Load, Wait},
        panel::{panel_backdrop, panel_header},
    },
    services::library::{Library, LibraryEvent},
    theme::{BORDER, SPACE, SPACE_L, SPACE_XS, TEXT_SMALL, Theme},
};

/// The Trash screen.
pub struct Trash {
    /// The notes of the app.
    library: Entity<Library>,
    /// The search field.
    input: Entity<InputState>,
    /// The rows that match the search text.
    rows: Vec<TrashedPage>,
    /// Whether the database gave the rows one time. Before it, an empty list says nothing.
    loaded: bool,
    /// The load of the rows.
    load: Load,
    /// The scroll position of the rows.
    scroll: UniformListScrollHandle,
    /// The listener for changes of the search text.
    _input_events: Subscription,
    /// The listener for pages that go to the Trash or leave it, also in another window.
    _library: Subscription,
}

impl Trash {
    /// Makes the screen, focuses its search field, and loads the rows.
    pub fn new(library: Entity<Library>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search the Trash"));
        input.update(cx, |input, cx| input.focus(window, cx));
        let input_events = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::Change = event {
                this.find(window, cx);
            }
        });
        let events = cx.subscribe_in(&library, window, |this, _, event, window, cx| match event {
            LibraryEvent::Trashed(_)
            | LibraryEvent::Restored
            | LibraryEvent::Deleted
            | LibraryEvent::Reloaded(_) => {
                this.find(window, cx);
            }
            LibraryEvent::Renamed(..)
            | LibraryEvent::Moved
            | LibraryEvent::FavouriteMoved
            | LibraryEvent::NoteSaved
            | LibraryEvent::AssistantChanged(_) => {}
        });
        let mut this = Self {
            library,
            input,
            rows: Vec::new(),
            loaded: false,
            load: Load::default(),
            scroll: UniformListScrollHandle::new(),
            _input_events: input_events,
            _library: events,
        };
        this.find(window, cx);
        this
    }

    /// Loads the rows that match the search text. The old rows stay until the new ones come.
    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.library.read(cx).trashed(&self.input.read(cx).value());
        self.load.start(
            rows,
            "Mind could not load the Trash",
            |this: &mut Self| &mut this.load,
            |this, rows, _, _| {
                this.rows = rows;
                this.loaded = true;
            },
            window,
            cx,
        );
        cx.notify();
    }

    /// Takes the pages of the row at `index` out of the Trash.
    fn restore(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let ids = row.step().to_vec();
        self.library
            .update(cx, |library, cx| library.restore_trashed(ids, cx));
    }

    /// Asks the user, and then deletes the page of the row at `index`, with the pages inside it.
    fn delete(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let (id, title) = (row.page().id(), shown_title(row.page().title()));
        let message = match row.inside() {
            0 => format!("Delete “{title}” for ever?"),
            count => format!("Delete “{title}” and {} for ever?", pages_inside(count)),
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &message,
            Some("You cannot undo this."),
            &["Delete for ever", "Cancel"],
            cx,
        );
        let library = self.library.clone();
        cx.spawn(async move |_, cx| {
            if answer.await == Ok(0) {
                library.update(cx, |library, cx| library.delete(id, cx));
            }
        })
        .detach();
    }

    /// The rows in `range`. The list calls it only for the rows on the screen.
    fn row_elements(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = SystemTime::now();
        range
            .map(|index| {
                let row = &self.rows[index];
                let button = |id: &'static str, icon, tooltip| {
                    Button::new((id, index as u64))
                        .small()
                        .icon(icon)
                        .tooltip(tooltip)
                };
                let buttons = div()
                    .flex_none()
                    .flex()
                    .gap(SPACE_XS)
                    .child(
                        button("trash-restore", IconName::Undo2, "Restore")
                            .ghost()
                            .on_click(cx.listener(move |this, _, _, cx| this.restore(index, cx))),
                    )
                    .child(
                        button("trash-delete", IconName::Trash, "Delete for ever")
                            .custom(destructive(cx))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.delete(index, window, cx);
                            })),
                    );
                PanelRow {
                    id: ("trash-row", index as u64).into(),
                    icon: Some(page_icon(row.page(), ("trash-icon", index as u64))),
                    text: shown_title(row.page().title()).to_owned().into(),
                    detail: detail(row, now),
                    end: Some(buttons.into_any_element()),
                    select: None,
                    tooltip: None,
                }
                .into_any_element()
            })
            .collect()
    }

    /// The text in the place of the rows, when there are none.
    fn message(&self, cx: &mut Context<Self>) -> Option<WaitMessage> {
        if !self.rows.is_empty() {
            return None;
        }
        let text = match self.load.wait {
            Wait::Failed => "The Trash did not load.",
            Wait::Loading => "Loading…",
            Wait::Nothing if !self.loaded => return None,
            Wait::Nothing if self.input.read(cx).value().trim().is_empty() => "The Trash is empty.",
            Wait::Nothing => "No results",
        };
        let view = cx.weak_entity();
        Some(WaitMessage {
            id: "trash-message",
            text: text.into(),
            again: (self.load.wait == Wait::Failed).then(|| {
                let find = move |window: &mut Window, cx: &mut App| {
                    let _ = view.update(cx, |this, cx| this.find(window, cx));
                };
                ("trash-load-again", Rc::new(find) as _)
            }),
        })
    }
}

/// "1 page inside it", "3 pages inside it".
fn pages_inside(count: usize) -> String {
    match count {
        1 => "1 page inside it".to_owned(),
        _ => format!("{count} pages inside it"),
    }
}

/// The second line of a row: the days that are left, the pages that a delete also deletes, and the page
/// inside it that the search found.
fn detail(row: &TrashedPage, now: SystemTime) -> SharedString {
    let mut parts = vec![match row.days_left(now) {
        1 => "1 day left".to_owned(),
        days => format!("{days} days left"),
    }];
    if row.inside() > 0 {
        parts.push(pages_inside(row.inside()));
    }
    parts.extend(row.found().map(|title| format!("found “{title}”")));
    parts.join(" · ").into()
}

impl Render for Trash {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        panel_backdrop("trash-backdrop", palette).child(
            modal_panel("trash", palette)
                .flex_col()
                .child(panel_header("Trash", "trash-close", palette))
                .child(
                    div()
                        .border_y(BORDER)
                        .border_color(palette.divider)
                        .child(SearchField {
                            input: self.input.clone(),
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .child(
                            uniform_list(
                                "trash-rows",
                                self.rows.len(),
                                cx.processor(|this, range, _, cx| this.row_elements(range, cx)),
                            )
                            .track_scroll(&self.scroll)
                            .size_full()
                            .px(SPACE),
                        )
                        .child(scroll_fades(&self.scroll, palette.bg_elevated))
                        .children(
                            self.message(cx)
                                .map(|message| div().absolute().inset_0().child(message)),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .px(SPACE_L)
                        .py(SPACE)
                        .border_t(BORDER)
                        .border_color(palette.divider)
                        .text_size(TEXT_SMALL)
                        .text_color(palette.content_secondary)
                        .child(format!(
                            "Mind deletes a page for ever after {TRASH_DAYS} days in the Trash."
                        )),
                )
                .test_support(),
        )
    }
}
