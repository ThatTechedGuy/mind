//! What: the sidebar on the left of the window: the "Search", "Create page", and "Library"
//! rows, the favourites, the list of notes, and the settings row. A click on a note opens it. A
//! click on its `…` button opens the menu of the note. A double-click on a note renames it in
//! its row.
//! Why: as in Notion, the sidebar is where the user finds and makes the pages, and opens the
//! settings.
//! How: a view that shows one row for each of the 25 newest notes in the library, and draws
//! again when the library changes. A "View all" row under them opens the Library, which shows
//! all the notes. When there are favourites, a "Favourites" section above the "Private"
//! header shows one more row for each of them. These rows look and act as the rows of the
//! list. The "Search" row asks the main window for the search window. "Library" and "View
//! all" ask it to show the Library in the active tab. The "Create page" row
//! and the `+` button ask the store for a new note, and
//! the view adds it to the library when the store answers. The list draws only the rows on the
//! screen, thus a list of many notes stays fast. When the rows do not fit, a scrollbar shows
//! while the pointer is on the list. A line separates the list from the settings row, and the
//! rows fade out above it while more rows are below.
//!
//! "Duplicate" in the menu asks the store for a copy of the note, and adds the copy to the
//! library when the store answers, as the "Create page" row does.
//!
//! A double-click on a note, or ⌘⇧R, puts a GPUI Kit text input in the row, with all the title
//! selected. Each change of its text goes to the library at once, thus the tabs and the pages
//! follow while the user types. Enter ends the rename, and Esc ends it and puts back the title
//! from before the rename. The input also closes when it loses the focus, such as on a click in
//! another place. "Rename" in the menu opens a popover under the row in place of the input:
//! see `rename_popover`.

mod rename_popover;
mod row_menu;

use std::ops::Range;

use gpui_kit::{
    AnyElement, Bounds, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, Pixels,
    ScrollStrategy, SharedString, Stateful, Subscription, TestSupportExt as _,
    UniformListScrollHandle, Window,
    assets::IconName,
    base::input::{Escape, InputEvent, InputState},
    canvas,
    component::scroll::{Scrollbar, ScrollbarMode},
    div, fill, linear_color_stop, linear_gradient, point,
    prelude::*,
    px, size, uniform_list,
};
use mind_core::{Page, PageId, notes};

use crate::{
    app::actions::OpenSettings,
    library::Library,
    library_screen::LIBRARY_ICON,
    note_icon::NoteIcon,
    theme::{
        BORDER, ICON_BUTTON, Palette, RADIUS_SMALL, ROW_HEIGHT, SIDEBAR_WIDTH, SPACE, SPACE_2XS,
        SPACE_IN_BORDER, SPACE_XS, TAB_BAR_HEIGHT, TEXT_BODY, TEXT_SMALL, TOP_BAR_HEIGHT, Theme,
        WEIGHT_MEDIUM, WEIGHT_REGULAR,
    },
};

/// The space at each side of the sidebar. The scrollbar is in the space on the right.
const GUTTER: Pixels = SPACE;

/// The most notes that the list shows: the newest ones. "View all" under them opens the
/// Library, which shows all the notes.
const SHOWN_NOTES: usize = 25;

/// The height of the fade at the bottom of the list.
const FADE_HEIGHT: Pixels = px(32.);

/// The indexes in the library of the notes that the list shows, when the library has `count`
/// notes. The list shows the newest notes, oldest first, thus a new note is always in it.
fn shown(count: usize) -> Range<usize> {
    count.saturating_sub(SHOWN_NOTES)..count
}

/// What the sidebar asks the main window to do.
#[derive(Debug, Clone)]
pub enum SidebarEvent {
    /// Open the search window, after a click on the "Search" row.
    Search,
    /// Show the note in the active tab, after a click on its row.
    Open(Page),
    /// Show the note in a new tab, from the menu of its row.
    OpenInNewTab(Page),
    /// Show the note in a new window, from the menu of its row.
    OpenInNewWindow(Page),
    /// Show the note in the side peek, from the menu of its row.
    OpenInSidePeek(Page),
    /// Show the Library in the active tab, after a click on "View all".
    OpenLibrary,
}

/// A list of rows in the sidebar. A favourite note has a row in each list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// The rows under the "Favourites" header.
    Favourites,
    /// The rows under the "Private" header: all the notes.
    Private,
}

impl Section {
    /// The element ids of a row and of its `…` button. The tests find the rows by them.
    fn ids(self) -> (&'static str, &'static str) {
        match self {
            Self::Favourites => ("favourite-row", "favourite-row-menu"),
            Self::Private => ("page-row", "row-menu"),
        }
    }
}

