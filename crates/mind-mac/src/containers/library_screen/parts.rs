//! What: This file is responsible for the parts of the Library screen. They are the rows of the
//! table, the section tabs, the toolbar, and the table.
//! Why: each part is a component, thus the view gives it the data and the callbacks.
//! How: methods of `LibraryScreen` that make the props of each component.

use super::*;

impl LibraryScreen {
    /// Makes the rows in `range`. The table calls it only for the rows on the screen.
    pub(super) fn row_elements(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let palette = Theme::global(cx).palette();
        let now = SystemTime::now();
        let view = cx.entity().downgrade();
        let selecting = !self.selected.is_empty();
        self.list.rows[range.clone()]
            .iter()
            .zip(range)
            .map(|(row, index)| {
                let id = row.page().id();
                let menu = self
                    .menu
                    .as_ref()
                    .filter(|menu| menu.key == id)
                    .map(|menu| (&menu.menu, menu.side));
                let popover = self.popover.as_ref().filter(|popover| popover.key == id);
                let menu_button = page_menu::menu_button(
                    ("library-row-menu", index as u64),
                    index,
                    &row_group(index),
                    menu,
                    Self::callback(cx, move |this, window, cx| this.open_menu(id, window, cx)),
                    cx,
                );
                let page = row.page().clone();
                let open = view.clone();
                let element = library_row(LibraryRow {
                    row,
                    index,
                    now,
                    palette,
                    checked: self.selected.contains(&id),
                    selecting,
                    dates: self.dates.get(),
                    menu_open: menu.is_some()
                        || popover.is_some()
                        || self
                            .pointer_menu
                            .as_ref()
                            .is_some_and(|open| open.key == id),
                    menu_button,
                    on_context_menu: Self::callback(cx, move |this, window, cx| {
                        this.open_pointer_menu(id, window, cx)
                    }),
                    on_open: Rc::new(move |_, cx| {
                        let _ = open.update(cx, |_, cx| {
                            cx.emit(LibraryScreenEvent::Open(page.clone()));
                        });
                    }),
                    on_check: Self::callback(cx, move |this, _, cx| this.toggle(id, cx)),
                });
                match popover {
                    Some(popover) => {
                        popover.wrap(element, ("library-rename-popover", index as u64), cx)
                    }
                    None => element,
                }
            })
            .collect()
    }

    /// The tabs Recents, Favorites, and Private.
    pub(super) fn section_tabs(&self, cx: &mut Context<Self>) -> SectionTabs {
        let view = cx.entity().downgrade();
        SectionTabs {
            tabs: Section::ALL
                .into_iter()
                .map(|section| {
                    let view = view.clone();
                    SectionTab {
                        label: section.label(),
                        icon: section.icon(),
                        selected: section == self.section,
                        on_select: Rc::new(move |_, cx| {
                            Self::refine(&view, cx, |this| this.section = section);
                        }),
                    }
                })
                .collect(),
        }
    }

    /// The search field, Sort, and Filter. A pick in a menu changes the query.
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> LibraryToolbar {
        let view = cx.entity().downgrade();
        let (sort, date) = (view.clone(), view);
        LibraryToolbar {
            search: self.search.clone(),
            order: self.query(cx).order,
            picked_order: self.order,
            recents: self.section == Section::Recents,
            date: self.date,
            on_sort: Rc::new(move |order, _, cx| {
                Self::refine(&sort, cx, |this| this.order = Some(order));
            }),
            on_date: Rc::new(move |choice, _, cx| {
                Self::refine(&date, cx, |this| this.date = choice);
            }),
        }
    }

    /// The table: its header, and its rows or a line of text when it has no rows.
    pub(super) fn table(&self, cx: &mut Context<Self>) -> LibraryTable {
        let order = self.query(cx).order;
        let view = cx.entity().downgrade();
        let palette = Theme::global(cx).palette();
        let body = if !self.list.rows.is_empty() {
            TableBody::Rows(
                div()
                    .size_full()
                    .relative()
                    .child(
                        // `processor` lets the table call `row_elements` on this view when it
                        // draws. One item more than the rows: the space after the last row.
                        uniform_list(
                            "library-rows",
                            self.list.rows.len() + 1,
                            cx.processor(|this, range: Range<usize>, _, cx| {
                                let count = this.list.rows.len();
                                if range.end + LOAD_AHEAD >= count {
                                    this.load_more(cx);
                                }
                                let mut rows =
                                    this.row_elements(range.start..range.end.min(count), cx);
                                if range.end > count {
                                    rows.push(end_space());
                                }
                                rows
                            }),
                        )
                        .track_scroll(&self.scroll)
                        // No padding: the list draws only the rows inside its padding, thus a
                        // row in the space of a bottom padding shows in some frames and not in
                        // others. An empty item after the last row gives the space.
                        .size_full(),
                    )
                    .child(scroll_fades(&self.scroll, palette.bg_base))
                    .into_any_element(),
                Scrollbar::vertical(&self.scroll)
                    .mode(ScrollbarMode::Hover)
                    .into_any_element(),
            )
        } else if self.list.failed() {
            TableBody::Empty(LOAD_FAILED)
        } else if self.list.is_loading() {
            // While the first answer is on the way, the table is empty and shows no text.
            TableBody::Loading
        } else if !self.search.read(cx).value().trim().is_empty() || self.date.is_some() {
            TableBody::Empty("No results")
        } else {
            TableBody::Empty(self.section.empty())
        };
        LibraryTable {
            order,
            sortable: self.section != Section::Recents,
            select_all: self.select_all_state(),
            dates: self.dates.get(),
            on_select_all: Self::callback(cx, |this, _, cx| this.toggle_all(cx)),
            on_sort: Rc::new(move |column, _, cx| {
                Self::refine(&view, cx, |this| {
                    this.order = Some(column.order(column.next(order)));
                });
            }),
            body,
        }
    }
}
