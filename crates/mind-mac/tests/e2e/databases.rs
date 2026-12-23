//! What: This file is responsible for testing the view of a database. The tests check that a tab and
//! the side peek show the rows with a value of each kind of field, that a new row shows, and that the
//! smallest window at 150% zoom has room for the rows.
//! Why: the values are ids and numbers in the file. The user must see names, days, and checkboxes, in
//! the order of the fields, and the rows must not show in the sidebar.
//! How: `Sample` puts a database with one field of each kind in the file with the services of
//! `mind-core`, as an assistant does. The tests open it from the sidebar, and read the label of each
//! cell, which is the text of its value.

use std::time::{Duration, Instant};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, InputEvent as _, ScrollDelta, ScrollEvent,
    SharedString, TestAppContext, TouchPhase, Window, point, px, test::TestWindowExt as _,
};
use mind_core::{
    Change, Database, DatabaseContent, DatabasesService, FieldKind, PageId, PagesService,
};

use mind_mac::theme::WINDOW_MIN_SIZE;

use crate::{
    row_menu::{OPEN_IN_SIDE_PEEK, menu_item},
    support::{TempFolder, click, keys, label, open_app, wait_for_saved, wait_until},
};

/// A database in the file of a test.
pub struct Sample {
    /// The pages of the file.
    pub pages: PagesService,
    /// The databases of the file.
    pub databases: DatabasesService,
    /// The page of the database.
    pub id: PageId,
    /// The rows, in their order.
    pub rows: Vec<PageId>,
}

impl Sample {
    /// Makes the database "Books" with a field for each of `kinds` after the title, and a row for each
    /// of `rows`: its title and the text of its values, as the user types them.
    pub fn new(folder: &TempFolder, kinds: &[FieldKind], rows: &[&[&str]]) -> Self {
        let db = Database::open(folder.paths().database).unwrap();
        let (pages, databases) = (PagesService::new(&db), DatabasesService::new(&db));
        let id = block_on(databases.create(None)).unwrap().id();
        block_on(pages.rename(id, "Books")).unwrap();
        let mut sample = Self {
            pages,
            databases,
            id,
            rows: Vec::new(),
        };
        for &kind in kinds {
            let changes = sample.content().add_field(kind).1;
            sample.save(changes);
        }
        for row in rows {
            let page = block_on(sample.databases.add_row(id, row[0], Vec::new()).1).unwrap();
            sample.rows.push(page.id());
        }
        // A paste gives each text the type of its field, and makes the choices.
        let (tree, content) = (block_on(sample.pages.tree()).unwrap(), sample.content());
        let text: Vec<String> = rows.iter().map(|row| row.join("\t")).collect();
        let size = (rows.len(), content.fields().len());
        let cells = (&sample.rows[..], content.fields());
        let paste = content.paste(&tree, cells, size, &text.join("\n"));
        assert_eq!(paste.misfits, 0, "each text fits its field");
        sample.save(paste.changes);
        sample
    }

    /// The content of the database in the file.
    pub fn content(&self) -> DatabaseContent {
        block_on(self.databases.load(self.id)).unwrap()
    }

    /// Writes `changes` to the file.
    pub fn save(&self, changes: Vec<Change>) {
        block_on(self.databases.save(self.id, changes, Vec::new())).unwrap();
    }
}

/// The labels of the cells of the table, one list for each line on the screen that is a row. The header
/// of a group and the line that adds a row are also lines.
pub fn cells(window: &Window) -> Vec<Vec<String>> {
    (0u32..60)
        .filter(|line| window.try_find(("database-row", *line)).is_some())
        .map(|line| {
            (0..)
                .map_while(|column| {
                    let id = SharedString::from(format!("database-cell-{line}-{column}"));
                    label(window, id)
                })
                .collect()
        })
        .collect()
}

/// Opens the database in the first row of the sidebar, and waits for its rows.
pub fn open_database(window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| window.try_find("database").is_some());
}

/// Clicks the cell at `line` and `column` of the table.
pub fn click_cell(line: usize, column: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        let id = SharedString::from(format!("database-cell-{line}-{column}"));
        window.click(id, cx);
    })
    .unwrap();
}

/// The cells of the table on the screen.
pub fn shown(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Vec<String>> {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        cells(window)
    })
    .unwrap()
}

