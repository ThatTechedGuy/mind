//! What: This file is responsible for the fields of a row that is open as a page. They are under the title of
//! the page, one on each line, and the user changes them there.
//! Why: a row is a page with fields. The user reads and changes them next to the text of the page, in a
//! tab or in the side peek.
//! How: the view shares the `OpenDatabase` with the views of the database, thus a change shows in both at
//! once, and has one Undo. Each value opens the same `ValueEditor` as a cell of a table. Tab in the title
//! of the page gives the keyboard to the first field. The arrows and Tab go from field to field, and ↑
//! or ⇧Tab in the first field goes back to the title. The page shows all the fields, also those that a view hides.

use gpui_kit::{
    MouseButton,
    assets::IconName,
    base::input::{Backspace, Enter, IndentInline, MoveDown, MoveUp, OutdentInline, Redo, Undo},
};
use mind_core::{Change, FieldKind};

use super::{
    cells::cell_of,
    grid::INPUT_CONTEXT,
    rows::{linked_pages, web_address},
    *,
};
use crate::{
    components::{
        controls::icon_button,
        database_cell::cell_content,
        row_field::{field_line, field_value, page_link},
        shown_title,
    },
    containers::value_editor::ValueOf,
    theme::{ICON_BUTTON, SPACE},
};

/// The fields of one row.
pub struct RowFields {
    /// The pages of the app, with the titles of the linked pages.
    library: Entity<Library>,
    /// The database of the row.
    database: Entity<OpenDatabase>,
    /// The row.
    row: PageId,
    /// The field with the keys, or `None` for the first one.
    active: Option<FieldId>,
    /// The editor of a value, while it is open.
    editor: Option<OpenEditor>,
    /// The keyboard focus of the fields.
    focus: FocusHandle,
    /// The listeners for the content and for the titles.
    _listeners: [Subscription; 2],
}

impl RowFields {
    /// Makes the fields of the row `row` of `database`.
    pub fn new(
        row: PageId,
        database: Entity<OpenDatabase>,
        library: Entity<Library>,
        cx: &mut Context<Self>,
    ) -> Self {
        let listeners = [
            cx.observe(&database, |_, _, cx| cx.notify()),
            cx.observe(&library, |_, _, cx| cx.notify()),
        ];
        Self {
            library,
            database,
            row,
            active: None,
            editor: None,
            focus: cx.focus_handle(),
            _listeners: listeners,
        }
    }