/// The rename of one row: the note, its section, the input in its row, and the listener for
/// the input.
struct Rename {
    id: PageId,
    /// The title from before the rename, which Esc puts back.
    original: String,
    section: Section,
    input: Entity<InputState>,
    _events: Subscription,
}

/// The sidebar.
pub struct Sidebar {
    /// The notes of the app. All the windows share it.
    library: Entity<Library>,
    /// The note of the active tab. Its row has the selected colour.
    open: Option<PageId>,
    /// The scroll position of the list. The list and its scrollbar share it.
    scroll: UniformListScrollHandle,
    /// The row that the user renames now, if any.
    rename: Option<Rename>,
    /// The open menu of a row, if any.
    menu: Option<row_menu::RowMenu>,
    /// The open rename popover of a row, if any.
    popover: Option<rename_popover::RenamePopover>,
    /// Draws the rows again when the library changes.
    _library: Subscription,
}

impl Sidebar {
    /// Makes the sidebar of the notes in `library`.
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        let observer = cx.observe(&library, |sidebar, library, cx| {
            // The row of the open menu or the rename can have gone: its note went to the
            // Trash, or out of the favourites.
            let library = library.read(cx);
            let exists = |id: PageId, section: Section| match section {
                Section::Favourites => library.favourites().any(|page| page.id() == id),
                Section::Private => library.pages().iter().any(|page| page.id() == id),
            };
            if sidebar
                .rename
                .as_ref()
                .is_some_and(|rename| !exists(rename.id, rename.section))
            {
                sidebar.rename = None;
            }
            if sidebar
                .menu
                .as_ref()
                .is_some_and(|menu| !exists(menu.id, menu.section))
            {
                sidebar.menu = None;
            }
            if sidebar
                .popover
                .as_ref()
                .is_some_and(|popover| !exists(popover.id, popover.section))
            {
                sidebar.popover = None;
            }
            cx.notify();
        });
        Self {
            library,
            open: None,
            scroll: UniformListScrollHandle::new(),
            rename: None,
            menu: None,
            popover: None,
            _library: observer,
        }
    }

    /// Gives the row of the note `id` the selected colour, and takes it from the other rows.
    pub fn select(&mut self, id: Option<PageId>, cx: &mut Context<Self>) {
        self.open = id;
        cx.notify();
    }

    /// Renames the note of the active tab in its row, as a double-click on the row does. The list
    /// first scrolls to the row when it is not on the screen. Returns false when the list does
    /// not show the note, because it is older than the notes in the list.
    pub fn rename_open_note(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.open else {
            return false;
        };
        let pages = self.library.read(cx).pages();
        let rows = shown(pages.len());
        let Some(row) = pages[rows].iter().position(|page| page.id() == id) else {
            return false;
        };
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        self.start_rename(id, Section::Private, window, cx);
        true
    }

    /// Puts a text input with the title of the note `id` in its row in `section`, and focuses
    /// it.
    fn start_rename(
        &mut self,
        id: PageId,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let library = self.library.read(cx);
        let Some(page) = library.pages().iter().find(|page| page.id() == id) else {
            return;
        };
        let title = page.title().to_owned();
        self.popover = None;
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Untitled")
                .default_value(title.clone())
        });
        let events = cx.subscribe(&input, move |sidebar, input, event, cx| match event {
            InputEvent::Change => {
                let title = input.read(cx).value().to_string();
                sidebar
                    .library
                    .update(cx, |library, cx| library.rename(id, &title, cx));
            }
            // Enter, or a click in another place, ends the rename. The title is already saved.
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                sidebar.rename = None;
                cx.notify();
            }
            _ => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            // As in Notion, all the title is selected, thus typing replaces it.
            input.select_all(window, cx);
        });
        self.rename = Some(Rename {
            id,
            original: title,
            section,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Ends the rename and puts back the title from before it, in each view and in the store.
    fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        if rename.input.read(cx).value() != rename.original {
            self.library.update(cx, |library, cx| {
                library.rename(rename.id, &rename.original, cx)
            });
        }
        cx.notify();
    }

    /// Makes a new note, then adds its row and scrolls the list to it.
    fn create_page(&mut self, cx: &mut Context<Self>) {
        let page = notes::create(self.library.read(cx).store());
        self.add_page(page, cx);
    }

    /// Makes a copy of the note `id`, then adds its row and scrolls the list to it.
    fn duplicate_page(&mut self, id: PageId, cx: &mut Context<Self>) {
        let page = notes::duplicate(self.library.read(cx).store(), id);
        self.add_page(page, cx);
    }

    /// Waits for the store to make the note `page`, then adds its row and scrolls the list to
    /// it. The UI does not wait: the task runs while the window draws.
    fn add_page(
        &mut self,
        page: impl Future<Output = mind_core::Result<Page>> + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| match page.await {
            Ok(page) => {
                let _ = this.update(cx, |sidebar, cx| {
                    let index = sidebar
                        .library
                        .update(cx, |library, cx| library.add(page, cx));
                    // A new note has the newest id, thus it is always one of the shown notes.
                    // The list moves only when the new row is not on the screen.
                    let first = shown(sidebar.library.read(cx).pages().len()).start;
                    sidebar
                        .scroll
                        .scroll_to_item(index - first, ScrollStrategy::Nearest);
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the note was not made: {error}"),
        })
        .detach();
    }

    /// Makes the rows in `range`: the rows of the notes, and "View all" after the last one.
    /// The list calls it only for the rows on the screen.
    fn rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let notes = shown(self.library.read(cx).pages().len());
        let view_all = (range.end > notes.len()).then(|| self.view_all_row(cx));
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

    /// The "View all" row under the notes. It opens the Library in the active tab.
    fn view_all_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("view-all")
            .w_full()
            .h(ROW_HEIGHT)
            .px(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .rounded(RADIUS_SMALL)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_secondary)
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(palette.bg_hover)
                    .text_color(palette.content_primary)
            })
            .active(|style| style.bg(palette.bg_pressed))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::OpenLibrary)))
            .child(
                div()
                    .flex_none()
                    .text_size(TEXT_BODY)
                    .child(IconName::Ellipsis),
            )
            .child("View all")
            .test_support()
            .into_any_element()
    }

    /// The "Favourites" header and one row for each favourite, in the order that the user
    /// added them.
    // shortcut: these rows are not in a virtual list, thus all of them draw and they can push
    // the list down out of view; move them into the list if users keep many favourites.
    fn favourites(&self, favourites: Vec<Page>, cx: &mut Context<Self>) -> AnyElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("favourites")
            .flex_none()
            // Space between the last favourite and the "Private" header.
            .mb(SPACE)
            .child(
                // The same style as the "Private" header.
                div()
                    .h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Favourites"),
            )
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
    fn row(
        &self,
        page: Page,
        section: Section,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Theme::global(cx).palette();
        let (row_id, _) = section.ids();
        let id = page.id();
        // As in Notion, a note with no title shows "Untitled".
        let title = match page.title() {
            "" => "Untitled".to_owned(),
            title => title.to_owned(),
        };
        let selected = self.open == Some(id);
        let rename = self
            .rename
            .as_ref()
            .filter(|rename| rename.id == id && rename.section == section)
            .map(|rename| rename.input.clone());
        // The row keeps the hover colour while its menu or its rename popover is open.
        let open_above = self
            .menu
            .as_ref()
            .is_some_and(|menu| menu.id == id && menu.section == section)
            || self
                .popover
                .as_ref()
                .is_some_and(|popover| popover.id == id && popover.section == section);
        // Each row is its own group, thus its `…` button shows while the pointer is on this row.
        let group = SharedString::from(format!("{row_id}-{index}"));
        let menu_button = self.menu_button(index, id, section, &group, cx);
        // The tests read the icon of a row from the label of this element.
        let icon_id = match section {
            Section::Favourites => "favourite-row-icon",
            Section::Private => "page-row-icon",
        };
        let icon = page_icon(&page, (icon_id, index as u64));
        let row = div()
            .id((row_id, index as u64))
            .group(group)
            // The list does not limit the width of a row, thus the row sets it.
            .w_full()
            .h(ROW_HEIGHT)
            .px(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .rounded(RADIUS_SMALL)
            // The note titles are not bold, thus the rows above and below the list stand out
            // from them.
            .font_weight(WEIGHT_REGULAR)
            .text_color(if selected {
                palette.content_primary
            } else {
                palette.content_secondary
            })
            .when(selected, |this| this.bg(palette.sidebar_selected))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(palette.bg_hover)
                    .text_color(palette.content_primary)
            })
            .active(|style| style.bg(palette.bg_pressed))
            .when(open_above, |this| this.bg(palette.bg_hover))
            // A click opens the note: the main window opens it, then selects its row. The
            // second click of a double-click renames the note in the row. While the row has the
            // input, its clicks move the caret and do nothing more.
            .when(rename.is_none(), |row| {
                row.on_click(cx.listener(move |sidebar, event: &ClickEvent, window, cx| {
                    if event.click_count() == 2 {
                        sidebar.start_rename(id, section, window, cx);
                    } else {
                        cx.emit(SidebarEvent::Open(page.clone()));
                    }
                }))
            })
            .test_support()
            // The tests read the title of a row from its label.
            .aria_label(title.clone())
            .child(icon)
            .child(match rename {
                // The input does not use Esc, and sends it up to this element.
                Some(input) => div()
                    .flex_1()
                    .min_w_0()
                    .on_action(cx.listener(|sidebar, _: &Escape, _, cx| {
                        sidebar.cancel_rename(cx);
                    }))
                    .child(input),
                // `truncate` cuts a long title with "…" and keeps it on one line.
                None => div().flex_1().min_w_0().truncate().child(title),
            })
            .child(menu_button)
            .into_any_element();
        self.with_rename_popover(row, index, id, section, cx)
    }
}