/// The cells of the database in the file, after all the writes before this read.
pub fn saved(
    sample: &Sample,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Vec<Vec<String>> {
    let screen = shown(window, cx);
    let read = || -> Vec<Vec<String>> {
        let (tree, content) = (block_on(sample.pages.tree()).unwrap(), sample.content());
        tree.children(Some(sample.id))
            .iter()
            .map(|&row| {
                (content.fields().iter())
                    .map(|field| content.text(&tree, row, field))
                    .collect()
            })
            .collect()
    };
    // The app writes on its own database thread.
    wait_until(window, cx, |_| read() == screen);
    read()
}

/// Clicks the item at `item` of the open menu. A name or a line of the menu is also an item.
pub fn pick(item: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(item, cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// Puts the pointer on `over`, and clicks the button `id` that shows only then.
pub fn click_on_hover(
    over: impl Into<ElementId>,
    id: impl Into<ElementId>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| {
        window.hover(over, cx);
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
}

/// The labels of the elements `(id, 0)`, `(id, 1)`, and so on, that are on the screen.
pub fn labels(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0u32..)
            .map_while(|index| label(window, (id, index)))
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_database_comes_from_the_sidebar_and_from_the_slash_menu(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let db = Database::open(folder.paths().database).unwrap();
    let pages = PagesService::new(&db);
    let note = block_on(pages.add("Trips", vec!["Plans".into()])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);

    // The button next to the `+` makes a database and opens it, with one table.
    wait_until(window, cx, |window| {
        window.try_find("new-database").is_some()
    });
    click("new-database", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("tab-name", 0u32)).as_deref() == Some("Table")
    });

    // "/database" makes one inside the note, and removes the typed text from the note.
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);
    keys(&["end", "' /data", "enter"], window, cx);
    wait_until(window, cx, |window| {
        window.try_find("database").is_some() && window.try_find("editor").is_none()
    });
    let tree = block_on(pages.tree()).unwrap();
    let inside = tree.children(Some(note));
    assert_eq!(inside.len(), 1);
    assert!(tree.page(inside[0]).unwrap().is_database());
    wait_for_saved(&pages, note, &["Plans "]);
}

#[gpui_kit::test]
fn a_table_shows_a_value_of_each_kind(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let row: &[&str] = &[
        "Dune",
        "Sand",
        "9.5",
        "Read",
        "Old, Long",
        "2026-12-23",
        "Yes",
        "https://example.com",
    ];
    let sample = Sample::new(&folder, &FieldKind::SIMPLE, &[row, &["Emma"]]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(label(window, "database-title").as_deref(), Some("Books"));
        assert_eq!(label(window, ("tab-name", 0u32)).as_deref(), Some("Table"));
        let shown = cells(window);
        assert_eq!(shown.len(), 2);
        // A day shows as a person writes it. All the other values keep their text.
        let mut first = row.to_vec();
        first[5] = "Dec 23, 2026";
        assert_eq!(shown[0], first);
        assert_eq!(shown[1], ["Emma", "", "", "", "", "", "", ""]);
        // The sidebar shows the database, and not its rows.
        assert_eq!(label(window, ("page-row", 0u32)).as_deref(), Some("Books"));
        assert!(window.try_find(("page-row", 1u32)).is_none());
    })
    .unwrap();

    // A new row goes at the end, and is in the file.
    click("database-add-row", window, cx);
    wait_until(window, cx, |window| cells(window).len() == 3);
    let rows = block_on(sample.pages.tree()).unwrap();
    let rows = rows.children(Some(sample.id));
    assert_eq!(rows[..2], sample.rows);
    assert_eq!(rows.len(), 3);

    // The side peek shows the same database.
    menu_item(0, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_some()
            && window
                .within("side-peek")
                .try_find("database-title")
                .is_some()
    });
}

