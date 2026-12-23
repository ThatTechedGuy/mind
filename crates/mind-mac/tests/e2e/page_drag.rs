//! What: This file is responsible for testing the drag of a page in the tree of the sidebar.
//! Why: the user puts the pages in order and nests them with the mouse. A page must land where the
//! line or the fill showed, also after a restart, and a wrong drop must be easy to take back.
//! How: it drags rows above, below, and into other rows, onto their own places, and out of the
//! sidebar. It reads the line or the fill before the mouse up, and the rows after it. It compares
//! the places in the database before a drop and after Undo. Then it drops a page between two pages
//! with equal keys, opens the app again, and drags the first of many pages to the end of the list,
//! which scrolls.

use std::{path::Path, thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Pixels, Point, TestAppContext, Window, point, px,
    test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    page_tree::{click_in_row, wait_for_rows},
    support::{TempFolder, click, label, open_app, wait_until},
    table_drag::drag_and_read,
};

/// The part of a row under the pointer at the drop.
#[derive(Clone, Copy)]
pub enum Part {
    Top,
    Middle,
    Bottom,
}

/// What shows the drop: the depth of the line, or whether the fill shows.
#[derive(Debug, PartialEq)]
pub enum Shown {
    Line(String),
    Fill,
    Nothing,
}

fn shown(window: &Window) -> Shown {
    match label(window, "page-drop-line") {
        Some(depth) => Shown::Line(depth),
        None if window.try_find("page-drop-fill").is_some() => Shown::Fill,
        None => Shown::Nothing,
    }
}

pub fn line(depth: usize) -> Shown {
    Shown::Line(depth.to_string())
}