/// The icon of `page` in a row: its own icon, such as an emoji or a line icon, or the
/// page icon when it has none, as in Notion. The tests read the icon from the label of the
/// element `id`.
pub(crate) fn page_icon(page: &Page, id: impl Into<ElementId>) -> AnyElement {
    // An emoji is wider than the page icon. A box of one width keeps all the titles in line.
    let icon = div()
        .id(id)
        .flex_none()
        .w(TEXT_BODY)
        // Without this, the box gets as wide as the emoji.
        .min_w_0()
        .flex()
        .justify_center()
        .text_size(TEXT_BODY);
    match page.icon() {
        Some(value) => icon
            .child(NoteIcon::new(value.to_owned(), TEXT_BODY))
            .test_support()
            .aria_label(value.to_owned())
            .into_any_element(),
        None => icon
            .child(IconName::FileText)
            .test_support()
            .aria_label("")
            .into_any_element(),
    }
}

impl Sidebar {
    /// The line and the fade at the bottom of the list. The line always shows. The fade shows
    /// only while more rows are below.
    fn bottom_edge(scroll: &UniformListScrollHandle, cx: &Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // `clone` gives a second handle to the same scroll position, not a copy of the list.
        let scroll = scroll.clone();
        // A canvas draws at each frame with no new render. Thus the check below uses the
        // scroll position of this frame, also while the user scrolls.
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                // `Some(false)` means the rows do not fit and the last row is not on the screen.
                if scroll.is_scrolled_to_end() == Some(false) {
                    // The fade has the sidebar color at the bottom and is clear at the top.
                    // GPUI cannot blur what is behind an element, thus a fade is the nearest
                    // effect.
                    window.paint_quad(fill(
                        bounds,
                        linear_gradient(
                            0.,
                            linear_color_stop(palette.bg_chrome, 0.),
                            linear_color_stop(palette.bg_chrome.alpha(0.), 1.),
                        ),
                    ));
                }
                let line = Bounds::new(
                    point(bounds.left(), bounds.bottom() - BORDER),
                    size(bounds.size.width, BORDER),
                );
                window.paint_quad(fill(line, palette.divider));
            },
        )
        // The edge goes across the full sidebar, also into its padding on the left.
        .absolute()
        .bottom_0()
        .left(-GUTTER)
        .right_0()
        .h(FADE_HEIGHT)
    }
}

