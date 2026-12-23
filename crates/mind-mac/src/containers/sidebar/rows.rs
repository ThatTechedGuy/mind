//! What: This file is responsible for the rows of the sidebar. They are the favourites with the
//! notes inside them, the tree of the notes, and the headers of the two sections.
//! Why: each row has the same parts, menu, rename popover, and clicks, in both sections.
//! How: methods of `Sidebar` that make the elements of the rows from the library. A row has an
//! indent, a chevron when it has pages inside, and a `+` button.

use std::{ops::Range, rc::Rc};

use gpui_kit::{AnyElement, ClickEvent, Context, ElementId, SharedString, prelude::*};
use mind_core::{Page, TreeRow};

use super::{
    Section, Sidebar, SidebarEvent,
    items::{Item, Items},
};
use crate::{
    components::{
        OnClick,
        page_row::page_icon,
        shown_title,
        sidebar_parts::{DraggedPage, NoteRow, TreePart, favourites_header, private_header},
    },
    theme::Theme,
};

impl Sidebar {
    /// Makes the items of the list in `range`. The list calls it only for the items on the screen.
    pub(super) fn items(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let items = Items::new(self.library.read(cx));
        range
            .filter_map(|index| match items.at(index) {
                Item::FavouritesHeader => {
                    Some(favourites_header(Theme::global(cx).palette()).into_any_element())
                }
                Item::PrivateHeader => {
                    let on_create = cx.listener(|sidebar: &mut Self, _: &ClickEvent, _, cx| {
                        sidebar.create_page(None, Section::Private, cx);
                    });
                    let on_create_database =
                        cx.listener(|sidebar: &mut Self, _: &ClickEvent, _, cx| {
                            sidebar.create_database(cx);
                        });
                    let palette = Theme::global(cx).palette();
                    let header = private_header(palette, on_create, on_create_database);
                    Some(header.into_any_element())
                }
                Item::Favourite(row) => {
                    let library = self.library.read(cx);
                    let favourite = library.favourite_rows().favourite_of(row)?;
                    let tree = library.favourite_rows().rows()[row];
                    let page = library.page(tree.id)?.clone();
                    Some(self.row(page, Section::Favourite(favourite), row, tree, cx))
                }
                Item::Private(row) => {
                    let library = self.library.read(cx);
                    let tree = library.rows()[row];
                    let page = library.page(tree.id)?.clone();
                    Some(self.row(page, Section::Private, row, tree, cx))
                }
            })
            .collect()
    }

    /// Makes the row of `page` at `index` in the rows of `section`. `tree` has its depth, and whether
    /// it is open.
    fn row(
        &self,
        page: Page,
        section: Section,
        index: usize,
        tree: TreeRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ids = section.ids();
        let id = page.id();
        // As in Notion, a note with no title shows "Untitled".
        let title = shown_title(page.title()).to_owned();
        let selected = self.open == Some(id);
        // The row keeps the hover colour while its menu or its rename popover is open.
        let open_above = self
            .menu
            .as_ref()
            .is_some_and(|menu| menu.key == (id, section))
            || self
                .popover
                .as_ref()
                .is_some_and(|popover| popover.key == (id, section));
        // Each row is its own group, thus its `…` button shows while the pointer is on this row.
        let group = SharedString::from(format!("{}-{index}", ids.row));
        let menu_button = self.menu_button(index, id, section, &group, cx);
        let icon = page_icon(&page, (ids.icon, index as u64));
        let sidebar = cx.entity().downgrade();
        let rename = self
            .rename
            .as_ref()
            .filter(|rename| rename.id == id && rename.section == section)
            .map(|rename| {
                let on_escape: OnClick = Rc::new({
                    let sidebar = sidebar.clone();
                    move |_, cx| {
                        let _ = sidebar.update(cx, |sidebar, cx| sidebar.cancel_rename(cx));
                    }
                });
                (rename.input.clone(), on_escape)
            });
        let row = NoteRow {
            ids,
            index,
            group,
            icon,
            title,
            selected,
            open_above,
            rename,
            menu_button,
            tree: self.tree_part(tree, section, cx),
            // The main window opens the note, then selects its row.
            on_open: Rc::new({
                let sidebar = sidebar.clone();
                move |_, cx| {
                    let page = page.clone();
                    let _ = sidebar.update(cx, |_, cx| cx.emit(SidebarEvent::Open(page)));
                }
            }),
            on_rename: Rc::new(move |window, cx| {
                let _ = sidebar.update(cx, |sidebar, cx| {
                    sidebar.start_rename(id, section, window, cx);
                });
            }),
        }
        .into_any_element();
        self.with_rename_popover(row, index, id, section, cx)
    }

    /// The parts of a row that come from the tree. A click on its chevron opens or closes the page
    /// in `section`, and a click on its `+` button makes a page inside it. A drag of a row under
    /// "Private" moves the page, and a drag of a favourite changes the order of the favourites. The
    /// pages inside a favourite do not move there, because the tree under "Private" is their place.
    fn tree_part(&self, row: TreeRow, section: Section, cx: &mut Context<Self>) -> TreePart {
        let (id, sidebar) = (row.id, cx.entity().downgrade());
        let library = self.library.downgrade();
        TreePart {
            key: ElementId::Uuid(id.into()),
            depth: row.depth,
            open: row.open,
            on_toggle: Rc::new(move |_, cx| {
                let _ = library.update(cx, |library, cx| library.toggle(id, section, cx));
            }),
            on_add: Rc::new(move |_, cx| {
                let _ =
                    sidebar.update(cx, |sidebar, cx| sidebar.create_page(Some(id), section, cx));
            }),
            drag: match section {
                Section::Favourite(favourite) => (favourite == id).then_some(true),
                Section::Private => Some(false),
            }
            .map(|favourite| DraggedPage {
                view: cx.entity_id(),
                page: id,
                favourite,
            }),
            dragged: self
                .drag
                .as_ref()
                .is_some_and(|drag| (drag.page, drag.section) == (id, section)),
        }
    }
}
