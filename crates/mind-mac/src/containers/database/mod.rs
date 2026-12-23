//! What: This file is responsible for the view of an open database. The view has the title, the names of
//! the views of the database, and the rows of the view that the user picked.
//! Why: a database is a page, thus a tab and the side peek show it in the place of the editor. A
//! database can have 10,000 rows, and the window must still draw at 120 fps.
//! How: the content is an `OpenDatabase`, which all the views of the database share, and the titles of
//! the rows are in the tree of the library. When one of them changes, `refresh` asks `mind-core` for the
//! rows of the view one time, and keeps them as `Line`s. A frame draws only the lines on the screen. The
//! view keeps which view of the database shows and which cells are selected. All else is in the content,
//! thus each change has Undo.
//!
//! `cells` turns the values into what a cell draws, `table` draws the table view, `grid` has the
//! selected cells and their keys, and `editing` changes a value in its cell.

mod cells;
mod editing;
mod grid;
mod table;

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Rgba, ScrollHandle, SharedString,
    Subscription, TestSupportExt as _, UniformListScrollHandle, Window,
    base::input::{InputEvent, TextareaState},
    div,
    prelude::*,
};
use mind_core::{
    DatabaseContent, Field, FieldId, Layout, Page, PageId, RowGroup, Value, View, ViewId,
};

use crate::{
    components::{UNTITLED, tab_strip::tab_name},
    services::{
        database::OpenDatabase,
        library::{Library, LibraryEvent},
    },
    theme::{
        BORDER, DATABASE_TITLE_TOP, LINE_TITLE, LINE_UI, PAGE_MIN_SIDE_PADDING, SPACE_M, SPACE_XS,
        TEXT_TITLE, TEXT_UI, Theme, WEIGHT_BOLD, WEIGHT_REGULAR,
    },
};

/// The most lines that the title shows. After that, the title scrolls inside itself.
const TITLE_MAX_LINES: usize = 5;

/// What the view asks the tabs to do.
#[derive(Debug, Clone)]
pub enum DatabaseViewEvent {
    /// Show the row in this tab, in the place of the database.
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
    /// The line that adds a row at the end of the group at this index.
    Add(usize),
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
    /// The view that the user picked, or `None` before the first pick: then the first view shows.
    picked: Option<ViewId>,
    /// The groups of the view that shows, from the last `refresh`.
    groups: Vec<RowGroup>,
    /// The lines of the table, from the last `refresh`.
    lines: Vec<Line>,
    /// The selected cells, from the cell where the selection started to the cell with the keys.
    selection: Option<(CellId, CellId)>,
    /// The edit of a cell, while its input is open.
    cell_edit: Option<editing::CellEdit>,
    /// The keyboard focus of the cells.
    focus: FocusHandle,
    /// The scroll position of the rows.
    scroll: UniformListScrollHandle,
    /// The scroll position of the columns.
    side_scroll: ScrollHandle,
    /// Gives the background behind the view. The tabs and the side peek can have different ones.
    background: fn(&Theme) -> Rgba,
    /// The listeners for the title, the content, the tree, and the renames.
    _listeners: [Subscription; 4],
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
        let listeners = [
            cx.subscribe(&title, move |this, title, event, cx| {
                if let InputEvent::Change = event {
                    let title = title.read(cx).value().to_string();
                    this.library
                        .update(cx, |library, cx| library.rename(id, &title, cx));
                }
            }),
            cx.observe(&database, |this, _, cx| this.refresh(cx)),
            cx.observe(&library, |this, _, cx| this.refresh(cx)),
            cx.subscribe_in(&library, window, move |this, _, event, window, cx| {
                if let LibraryEvent::Renamed(renamed, title) = event
                    && *renamed == id
                {
                    this.set_title(title, window, cx);
                }
            }),
        ];
        let mut this = Self {
            library,
            database,
            title,
            picked: None,
            groups: Vec::new(),
            lines: Vec::new(),
            selection: None,
            cell_edit: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            side_scroll: ScrollHandle::new(),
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

    /// The fields that the view shows, in their order.
    fn fields(&self, cx: &App) -> Vec<Field> {
        let content = self.database.read(cx).content();
        let hidden = &self.view(content).settings.hidden;
        content
            .fields()
            .iter()
            .filter(|field| !hidden.contains(&field.id))
            .cloned()
            .collect()
    }

    /// Asks for the rows of the view again, after a change of the content, of a title, or of the view.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let content = self.database.read(cx).content();
        let view = self.view(content);
        let groups = content.rows(self.library.read(cx).tree(), view);
        let grouped = content.group_field(view).is_some();
        self.lines.clear();
        for (index, group) in groups.iter().enumerate() {
            if grouped {
                self.lines.push(Line::Group(index));
            } else {
                self.lines.reserve(group.rows.len() + 1);
            }
            self.lines.extend(group.rows.iter().copied().map(Line::Row));
            if !grouped {
                self.lines.push(Line::Add(index));
            }
        }
        self.groups = groups;
        cx.notify();
    }

