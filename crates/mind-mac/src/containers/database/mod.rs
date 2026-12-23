//! What: This file is responsible for the view of an open database. The view has the title, the
//! backlinks, the names of the views of the database, and the rows of the view that the user picked.
//! Why: a database is a page, thus a tab and the side peek show it in the place of the editor. A
//! database can have 10,000 rows, and the window must still draw at 120 fps.
//! How: the content is an `OpenDatabase`, which all the views of the database share, and the titles of
//! the rows are in the tree of the library. When one of them changes, `refresh` asks `mind-core` for the
//! rows of the view one time, and keeps them as `Line`s. A frame draws only the lines on the screen. The
//! view keeps which view of the database shows and which cells are selected. All else is in the content,
//! thus each change has Undo.
//!
//! `table` draws the table view, `board` draws the board view, `grid` has the selected cells and their
//! keys, and `editing` opens the editor of a value or a name. `rows` adds, opens, and removes rows.
//! `row_fields` is the view of the fields of a row that is open as a page. `menus` has the menus of the
//! fields and the views, and `settings` has the filters, the sort, the group, and the hidden fields.

mod board;
mod editing;
mod grid;
mod menus;
mod row_fields;
mod rows;
mod settings;
mod table;

pub use row_fields::RowFields;

use std::collections::HashMap;

use gpui_kit::{
    AnyElement, App, Context, DispatchPhase, Entity, EventEmitter, FocusHandle, Focusable,
    HitboxBehavior, ListAlignment, ListState, OngoingScroll, Pixels, Point, Rgba, ScrollEvent,
    ScrollHandle, SharedString, Subscription, TestSupportExt as _, UniformListScrollHandle, Window,
    base::input::{InputEvent, TextareaState},
    canvas, div, point,
    prelude::*,
    px,
};
use mind_core::{
    ChoiceId, DatabaseContent, Field, FieldId, Layout, Page, PageId, RowGroup, Value, View, ViewId,
};

use crate::{
    components::UNTITLED,
    containers::{
        backlinks::{Backlinks, OpenPage},
        value_editor::OpenEditor,
    },
    services::{
        database::OpenDatabase,
        library::{Library, LibraryEvent},
    },
    theme::{
        DATABASE_TITLE_TOP, LINE_TITLE, LINE_UI, PAGE_MIN_SIDE_PADDING, SPACE_M, TEXT_TITLE,
        TEXT_UI, Theme, WEIGHT_BOLD, WEIGHT_REGULAR,
    },
};

/// The most lines that the title shows. After that, the title scrolls inside itself.
const TITLE_MAX_LINES: usize = 5;

/// What the view asks the tabs to do.
#[derive(Debug, Clone)]
pub enum DatabaseViewEvent {
    /// Show the row, or a note that links to the database, in this tab, in the place of the database.
    Open(Page),
    /// Show the row in the side peek.
    OpenInSidePeek(Page),
}

/// One line of a table. All the lines have the same height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The header of the group at this index.
    Group(usize),
    /// A row.
    Row(PageId),
    /// The line that adds a row, at the end of a table with no groups. A group has the button in its
    /// header.
    Add,
    /// The line that tells that the filters hide all the rows.
    NoMatch,
}

/// A cell: its row and its field. It stays the same cell after a sort.
type CellId = (PageId, FieldId);

/// The view of one open database.
pub struct DatabaseView {
    /// The pages of the app, with the titles of the rows.
    library: Entity<Library>,
    /// The content of the database.
    database: Entity<OpenDatabase>,
    /// The title of the database, as the user edits it.
    title: Entity<TextareaState>,
    /// The notes that link to the database, under the title.
    backlinks: Entity<Backlinks>,
    /// The view that the user picked, or `None` before the first pick: then the first view shows.
    picked: Option<ViewId>,
    /// The groups of the view that shows, from the last `refresh`.
    groups: Vec<RowGroup>,
    /// The columns of the board, by their choice: the scroll position and the heights of the cards.
    board: HashMap<Option<ChoiceId>, ListState>,
    /// The x of the pointer of a drag of a card, while it goes on.
    card_drag: Option<Pixels>,
    /// The `row_changes` of the library at the last `refresh`.
    row_changes: u64,
    /// The lines of the table, from the last `refresh`. A board has none.
    lines: Vec<Line>,
    /// The selected cells, from the cell where the selection started to the cell with the keys.
    selection: Option<(CellId, CellId)>,
    /// The editor of the value of a cell or of a filter, while it is open.
    editor: Option<OpenEditor>,
    /// The input of the name of a field or a view, while it is open.
    ask: Option<editing::Ask>,
    /// The menu that is open.
    menu: Option<menus::OpenMenu>,
    /// The keyboard focus of the cells.
    focus: FocusHandle,
    /// The drag of the edge of a column, while it goes on: the field, and its width in pixels at 100%
    /// zoom.
    column_drag: Option<(FieldId, f32)>,
    /// The view of the last `refresh`. Another view starts at its first row and field.
    shown: Option<ViewId>,
    /// The scroll position of the rows.
    scroll: UniformListScrollHandle,
    /// The scroll position of the columns.
    side_scroll: ScrollHandle,
    /// The scroll position of the whole view, when the window is too low for the title and the rows.
    page_scroll: ScrollHandle,
    /// The direction of the swipe on the trackpad that goes on now, up and down or to the side.
    swipe: OngoingScroll,
    /// Gives the background behind the view. The tabs and the side peek can have different ones.
    background: fn(&Theme) -> Rgba,
    /// The listeners for the title, the content, the tree, the renames, and the backlinks.
    _listeners: [Subscription; 5],
}