    /// The keyboard focus of the fields, for the title of the page.
    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// The fields of the page. The title is the title of the page itself.
    fn fields<'a>(&self, cx: &'a App) -> &'a [Field] {
        &self.database.read(cx).content().fields()[1..]
    }

    /// The field with the keys.
    fn active(&self, cx: &App) -> Option<FieldId> {
        let fields = self.fields(cx);
        let active = fields.iter().find(|field| Some(field.id) == self.active);
        active.or(fields.first()).map(|field| field.id)
    }

    /// Moves the keys by `by` fields. Above the first field, the key goes on to the title.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let (fields, active) = (self.fields(cx), self.active(cx));
        let index = fields.iter().position(|field| Some(field.id) == active);
        let next = index.and_then(|index| index.checked_add_signed(by));
        match next {
            None => cx.propagate(),
            Some(next) => {
                self.active = fields.get(next.min(fields.len() - 1)).map(|field| field.id);
                cx.notify();
            }
        }
    }

    /// Opens the editor of the value of the field `id`, or changes its checkbox.
    fn edit(&mut self, id: FieldId, window: &mut Window, cx: &mut Context<Self>) {
        self.active = Some(id);
        let Some(field) = self.database.read(cx).content().field(id).cloned() else {
            return;
        };
        if field.kind == FieldKind::Checkbox {
            window.focus(&self.focus, cx);
            let row = self.row;
            return self
                .database
                .update(cx, |database, cx| database.toggle_checkbox(row, id, cx));
        }
        self.editor = Some(OpenEditor::new(
            (self.library.clone(), self.database.clone()),
            (ValueOf::Row(self.row), &field, None),
            |this: &mut Self| &mut this.editor,
            |this, (lines, columns), window, cx| {
                window.focus(&this.focus, cx);
                this.step(lines + columns, cx);
            },
            window,
            cx,
        ));
        cx.notify();
    }

    /// Clears the value of the active field.
    fn clear(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active(cx) {
            let row = self.row;
            self.database.update(cx, |database, cx| {
                if database.content().value(row, id).is_some() {
                    database.change(vec![Change::Value(row, id, None)], Vec::new(), cx);
                }
            });
        }
    }

    /// The value of `field`, which is field `index` of the page, or its editor.
    fn value(
        &self,
        index: usize,
        field: &Field,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let (id, cell) = (field.id, (self.row, field.id));
        let editor = self
            .editor
            .as_ref()
            .and_then(|open| open.at(ValueOf::Row(self.row), id));
        let edits = editor.is_some();
        let shown = match (editor, field.kind) {
            (Some(editor), _) => Some(editor.into_any_element()),
            (None, FieldKind::Relation(_)) => self.links(index, cell, cx),
            (None, _) => cell_of(content, tree, self.row, field)
                .map(|value| cell_content(value, palette, dark)),
        };
        let address =
            web_address(content, cell).filter(|_| field.kind == FieldKind::Link && !edits);
        let open = address.map(|address| {
            icon_button(
                ("row-field-open", index as u64),
                IconName::ArrowUpRight,
                ICON_BUTTON,
                palette,
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                cx.open_url(&address);
            })
            .test_support()
            .aria_label("Open the link")
        });
        let label = content.text(tree, self.row, field);
        let active = !edits && self.active(cx) == Some(id) && self.focus.is_focused(window);
        field_value(("row-field", index as u64), shown, active, palette)
            .when(!edits, |this| {
                this.on_click(cx.listener(move |this, _, window, cx| this.edit(id, window, cx)))
            })
            .children(open)
            .test_support()
            .aria_label(label)
            .into_any_element()
    }

    /// The titles of the pages that `cell` links to. A click on one opens it. `None` when there are none.
    fn links(&self, index: usize, cell: CellId, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Theme::global(cx).palette();
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let links: Vec<_> = linked_pages(content, tree, cell)
            .enumerate()
            .map(|(place, page)| {
                let id = SharedString::from(format!("row-field-page-{index}-{place}"));
                let title = shown_title(page.title()).to_owned();
                let page = page.clone();
                page_link(id, title.clone().into(), palette)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        // The click must not also open the editor of the value.
                        cx.stop_propagation();
                        cx.emit(DatabaseViewEvent::OpenInSidePeek(page.clone()));
                    }))
                    .test_support()
                    .aria_label(title)
            })
            .collect();
        let line = div().flex().gap(SPACE).min_w_0().overflow_hidden();
        (!links.is_empty()).then(|| line.children(links).into_any_element())
    }

    /// The listener of the action `A` that runs `run` only while the fields have the focus. The editor of
    /// a value sends the keys that it does not use up to the fields.
    fn in_fields<A: 'static>(
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(
            move |this, _: &A, window, cx| match this.focus.is_focused(window) {
                true => run(this, window, cx),
                false => cx.propagate(),
            },
        )
    }
}

// Lets the tabs open the pages that the fields link to.
impl EventEmitter<DatabaseViewEvent> for RowFields {}

impl Render for RowFields {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let (palette, font) = (theme.palette(), theme.fonts().ui);
        let fields = self.fields(cx).to_vec();
        let lines: Vec<_> = (fields.into_iter().enumerate())
            .map(|(index, field)| {
                let value = self.value(index, &field, window, cx);
                field_line(field.name.into(), field.kind, value, palette)
            })
            .collect();
        div()
            .id("row-fields")
            .w_full()
            .flex()
            .flex_col()
            .font_family(font)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_primary)
            .key_context(INPUT_CONTEXT)
            .track_focus(&self.focus)
            // A press on the fields must not start a selection of blocks.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(Self::in_fields::<MoveUp>(cx, |this, _, cx| {
                this.step(-1, cx)
            }))
            .on_action(Self::in_fields::<MoveDown>(cx, |this, _, cx| {
                this.step(1, cx)
            }))
            .on_action(Self::in_fields::<OutdentInline>(cx, |this, _, cx| {
                this.step(-1, cx)
            }))
            .on_action(Self::in_fields::<IndentInline>(cx, |this, _, cx| {
                this.step(1, cx)
            }))
            .on_action(Self::in_fields::<Enter>(cx, |this, window, cx| {
                if let Some(id) = this.active(cx) {
                    this.edit(id, window, cx);
                }
            }))
            .on_action(Self::in_fields::<Backspace>(cx, |this, _, cx| {
                this.clear(cx)
            }))
            .on_action(Self::in_fields::<Undo>(cx, |this, _, cx| {
                this.database
                    .update(cx, |database, cx| database.undo(false, cx));
            }))
            .on_action(Self::in_fields::<Redo>(cx, |this, _, cx| {
                this.database
                    .update(cx, |database, cx| database.undo(true, cx));
            }))
            .children(lines)
            .test_support()
    }
}