#[gpui_kit::test]
fn the_smallest_window_at_the_largest_zoom_shows_the_rows(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let titles: Vec<[String; 1]> = (0..20).map(|row| [format!("Book {row}")]).collect();
    let rows: Vec<[&str; 1]> = titles.iter().map(|row| [row[0].as_str()]).collect();
    let rows: Vec<&[&str]> = rows.iter().map(|row| row.as_slice()).collect();
    let _sample = Sample::new(&folder, &[], &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    keys(&["cmd-="; 10], window, cx);
    cx.simulate_window_resize(window, WINDOW_MIN_SIZE);
    let scroll = |y: f32, cx: &mut TestAppContext| {
        let delta = ScrollDelta::Pixels(point(px(0.), px(y)));
        cx.update_window(window, |_, window, cx| window.scroll("database", delta, cx))
            .unwrap();
        shown(window, cx);
    };

    // A click fails when its target is not on the screen. The buttons do not cover the names.
    click(("tab-name", 0u32), window, cx);
    click("database-fields", window, cx);
    keys(&["escape"], window, cx);
    let (name, button) = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let bounds = |id: ElementId| window.find(id).bounds();
            (bounds("tab-add".into()), bounds("database-filter".into()))
        })
        .unwrap();
    assert!(name.bottom() <= button.top() || name.right() <= button.left());

    // One turn of the wheel moves the page or the rows, and not both. The page goes to its end first.
    let tops = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            // The table or the board, the one that shows.
            let header = (window.try_find(("database-column", 0u32)))
                .unwrap_or_else(|| window.find(("board-column", 0u32)));
            let header = header.bounds().top();
            let row = (window.try_find(("database-row", 0u32)))
                .or_else(|| window.try_find(SharedString::from("card-0-0")));
            (header, row.map(|row| row.bounds().top()))
        })
        .unwrap()
    };
    let wheel = |cx: &mut TestAppContext| {
        let start = tops(cx);
        scroll(-40., cx);
        let down = tops(cx);
        assert_eq!(start.0 - down.0, px(40.));
        assert_eq!(start.1.unwrap() - down.1.unwrap(), px(40.));
        scroll(-1000., cx);
        let end = tops(cx);
        scroll(-20., cx);
        let rows = tops(cx);
        assert_eq!(end.0, rows.0);
        assert_eq!(end.1.unwrap() - rows.1.unwrap(), px(20.));
        scroll(20., cx);
        assert_eq!(tops(cx), end);
        scroll(1000., cx);
        assert_eq!(tops(cx), start);
    };
    wheel(cx);
    // A swipe to the side does not move the page, also when a part of it goes more down.
    let start = tops(cx);
    let swipe = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.hover("database", cx);
            let time = Instant::now();
            for (x, y, touch_phase) in [
                (-20., -2., TouchPhase::Started),
                (-3., -4., TouchPhase::Moved),
            ] {
                let swipe = ScrollEvent {
                    position: window.mouse_position(),
                    delta: ScrollDelta::Pixels(point(px(x), px(y))),
                    touch_phase,
                    ..ScrollEvent::default()
                };
                window.dispatch_event(swipe.to_platform_input(), cx);
            }
            time.elapsed()
        })
        .unwrap()
    };
    // For GPUI, an event that comes 28 ms after the last one starts a new swipe. Then try again.
    while swipe(cx) > Duration::from_millis(20) {
        scroll(1000., cx);
    }
    assert_eq!(tops(cx), start);
    click("tab-add", window, cx);
    pick(2, window, cx);
    wheel(cx);
    click(("tab-name", 0u32), window, cx);

    // The view scrolls to its rows. After that, the keys bring the rows back onto the screen.
    scroll(-1000., cx);
    scroll(1000., cx);
    scroll(-250., cx);
    click_cell(1, 0, window, cx);
    scroll(1000., cx);
    keys(&["down"], window, cx);
    shown(window, cx);
    click_cell(2, 0, window, cx);

    // With the sidebar hidden, a rename is in the title. The title comes onto the screen.
    click("toggle-sidebar", window, cx);
    let title_shows = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let view = window.find("database").bounds();
            window.find("database-title").bounds().top() >= view.top()
        })
        .unwrap()
    };
    click_cell(2, 0, window, cx);
    keys(&["down"], window, cx);
    assert!(!title_shows(cx));
    keys(&["cmd-shift-r"], window, cx);
    assert!(title_shows(cx));
    click("toggle-sidebar", window, cx);

    // The box of a filter is wider than the page. Its × goes on a second line, and still works.
    scroll(1000., cx);
    click("database-filter", window, cx);
    pick(1, window, cx);
    keys(&["'Book 7", "enter"], window, cx);
    assert_eq!(shown(window, cx), [["Book 7", ""]]);
    scroll(-150., cx);
    click(("filter-remove", 0u32), window, cx);
    assert!(shown(window, cx).len() > 1);
}