    /// Shows the view `id` of the database.
    fn pick_view(&mut self, id: ViewId, cx: &mut Context<Self>) {
        self.picked = Some(id);
        self.selection = None;
        self.refresh(cx);
    }

    /// Adds an empty row to the group at `group` of the view, with the values that keep it in the view.
    fn add_row(&mut self, group: usize, cx: &mut Context<Self>) {
        let group: Option<Value> = self.groups.get(group).and_then(|group| group.value.clone());
        let content = self.database.read(cx).content();
        let values = content.new_row_values(self.view(content), group.as_ref());
        self.database.update(cx, |database, cx| {
            database.add_row("", values, cx, |_, _| {});
        });
    }

    /// Asks the tabs to show the row `row` as a page, next to the database.
    fn open_row(&mut self, row: PageId, cx: &mut Context<Self>) {
        if let Some(page) = self.library.read(cx).page(row).cloned() {
            cx.emit(DatabaseViewEvent::OpenInSidePeek(page));
        }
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
        self.title.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// The title of the database.
    fn title_view(&self, cx: &App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("database-title")
            .pt(DATABASE_TITLE_TOP)
            .pb(SPACE_M)
            .text_size(TEXT_TITLE)
            .line_height(LINE_TITLE)
            .font_weight(WEIGHT_BOLD)
            .text_color(palette.content_primary)
            .child(self.title.clone())
            .test_support()
            .aria_label(self.title.read(cx).value().to_string())
    }

    /// The names of the views of the database. A click shows the view.
    fn view_names(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Theme::global(cx).palette();
        let content = self.database.read(cx).content();
        let shown = self.view(content).id;
        let views: Vec<(ViewId, SharedString)> = content
            .views()
            .iter()
            .map(|view| (view.id, view.name.clone().into()))
            .collect();
        div()
            .id("database-views")
            .flex()
            .items_center()
            .gap(SPACE_XS)
            .overflow_x_scroll()
            .border_b(BORDER)
            .border_color(palette.divider)
            .children(views.into_iter().enumerate().map(|(index, (id, name))| {
                tab_name(("database-view", index as u64), id == shown, palette)
                    .whitespace_nowrap()
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_view(id, cx)))
                    .child(name.clone())
                    .test_support()
                    .aria_label(name)
                    .aria_selected(id == shown)
            }))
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
            // shortcut: a board shows as a table until the board view is in this folder.
            Layout::Table | Layout::Board => self.table(window, cx).into_any_element(),
        };
        div()
            .id("database")
            .size_full()
            .px(PAGE_MIN_SIDE_PADDING)
            .flex()
            .flex_col()
            .bg(background)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_primary)
            .child(self.title_view(cx))
            .child(self.view_names(cx))
            .child(rows)
            .test_support()
    }
}
