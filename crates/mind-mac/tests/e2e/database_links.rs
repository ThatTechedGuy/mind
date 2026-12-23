//! What: This file is responsible for testing quick find and the links with a database and its rows.
//! The test finds them, links to them, renames them, and opens their backlinks.
//! Why: a database and a row are pages, thus all that works for a page must also work for them. But a
//! cell changes the title of a row in a different way than the title input does.
//! How: the test types and clicks as the user does, and reads the saved text of the note with the links.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::FieldKind;

use crate::{
    databases::{Sample, click_cell, click_on_hover, open_database},
    links::click_text,
    page_links::{open, rename, wait_for_menu, wait_for_text, wait_for_title},
    page_tree::wait_for_rows,
    support::{TempFolder, click, keys, label, open_app, wait_for_saved, wait_until},
};

#[gpui_kit::test]
fn a_database_and_its_rows_work_as_pages(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: [&[&str]; 2] = [&["Dune", "Sand"], &["Emma", "Tea"]];
    let sample = Sample::new(&folder, &[FieldKind::Text], &rows);
    let note = block_on(sample.pages.add("Note", vec![String::new()])).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Books", 0), ("Note", 0)], window, cx);

    // Quick find has the database and the row, also with a typing error.
    for (typed, title) in [("boosk", "Books"), ("dnue", "Dune")] {
        keys(&["cmd-p", "cmd-a", &format!("'{typed}")], window, cx);
        wait_until(window, cx, |window| {
            label(window, ("search-item", 1u32)).as_deref() == Some(title)
        });
    }
    keys(&["escape"], window, cx);

    // "[[" links to both.
    open(1, "Note", window, cx);
    click(("block", 0u32), window, cx);
    for (typed, title) in [("'[[books", "Books"), ("' [[dune", "Dune")] {
        keys(&[typed], window, cx);
        wait_for_menu(&[title], window, cx);
        keys(&["enter"], window, cx);
    }
    wait_for_text(0, "Books Dune", window, cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&sample.pages, note, &["Books Dune"]);

    // A new title in a cell, its Undo, and a new title of the database change the links.
    open_database(window, cx);
    click_cell(0, 0, window, cx);
    for (typed, text) in [
        (&["'Dust", "enter"][..], "Books Dust"),
        (&["cmd-z"][..], "Books Dune"),
    ] {
        keys(typed, window, cx);
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        wait_for_saved(&sample.pages, note, &[text]);
    }
    rename("Shelf", window, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    wait_for_saved(&sample.pages, note, &["Shelf Dune"]);

    // The database and the page of the row show the note that links to them.
    let backlink = |part: &'static str, cx: &mut TestAppContext| {
        wait_until(window, cx, |window| {
            let part = window.within(part);
            let backlinks = part.try_find("backlinks");
            backlinks.is_some_and(|it| it.label() == Some("1 backlink"))
        });
    };
    backlink("database", cx);
    click_on_hover("database-cell-0-0", "database-open-0-0", window, cx);
    wait_until(window, cx, |window| window.try_find("side-peek").is_some());
    backlink("side-peek", cx);

    // A backlink in the side peek opens there, and the database stays in the tab.
    cx.update_window(window, |_, window, cx| {
        window.within("side-peek").click("backlinks", cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        let peek = window.within("side-peek");
        peek.try_find(("backlink", 0u32)).is_some()
    });
    cx.update_window(window, |_, window, cx| {
        window.within("side-peek").click(("backlink", 0u32), cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        let peek = window.within("side-peek");
        let title = peek.try_find("page-title");
        title.is_some_and(|it| it.label() == Some("Note")) && window.try_find("database").is_some()
    });
    keys(&["escape", "escape"], window, cx);
    wait_until(window, cx, |window| window.try_find("side-peek").is_none());
    click("backlinks", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("backlink", 0u32)).as_deref() == Some("Note")
    });
    click(("backlink", 0u32), window, cx);
    wait_for_title("Note", window, cx);

    // A click on the link opens the database.
    click_text(0, window, cx);
    wait_until(window, cx, |window| window.try_find("database").is_some());
}