// Lets the main window listen for `SidebarEvent`.
impl EventEmitter<SidebarEvent> for Sidebar {}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The theme can have changed since the last render.
        if let Some(rename) = &self.rename {
            rename
                .input
                .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        }
        let favourites: Vec<Page> = self.library.read(cx).favourites().cloned().collect();
        // As in Notion, the section shows only when there is a favourite.
        let favourites = (!favourites.is_empty()).then(|| self.favourites(favourites, cx));
        if let Some(popover) = &self.popover {
            popover
                .input
                .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        }
        div()
            .id("sidebar")
            .flex_none()
            .w(SIDEBAR_WIDTH)
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_chrome)
            // The "Create page" row is in the middle of the height of the bar of the note,
            // under the tabs, thus its text is on one line with the title in the bar.
            .pt(TAB_BAR_HEIGHT + (TOP_BAR_HEIGHT - ROW_HEIGHT) / 2.)
            .px(GUTTER)
            .pb(SPACE)
            .child(
                // As in Notion, a box with a thin border and the word in muted text, thus it
                // looks like a search field and not like a command.
                div()
                    .id("search")
                    .mb(SPACE)
                    .h(ROW_HEIGHT)
                    // Inside the 1 px border, thus the icon and text line up with the rows below.
                    .px(SPACE_IN_BORDER)
                    .flex()
                    .items_center()
                    .gap(SPACE)
                    .rounded(RADIUS_SMALL)
                    .border_1()
                    .border_color(palette.border_primary)
                    .bg(palette.bg_base)
                    .font_weight(WEIGHT_REGULAR)
                    .text_color(palette.content_tertiary)
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .border_color(palette.content_tertiary)
                            .text_color(palette.content_secondary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::Search)))
                    .child(div().text_size(TEXT_BODY).child(IconName::Search))
                    .child("Search")
                    .test_support(),
            )
            .child(
                nav_row("create-page", IconName::SquarePen, "Create page", palette)
                    .on_click(cx.listener(|sidebar, _, _, cx| sidebar.create_page(cx)))
                    .test_support(),
            )
            .child(
                nav_row("open-library", LIBRARY_ICON, "Library", palette)
                    // Space between this row and the header below it.
                    .mb(SPACE)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::OpenLibrary)))
                    .test_support(),
            )
            .children(favourites)
            .child(
                div()
                    // As in Notion, the `+` button shows only while the pointer is on this row.
                    .group("private-header")
                    .h(ROW_HEIGHT)
                    .pl(SPACE)
                    // The `+` button is a box, thus less space on its side.
                    .pr(SPACE_XS)
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Private")
                    .child(
                        div()
                            .id("new-page")
                            .size(ICON_BUTTON)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(RADIUS_SMALL)
                            .text_size(TEXT_BODY)
                            // A clear colour, not `invisible`, keeps the button in its place
                            // and lets it get the click.
                            .text_color(palette.content_secondary.alpha(0.))
                            .cursor_pointer()
                            .group_hover("private-header", |style| {
                                style.text_color(palette.content_secondary)
                            })
                            .hover(|style| {
                                style
                                    .bg(palette.bg_hover)
                                    .text_color(palette.content_primary)
                            })
                            .active(|style| style.bg(palette.bg_pressed))
                            .on_click(cx.listener(|sidebar, _, _, cx| sidebar.create_page(cx)))
                            .child(IconName::Plus)
                            .test_support(),
                    ),
            )
            .child(
                // The box takes all the free height. `min_h_0` lets it be shorter than its rows.
                // `relative` lets the scrollbar sit on top of the list. The box goes into the
                // right padding of the sidebar, thus the scrollbar is at the edge of the
                // sidebar and not on the rows.
                div()
                    .flex_1()
                    .min_h_0()
                    .mr(-GUTTER)
                    .relative()
                    .child(
                        // `processor` lets the list call `rows` on this view when it draws.
                        // One row more than the notes, for "View all".
                        uniform_list(
                            "pages",
                            shown(self.library.read(cx).pages().len()).len() + 1,
                            cx.processor(|this, range: Range<usize>, _, cx| this.rows(range, cx)),
                        )
                        .track_scroll(&self.scroll)
                        .size_full()
                        // Keeps the rows where they were before the box moved right.
                        .pr(GUTTER)
                        // Space after the last row, thus it does not touch the line.
                        .pb(GUTTER),
                    )
                    .child(Self::bottom_edge(&self.scroll, cx))
                    // As in Notion, the scrollbar shows only while the pointer is on the list,
                    // and only when the rows do not fit.
                    .child(
                        Scrollbar::vertical(&self.scroll)
                            .mode(ScrollbarMode::Hover)
                            // The track fills the gutter. The thumb gets wider on hover, but
                            // stays in the gutter.
                            .styles(|styles| {
                                styles
                                    .track(|track| track.width(GUTTER))
                                    .thumb(|thumb| thumb.width(SPACE_XS).inset(SPACE_2XS))
                                    .thumb_hover(|thumb| {
                                        thumb.width(GUTTER - BORDER * 2.).inset(BORDER)
                                    })
                                    .thumb_active(|thumb| {
                                        thumb.width(GUTTER - BORDER * 2.).inset(BORDER)
                                    })
                            }),
                    ),
            )
            .child(
                nav_row("open-settings", IconName::Settings, "Settings", palette)
                    // Space between the line at the bottom of the list and this row.
                    .mt(SPACE_XS)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
                    .test_support(),
            )
            // Lets the tests find this element by its id. In the app, it does nothing.
            .test_support()
    }
}

/// A row that does one thing, such as "Create page", "Library", or "Settings": an icon and a
/// label in medium weight, thus it stands out from the titles of the notes.
fn nav_row(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    palette: &'static Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .font_weight(WEIGHT_MEDIUM)
        .text_color(palette.content_secondary)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(palette.bg_hover)
                .text_color(palette.content_primary)
        })
        .active(|style| style.bg(palette.bg_pressed))
        // An icon takes the text size of its parent as its size.
        .child(div().text_size(TEXT_BODY).child(icon))
        .child(label)
}
