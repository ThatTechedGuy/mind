//! What: This file is responsible for the rows of the sidebar. They are the favourites and the
//! newest private notes.
//! Why: each row has the same menu, rename popover, and clicks, in both sections.
//! How: methods of `Sidebar` that make the elements of the rows from the library.

use std::{ops::Range, rc::Rc};

use gpui_kit::{AnyElement, Context, SharedString, TestSupportExt as _, div, prelude::*};
use mind_core::Page;

use super::{Section, Sidebar, SidebarEvent, shown};
use crate::{
    components::{
        OnClick,
        page_row::page_icon,
        shown_title,
        sidebar_parts::{NoteRow, favourites_header, view_all_row},
    },
    theme::{SPACE, Theme},
};

impl Sidebar {
    /// Makes the rows in `range`: the rows of the notes, and "View all" after the last one.
    /// The list calls it only for the rows on the screen.
    pub(super) fn rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let notes = shown(self.library.read(cx).pages().len());
        let view_all = (range.end > notes.len()).then(|| {
            view_all_row(
                Theme::global(cx).palette(),
                cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::OpenLibrary)),
            )
        });
        let range = range.start..range.end.min(notes.len());
        // A clone of the visible rows only, thus the rows below can borrow `cx`.
        let pages = self.library.read(cx).pages()[notes][range.clone()].to_vec();
        pages
            .into_iter()
            .zip(range)
            .map(|(page, index)| self.row(page, Section::Private, index, cx))
            .chain(view_all)
            .collect()
    }

    /// The "Favourites" header and one row for each favourite, in the order that the user
    /// added them.
    // shortcut: these rows are not in a virtual list, thus all of them draw and they can push
    // the list down out of view; move them into the list if users keep many favourites.
    pub(super) fn favourites(&self, favourites: Vec<Page>, cx: &mut Context<Self>) -> AnyElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("favourites")
            .flex_none()
            // Space between the last favourite and the "Private" header.
            .mb(SPACE)
            .child(favourites_header(palette))
            .children(
                favourites
                    .into_iter()
                    .enumerate()
                    .map(|(index, page)| self.row(page, Section::Favourites, index, cx)),
            )
            // Lets the tests find the section.
            .test_support()
            .into_any_element()
    }

    /// Makes the row of `page` at `index` in `section`.
    pub(super) fn row(
        &self,
        page: Page,
        section: Section,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (row_id, _) = section.ids();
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
        let group = SharedString::from(format!("{row_id}-{index}"));
        let menu_button = self.menu_button(index, id, section, &group, cx);
        // The tests read the icon of a row from the label of this element.
        let icon_id = match section {
            Section::Favourites => "favourite-row-icon",
            Section::Private => "page-row-icon",
        };
        let icon = page_icon(&page, (icon_id, index as u64));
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
            id: (row_id, index),
            group,
            icon,
            title,
            selected,
            open_above,
            rename,
            menu_button,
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
}