impl DatabaseView {
    /// Makes the view of `database`, whose title is `title`, on the background of `background`.
    pub fn new(
        title: &str,
        database: Entity<OpenDatabase>,
        library: Entity<Library>,
        background: fn(&Theme) -> Rgba,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = database.read(cx).content().id();
        // As the title of a note: it wraps, and Enter does not add a line break.
        let title = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, TITLE_MAX_LINES)
                .submit_on_enter(true)
                .placeholder(UNTITLED)
                .default_value(title.to_owned())
        });
        let backlinks = cx.new(|cx| Backlinks::new(library.clone(), id, cx));
        let listeners = [
            cx.subscribe(&title, move |this, title, event, cx| {
                if let InputEvent::Change = event {
                    let title = title.read(cx).value().to_string();
                    this.library
                        .update(cx, |library, cx| library.rename(id, &title, cx));
                }
            }),
            cx.observe(&database, |this, _, cx| this.refresh(cx)),
            cx.observe(&library, |this, library, cx| {
                if this.row_changes != library.read(cx).row_changes() {
                    this.refresh(cx);
                }
            }),
            cx.subscribe_in(&library, window, move |this, _, event, window, cx| {
                if let LibraryEvent::Renamed(renamed, title) = event
                    && *renamed == id
                {
                    this.set_title(title, window, cx);
                }
            }),
            cx.subscribe(&backlinks, |_, _, OpenPage(page), cx| {
                cx.emit(DatabaseViewEvent::Open(page.clone()));
            }),
        ];
        let mut this = Self {
            library,
            database,
            title,
            backlinks,
            picked: None,
            groups: Vec::new(),
            board: HashMap::new(),
            card_drag: None,
            row_changes: 0,
            lines: Vec::new(),
            selection: None,
            editor: None,
            ask: None,
            menu: None,
            focus: cx.focus_handle(),
            column_drag: None,
            scroll: UniformListScrollHandle::new(),
            shown: None,
            side_scroll: ScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            swipe: OngoingScroll::default(),
            background,
            _listeners: listeners,
        };
        this.refresh(cx);
        this
    }

    /// The view that shows: the view that the user picked, or the first one when it is gone.
    fn view<'a>(&self, content: &'a DatabaseContent) -> &'a View {
        self.picked
            .and_then(|id| content.view(id))
            .unwrap_or(&content.views()[0])
    }

    /// Whether the view that shows is a board.
    fn is_board(&self, cx: &App) -> bool {
        self.view(self.database.read(cx).content()).layout == Layout::Board
    }

    /// The fields that the view shows, in their order.
    fn fields(&self, cx: &App) -> Vec<Field> {
        let content = self.database.read(cx).content();
        content.shown_fields(self.view(content)).cloned().collect()
    }

    /// Asks for the rows of the view again, after a change of the content, of a title, or of the view.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.row_changes = self.library.read(cx).row_changes();
        let content = self.database.read(cx).content();
        let view = self.view(content);
        let groups = content.rows(self.library.read(cx).tree(), view);
        let grouped = content.group_field(view).is_some();
        let is_board = view.layout == Layout::Board;
        let no_match =
            !view.settings.filters.is_empty() && groups.iter().all(|group| group.rows.is_empty());
        if self.shown.replace(view.id) != Some(view.id) {
            // The views share these positions.
            self.scroll = UniformListScrollHandle::new();
            self.side_scroll = ScrollHandle::new();
            self.board.clear();
        }
        self.lines.clear();
        self.groups = groups;
        if is_board {
            self.refresh_columns();
            self.drop_hidden_selection(cx);
            return cx.notify();
        }
        if no_match {
            self.lines.push(Line::NoMatch);
        }
        for (index, group) in self.groups.iter().enumerate() {
            if grouped {
                self.lines.push(Line::Group(index));
            }
            self.lines.extend(group.rows.iter().copied().map(Line::Row));
        }
        // With no rows, there is no group and thus no header with the button.
        if !grouped || self.groups.is_empty() {
            self.lines.push(Line::Add);
        }
        self.drop_hidden_selection(cx);
        cx.notify();
    }

    /// Forgets the selection when the view does not show it now, such as after a filter. Else the next
    /// key would change a cell that the user does not see.
    fn drop_hidden_selection(&mut self, cx: &App) {
        let shows = match self.is_board(cx) {
            true => self.selected_card().is_some(),
            false => self.selected(&self.fields(cx)).is_some(),
        };
        if !shows {
            self.selection = None;
        }
    }

    /// Shows the view `id` of the database.
    fn pick_view(&mut self, id: ViewId, cx: &mut Context<Self>) {
        self.picked = Some(id);
        self.selection = None;
        self.refresh(cx);
    }

    /// Shows `title` in the title input, after a rename in another place. When the input already shows
    /// it, the caret stays.
    fn set_title(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |input, cx| {
            if input.value() != title {
                input.set_value(title.to_owned(), window, cx);
            }
        });
    }

    /// Focuses the title and selects all of it, thus typing replaces it.
    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page_scroll.set_offset(Point::default());
        self.title.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// Listens for the wheel before the rows get it, thus one turn moves the page or the rows, and not
    /// both.
    fn wheel_listener(cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && hitbox.should_handle_scroll(window)
                        && view.update(cx, |this, cx| this.scroll_page(event, window, cx))
                    {
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// Scrolls the page for a turn of the wheel, and returns whether it moved. On the way down, the page
    /// goes to its end before the rows move. On the way up, the rows go to their start first. Thus the
    /// most rows show while they move.
    fn scroll_page(
        &mut self,
        event: &ScrollEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut delta = event.delta.pixel_delta(window.line_height());
        // A swipe to the side has small moves up and down. They must not move the page.
        if event.delta.precise() {
            self.swipe.filter(&mut delta, event.touch_phase);
        }
        let (now, end) = (
            self.page_scroll.offset().y,
            -self.page_scroll.max_offset().y,
        );
        let new = (now + delta.y).clamp(end, Pixels::ZERO);
        if new == now
            || delta.x.abs() > delta.y.abs()
            || (delta.y > Pixels::ZERO && self.rows_above(event.position, cx))
        {
            return false;
        }
        self.page_scroll.set_offset(point(Pixels::ZERO, new));
        cx.notify();
        true
    }

    /// Whether the rows at `position` can scroll up.
    fn rows_above(&self, position: Point<Pixels>, cx: &App) -> bool {
        if self.is_board(cx) {
            return self.board.values().any(|cards| {
                let top = cards.logical_scroll_top();
                cards.viewport_bounds().contains(&position)
                    && (top.item_ix > 0 || top.offset_in_item > Pixels::ZERO)
            });
        }
        let rows = &self.scroll.0.borrow().base_handle;
        rows.bounds().contains(&position) && rows.offset().y < Pixels::ZERO
    }

    /// The title of the database, and the notes that link to it.
    fn title_view(&self, cx: &App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("database-title")
            .flex_none()
            .pt(DATABASE_TITLE_TOP)
            .pb(SPACE_M)
            .text_size(TEXT_TITLE)
            .line_height(LINE_TITLE)
            .font_weight(WEIGHT_BOLD)
            .text_color(palette.content_primary)
            // The box is necessary, as in the title of a note: see `EditorView`.
            .child(div().child(self.title.clone()))
            .child(self.backlinks.clone())
            .test_support()
            .aria_label(self.title.read(cx).value().to_string())
    }
}

// Lets the editor of a value give the keyboard back to the cells.
impl Focusable for DatabaseView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// Lets the tabs listen for `DatabaseViewEvent`.
impl EventEmitter<DatabaseViewEvent> for DatabaseView {}

impl Render for DatabaseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let (palette, background) = (theme.palette(), (self.background)(theme));
        // The theme can have changed since the last render.
        self.title
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        let layout = self.view(self.database.read(cx).content()).layout;
        let rows: AnyElement = match layout {
            Layout::Table => self.table(cx).into_any_element(),
            Layout::Board => self.board(window, cx).into_any_element(),
        };
        let page = div()
            .id("database-page")
            .size_full()
            .px(PAGE_MIN_SIDE_PADDING)
            .flex()
            .flex_col()
            // In a low window, the rows keep their least height, and all of the view scrolls: see
            // `scroll_page`.
            .overflow_hidden()
            .track_scroll(&self.page_scroll)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_primary)
            .child(self.title_view(cx))
            .child(self.views_bar(cx))
            .children(self.settings_line(cx))
            .child(rows)
            .children(self.menu_view(cx));
        div()
            .id("database")
            .size_full()
            .relative()
            .bg(background)
            .child(Self::wheel_listener(cx))
            .child(page)
            .test_support()
    }
}