/// Drags the row `from` to `part` of the row `to`. Returns what showed just before the mouse up.
pub fn drag(
    from: u32,
    to: u32,
    part: Part,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Shown {
    drag_row(("page-row", from), ("page-row", to), part, window, cx)
}

/// Drags the row `from` to `part` of the row `to`, as `drag` does, in each section.
pub fn drag_row(
    from: (&'static str, u32),
    to: (&'static str, u32),
    part: Part,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Shown {
    let path = |_, window: &Window| {
        let row = window.find(to).bounds();
        let y = match part {
            Part::Top => row.top() + px(2.),
            Part::Middle => row.center().y,
            Part::Bottom => row.bottom() - px(2.),
        };
        vec![point(row.center().x, y)]
    };
    drag_and_read(from, path, shown, window, cx)
}

/// The title of a page, the title of its parent, and its order key.
type Place = (String, Option<String>, String);

/// The place of each page in the database.
fn places(database: &Path) -> Vec<Place> {
    rusqlite::Connection::open(database)
        .unwrap()
        .prepare(
            "SELECT title, (SELECT title FROM page AS parent WHERE parent.id = page.parent_id), \
             tree_key FROM page ORDER BY id",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Waits until the database has `want`. The app writes on its own database thread.
fn wait_for_places(database: &Path, want: &[Place]) {
    for _ in 0..1000 {
        if places(database) == want {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(places(database), want);
}

/// Waits until the first pages of the top level in the database are `titles`. The app reads the
/// same tree at its start.
fn wait_for_top(service: &PagesService, titles: &[&str]) {
    let top = || -> Vec<String> {
        let tree = block_on(service.tree()).unwrap();
        let ids = tree.children(None).iter().take(titles.len());
        ids.map(|&id| tree.page(id).unwrap().title().to_owned())
            .collect()
    };
    for _ in 0..1000 {
        if top() == titles {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(top(), titles);
}

#[gpui_kit::test]
fn a_drag_moves_a_page_to_the_line_or_into_the_fill(
    cx: &mut TestAppContext,
    restart: &mut TestAppContext,
    long: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let [_, b, _, _] =
        ["A", "B", "C", "D"].map(|title| block_on(service.add(title, Vec::new())).unwrap());
    for title in ["B1", "B2"] {
        let page = block_on(service.create(Some(b))).unwrap();
        block_on(service.rename(page.id(), title)).unwrap();
    }
    let first = places(&paths.database);
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);
    let start = [("A", 0), ("B", 0), ("C", 0), ("D", 0)];
    wait_for_rows(&start, window, cx);

    // Above a page. Only the row of D changes in the database, and Undo puts back its exact place.
    assert_eq!(drag(3, 1, Part::Top, window, cx), line(0));
    wait_for_rows(&[("A", 0), ("D", 0), ("B", 0), ("C", 0)], window, cx);
    click("undo", window, cx);
    wait_for_rows(&start, window, cx);
    wait_for_places(&paths.database, &first);
    wait_until(window, cx, |window| window.try_find("undo").is_none());

    // Into a closed page: the row has a fill, and the page opens and shows D at its end.
    assert_eq!(drag(3, 1, Part::Middle, window, cx), Shown::Fill);
    let nested = [("A", 0), ("B", 0), ("B1", 1), ("B2", 1), ("D", 1), ("C", 0)];
    wait_for_rows(&nested, window, cx);

    // A drop into its own branch, at its own place, or out of the sidebar shows nothing and
    // writes nothing. The Undo bar still takes back the last real move.
    let mut want = first.clone();
    want[3].1 = Some("B".to_owned());
    want[3].2 = "00000003".to_owned();
    wait_for_places(&paths.database, &want);
    for (from, to, part) in [
        (1, 3, Part::Middle),
        (1, 1, Part::Middle),
        (1, 2, Part::Top),
        (0, 1, Part::Top),
        (4, 1, Part::Middle),
        (3, 2, Part::Bottom),
    ] {
        assert_eq!(drag(from, to, part, window, cx), Shown::Nothing);
    }
    let out = |at, _: &Window| vec![at, point(px(700.), px(400.))];
    let outside = drag_and_read(("page-row", 0), out, shown, window, cx);
    assert_eq!(outside, Shown::Nothing);
    wait_for_rows(&nested, window, cx);
    assert_eq!(places(&paths.database), want);

    // Below an open page is the first place inside it. Below the last page inside a page is the
    // last place inside it, and past the last row is the end of the top level.
    assert_eq!(drag(5, 1, Part::Bottom, window, cx), line(1));
    let below = [("A", 0), ("B", 0), ("C", 1), ("B1", 1), ("B2", 1), ("D", 1)];
    wait_for_rows(&below, window, cx);
    assert_eq!(drag(3, 5, Part::Bottom, window, cx), line(1));
    let past = |_, window: &Window| {
        let row = window.find(("page-row", 5u32)).bounds();
        vec![row.center() + point(px(0.), px(60.))]
    };
    assert_eq!(
        drag_and_read(("page-row", 3), past, shown, window, cx),
        line(0)
    );
    let end = [("A", 0), ("B", 0), ("C", 1), ("D", 1), ("B1", 1), ("B2", 0)];
    wait_for_rows(&end, window, cx);

    // B and all the pages inside it move together, also while B is closed.
    click_in_row("page-row-chevron", 1, window, cx);
    wait_for_rows(&[("A", 0), ("B", 0), ("B2", 0)], window, cx);
    assert_eq!(drag(1, 0, Part::Top, window, cx), line(0));
    wait_for_rows(&[("B", 0), ("A", 0), ("B2", 0)], window, cx);
    click_in_row("page-row-chevron", 0, window, cx);
    let whole = [("B", 0), ("C", 1), ("D", 1), ("B1", 1), ("A", 0), ("B2", 0)];
    wait_for_rows(&whole, window, cx);
    wait_for_top(&service, &["B", "A", "B2"]);
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();

    // Only B is in the Trash, as an older build left it, thus the pages inside it show at the top
    // level. D and A have the same key there, as two pages with different parents can have. A drop
    // between them lands there, also after a restart.
    let same_key = "UPDATE page SET tree_key = '00000001' WHERE title IN ('D', 'A')";
    let db = rusqlite::Connection::open(&paths.database).unwrap();
    db.execute(same_key, []).unwrap();
    db.execute(
        "UPDATE page SET tree_key = '00000000' WHERE title IN ('B', 'C')",
        [],
    )
    .unwrap();
    db.execute("UPDATE page SET trashed_at = 1 WHERE title = 'B'", [])
        .unwrap();
    restart.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), restart);
    let equal = [("C", 0), ("A", 0), ("D", 0), ("B2", 0), ("B1", 0)];
    wait_for_rows(&equal, window, restart);
    assert_eq!(drag(3, 2, Part::Top, window, restart), line(0));
    let between = [("C", 0), ("A", 0), ("B2", 0), ("D", 0), ("B1", 0)];
    wait_for_rows(&between, window, restart);
    wait_for_top(&service, &["C", "A", "B2", "D", "B1"]);
    restart
        .update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    restart.run_until_parked();

    // A long list scrolls while the pointer stays near its bottom edge, thus C goes to the end.
    for number in 1..=60 {
        block_on(service.add(&format!("Page {number}"), Vec::new())).unwrap();
    }
    long.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), long);
    let title = |index: u32, title: &'static str| {
        move |window: &mut Window| label(window, ("page-row", index)).as_deref() == Some(title)
    };
    wait_until(window, long, title(0, "C"));
    let down = |at: Point<Pixels>, window: &Window| {
        let bottom = window.find("open-settings").bounds().top();
        vec![point(at.x, bottom - px(6.)); 40]
    };
    assert_eq!(
        drag_and_read(("page-row", 0), down, shown, window, long),
        line(0)
    );
    wait_until(window, long, title(64, "C"));
    wait_until(window, long, title(63, "Page 60"));
}
