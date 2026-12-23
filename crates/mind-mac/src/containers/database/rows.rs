//! What: This file is responsible for what the user does with whole rows: add a row, open it as a page, open
//! what a cell links to, and move rows to the Trash.
//! Why: a row is a page, thus the user opens it and puts it in the Trash as a page.
//! How: the open database makes the row and moves the rows to the Trash, thus both have Undo. The view
//! asks the tabs to show a page with a `DatabaseViewEvent`. A web link opens only when its address is
//! one that a note also opens.

use gpui_kit::{assets::IconName, component::menu::PopupMenuItem};
use mind_core::{FieldKind, PageTree};
use mind_editor::link;

use super::{grid::tell, *};
use crate::components::{controls::trash_item, shown_title};

/// The address that the web link in `cell` opens, or `None` when Mind does not open it.
pub(super) fn web_address(content: &DatabaseContent, (row, field): CellId) -> Option<String> {
    match content.value(row, field)? {
        Value::Text(text) => link::address(text).filter(|address| link::opens(address)),
        Value::Number(_)
        | Value::Choices(_)
        | Value::Date(_)
        | Value::Checked
        | Value::Pages(_) => None,
    }
}

/// The pages that `cell` links to, without those in the Trash.
pub(super) fn linked_pages<'a>(
    content: &'a DatabaseContent,
    tree: &'a PageTree,
    (row, field): CellId,
) -> impl Iterator<Item = &'a Page> {
    let ids = match content.value(row, field) {
        Some(Value::Pages(ids)) => ids.as_slice(),
        _ => &[],
    };
    ids.iter().filter_map(|&id| tree.page(id))
}

/// What the button at the end of a value of the type `kind` opens: its icon and its label. `None` when
/// the value has nothing to open. The title opens the row itself.
pub(super) fn opens(
    content: &DatabaseContent,
    tree: &PageTree,
    cell: CellId,
    kind: FieldKind,
) -> Option<(IconName, &'static str)> {
    match kind {
        FieldKind::Title => Some((IconName::Maximize2, "Open the row as a page")),
        FieldKind::Link => {
            web_address(content, cell)?;
            Some((IconName::ArrowUpRight, "Open the link"))
        }
        FieldKind::Relation(_) => {
            linked_pages(content, tree, cell).next()?;
            Some((IconName::ArrowUpRight, "Open the page"))
        }
        FieldKind::Text
        | FieldKind::Number
        | FieldKind::Choice
        | FieldKind::Choices
        | FieldKind::Date
        | FieldKind::Checkbox => None,
    }
}

impl DatabaseView {
    /// Opens what `cell` of the type `kind` links to. With many pages, a menu asks which.
    pub(super) fn open_value(
        &mut self,
        cell: CellId,
        kind: FieldKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match kind {
            FieldKind::Title => self.open_row(cell.0, cx),
            FieldKind::Link => {
                if let Some(address) = web_address(self.database.read(cx).content(), cell) {
                    cx.open_url(&address);
                }
            }
            FieldKind::Relation(_) => self.open_linked(cell, window, cx),
            // `opens` gives these no button.
            FieldKind::Text
            | FieldKind::Number
            | FieldKind::Choice
            | FieldKind::Choices
            | FieldKind::Date
            | FieldKind::Checkbox => {}
        }
    }

    /// Adds an empty row to the group at `group` of the view, with the values that keep it in the view.
    /// Then its title opens, thus the user can type it at once.
    pub(super) fn add_row(&mut self, group: usize, window: &mut Window, cx: &mut Context<Self>) {
        let group: Option<Value> = self.groups.get(group).and_then(|group| group.value.clone());
        let content = self.database.read(cx).content();
        let title = content.fields()[0].id;
        let values = content.new_row_values(self.view(content), group.as_ref());
        let (view, window) = (cx.weak_entity(), window.window_handle());
        self.database.update(cx, |database, cx| {
            database.add_row("", values, cx, move |row, cx| {
                // This fails only when the window is gone. The row stays in the database.
                let _ = window.update(cx, |_, window, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.refresh(cx);
                        if this.shows(row) {
                            return this.open_cell((row, title), None, window, cx);
                        }
                        // Such as a filter for the numbers over 7: the new row has no number.
                        let detail = "The filters of this view hide it. Another view can show it.";
                        tell("Mind added an empty row", detail, window, cx);
                    });
                });
            });
        });
    }

    /// Whether the view shows the row `row`, on or off the screen.
    fn shows(&self, row: PageId) -> bool {
        self.groups.iter().any(|group| group.rows.contains(&row))
    }

    /// Asks the tabs to show the row `row` as a page, next to the database.
    pub(super) fn open_row(&mut self, row: PageId, cx: &mut Context<Self>) {
        if let Some(page) = self.library.read(cx).page(row).cloned() {
            cx.emit(DatabaseViewEvent::OpenInSidePeek(page));
        }
    }

    /// Opens the page that `cell` links to, next to the database. With many pages, a menu asks which.
    fn open_linked(&mut self, cell: CellId, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let tree = self.library.read(cx).tree();
        let pages: Vec<(PageId, String)> = linked_pages(content, tree, cell)
            .map(|page| (page.id(), shown_title(page.title()).to_owned()))
            .collect();
        if let [(page, _)] = pages[..] {
            return self.open_row(page, cx);
        }
        let items: Vec<PopupMenuItem> = pages
            .into_iter()
            .map(|(page, title)| {
                let open = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.open_row(page, cx);
                };
                Self::item(title, IconName::FileText, open, cx)
            })
            .collect();
        self.open_items(None, vec![items], window, cx);
    }

    /// Opens the menu of the row `row`, after a right click on its cell of `field`. When the row is one
    /// of the selected rows, the menu moves all of them to the Trash.
    pub(super) fn open_row_menu(
        &mut self,
        (row, field): CellId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut rows = self.selected_rows(cx);
        if !rows.contains(&row) {
            self.select((row, field), false, window, cx);
            rows = vec![row];
        }
        let open = Self::item(
            "Open",
            IconName::FileText,
            move |this, _, cx| {
                if let Some(page) = this.library.read(cx).page(row).cloned() {
                    cx.emit(DatabaseViewEvent::Open(page));
                }
            },
            cx,
        );
        let peek = Self::item(
            "Open in side peek",
            IconName::PanelRight,
            move |this, _, cx| this.open_row(row, cx),
            cx,
        );
        let view = cx.weak_entity();
        let trash = trash_item(Theme::global(cx).palette(), move |_, _, cx| {
            let _ = view.update(cx, |this, cx| {
                this.selection = None;
                let rows = rows.clone();
                this.database
                    .update(cx, |database, cx| database.trash_rows(rows, cx));
            });
        });
        self.open_items(None, vec![vec![open, peek], vec![trash]], window, cx);
    }
}
