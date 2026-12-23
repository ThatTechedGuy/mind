//! What: This file is responsible for testing the links between pages. The tests make links with
//! "[[", open them, read the backlinks, rename pages, and move a linked page to the Trash. One test
//! does the same with a database and its rows, which are also pages.
//! Why: a link must always go to its page, show its title of now, and tell the user when the page is
//! in the Trash. A rename must reach the open notes and the closed notes, also after a write that
//! failed.
//! How: each test types and clicks as the user does. The description of a row has the address of its
//! links. A second connection refuses a write, as a full disk does, or reads the saved text.

use std::{path::Path, thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementInputHandler, TestAppContext, Window,
    test::{TestInput, TestWindowExt as _},
};
use mind_core::{Database, FieldKind, PageId, PagesService};
use mind_editor::{link::page_address, page_links};
use rusqlite::Connection;

use crate::{
    databases::{Sample, click_cell, click_on_hover, open_database},
    links::click_text,
    page_tree::{name, wait_for_rows},
    rename_popover::open_popover,
    row_menu::{MOVE_TO_TRASH, OPEN_IN_SIDE_PEEK, menu_item},
    styles::styles,
    support::{TempFolder, click, keys, label, open_app, wait_for_saved, wait_until},
};

/// Makes a page for each title and text. A "@" in a text becomes a link to the first page.
fn pages(database: &Path, pages: &[(&str, &str)]) -> (PagesService, Vec<PageId>) {
    let service = PagesService::new(&Database::open(database).unwrap());
    let mut ids: Vec<PageId> = Vec::new();
    for (title, text) in pages {
        let id = block_on(service.add(title, vec![(*text).to_owned()])).unwrap();
        ids.push(id);
        if let Some(at) = text.find('@') {
            let (_, mut document) = block_on(service.open(id)).unwrap();
            let ops = page_links::insert(&document, 0, at..at + 1, ids[0].into(), pages[0].0);
            ops.iter().for_each(|op| _ = document.apply(op));
            let blocks = vec![document.blocks()[0].id()];
            block_on(service.save_changes(id, &document, blocks)).unwrap();
        }
    }
    (service, ids)
}

/// Opens the page of row `row` in the sidebar, and waits for its text.
fn open(row: u32, title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    click(("page-row", row), window, cx);
    wait_for_title(title, window, cx);
}

fn wait_for_title(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, "page-title").as_deref() == Some(title)
            && window.try_find(("block", 0u32)).is_some()
    });
}

/// Renames the first page of the sidebar from its menu, which leaves the open note as it is.
fn rename(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    open_popover(window, cx);
    keys(&["cmd-a", &format!("'{title}"), "enter"], window, cx);
}

/// Waits until the menu of "[[" shows exactly `items`.
fn wait_for_menu(items: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        let shown = (0u32..).map_while(|item| label(window, ("link-item", item)));
        shown.eq(items.iter().copied())
    });
}

fn wait_for_text(block: u32, text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, ("block", block)).as_deref() == Some(text)
    });
}

/// Waits for the alert `message`, and closes it.
fn close_alert(message: &str, cx: &mut TestAppContext) {
    for _ in 0..1000 {
        cx.run_until_parked();
        if cx.has_pending_prompt() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(cx.pending_prompt().unwrap().0, message);
    cx.simulate_prompt_answer("OK");
    cx.run_until_parked();
}

fn link(text: &str, page: PageId) -> Option<String> {
    Some(format!("{text}: link {}", page_address(page.into())))
}

#[gpui_kit::test]
fn two_brackets_link_to_a_page_with_the_keys_the_mouse_and_a_new_page(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let (service, ids) = pages(&database, &[("Plan B", ""), ("Planets", ""), ("Notes", "")]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan B", 0), ("Planets", 0), ("Notes", 0)], window, cx);
    open(2, "Notes", window, cx);
    click(("block", 0u32), window, cx);

    // "[[" shows the pages, the last opened first. The typed text makes the list shorter.
    keys(&["'See [["], window, cx);
    wait_for_menu(&["Notes", "Planets", "Plan B"], window, cx);
    keys(&["'plan"], window, cx);
    wait_for_menu(&["Planets", "Plan B", "New page “plan”"], window, cx);

    // ↑ goes around to the last item. Esc closes the menu, and the text stays.
    keys(&["up", "up", "escape"], window, cx);
    wait_for_menu(&[], window, cx);
    wait_for_text(0, "See [[plan", window, cx);

    // ↓ and Enter pick the second page. The caret is after the link, and typed text is plain.
    keys(&["enter", "'[[plan"], window, cx);
    wait_for_menu(&["Planets", "Plan B", "New page “plan”"], window, cx);
    keys(&["down", "enter", "'."], window, cx);
    wait_for_text(1, "Plan B.", window, cx);
    assert_eq!(styles(1, window, cx), link("Plan B", ids[0]));

    // ⌘Z takes back the typed text, and then the link. "[[plan" comes back.
    keys(&["cmd-z", "cmd-z"], window, cx);
    wait_for_text(1, "[[plan", window, cx);
    assert_eq!(styles(1, window, cx), None);

    // A click picks a page. An Enter before the answer of the database waits for it.
    keys(&["enter", "'[[planet"], window, cx);
    wait_for_menu(&["Planets", "New page “planet”"], window, cx);
    click(("link-item", 0u32), window, cx);
    wait_for_text(2, "Planets", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.input(" and [[plan b", cx);
        window.press("enter", cx);
    })
    .unwrap();
    wait_for_text(2, "Planets and Plan B", window, cx);
    keys(&["enter"], window, cx);
    wait_for_text(3, "", window, cx);

    // "New page" makes a page inside this one, with the typed title.
    keys(&["'[[Trip/Rome"], window, cx);
    wait_for_menu(&["New page “Trip/Rome”"], window, cx);
    keys(&["enter"], window, cx);
    wait_for_text(3, "Trip/Rome", window, cx);
    let rows = [
        ("Plan B", 0),
        ("Planets", 0),
        ("Notes", 0),
        ("Trip/Rome", 1),
    ];
    wait_for_rows(&rows, window, cx);
    let made = block_on(service.list()).unwrap().last().unwrap().id();
    assert_eq!(styles(3, window, cx), link("Trip/Rome", made));

    // A click on the link opens the page in this tab. Its backlink goes back.
    click_text(3, window, cx);
    wait_for_title("Trip/Rome", window, cx);
    assert_eq!(cx.opened_url(), None);
    wait_until(window, cx, |window| {
        label(window, "backlinks").as_deref() == Some("1 backlink")
    });
}

#[gpui_kit::test]
fn backlinks_are_closed_at_first_and_follow_the_links(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let list = [
        ("Plan", "Text"),
        ("Trip", "See @"),
        ("Home", "@"),
        ("Other", ""),
    ];
    pages(&folder.paths().database, &list);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(
        &[("Plan", 0), ("Trip", 0), ("Home", 0), ("Other", 0)],
        window,
        cx,
    );
    let backlinks = |count: Option<&str>, cx: &mut TestAppContext| {
        wait_until(window, cx, |window| {
            label(window, "backlinks").as_deref() == count
        });
    };

    open(0, "Plan", window, cx);
    backlinks(Some("2 backlinks"), cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find(("backlink", 0u32)).is_none());
    })
    .unwrap();
    click("backlinks", window, cx);
    wait_until(window, cx, |window| {
        label(window, ("backlink", 0u32)).as_deref() == Some("Home")
            && label(window, ("backlink", 1u32)).as_deref() == Some("Trip")
    });
    click(("backlink", 1u32), window, cx);
    wait_for_title("Trip", window, cx);
    backlinks(None, cx);

    // The link goes with its text, and the page in the side peek shows it after the save.
    menu_item(0, OPEN_IN_SIDE_PEEK, window, cx);
    backlinks(Some("2 backlinks"), cx);
    cx.update_window(window, |_, window, cx| {
        window.within("page-content").click(("block", 0u32), cx);
        window.press(crate::support::text_key("cmd-a"), cx);
        window.press("backspace", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(300));
    backlinks(Some("1 backlink"), cx);
    menu_item(2, MOVE_TO_TRASH, window, cx);
    backlinks(None, cx);
}

#[gpui_kit::test]
fn a_rename_changes_the_links_in_open_and_closed_notes(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let list = [("Plan", ""), ("Open", "See @ now"), ("Closed", "@")];
    let (service, ids) = pages(&folder.paths().database, &list);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Open", 0), ("Closed", 0)], window, cx);
    open(1, "Open", window, cx);
    click(("block", 0u32), window, cx);
    keys(&["cmd-right", "'!"], window, cx);

    // The title changes at each key, and the links wait for the end of the typing.
    menu_item(0, OPEN_IN_SIDE_PEEK, window, cx);
    wait_until(window, cx, |window| window.try_find("side-peek").is_some());
    wait_until(window, cx, |window| {
        window.within("side-peek").try_find("page-title").is_some()
    });
    cx.update_window(window, |_, window, cx| {
        window.within("side-peek").click("page-title", cx);
        window.press(crate::support::text_key("cmd-right"), cx);
        for letter in [" ", "2", "7"] {
            window.input(letter, cx);
        }
    })
    .unwrap();
    wait_for_rows(&[("Plan 27", 0), ("Open", 0), ("Closed", 0)], window, cx);
    cx.executor().advance_clock(Duration::from_millis(900));
    cx.run_until_parked();
    wait_for_saved(&service, ids[2], &["Plan"]);
    let text = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let page = window.within("page-content");
            let block = page.try_find(("block", 0u32))?;
            block.label().map(str::to_owned)
        })
        .unwrap()
    };
    assert_eq!(text(cx).as_deref(), Some("See Plan now!"));
    cx.executor().advance_clock(Duration::from_millis(200));
    assert_eq!(text(cx).as_deref(), Some("See Plan 27 now!"));
    wait_for_saved(&service, ids[2], &["Plan 27"]);
    wait_for_saved(&service, ids[1], &["See Plan 27 now!"]);

    // ⌘Z takes back the typed "!", and not the new title.
    cx.update_window(window, |_, window, cx| {
        window.within("page-content").click(("block", 0u32), cx);
        window.press(crate::support::text_key("cmd-z"), cx);
    })
    .unwrap();
    assert_eq!(text(cx).as_deref(), Some("See Plan 27 now"));

    // With one page on the screen, each id is there one time.
    keys(&["escape", "escape"], window, cx);
    wait_until(window, cx, |window| window.try_find("side-peek").is_none());
    // A note that opens before the end of the wait already has the new title.
    name(0, "Goal", window, cx);
    open(2, "Closed", window, cx);
    wait_for_text(0, "Goal", window, cx);
    // The app stops before the end of the wait, and saves the links.
    name(0, "Last", window, cx);
    cx.quit();
    wait_for_saved(&service, ids[1], &["See Last now"]);
}

#[gpui_kit::test]
fn a_rename_keeps_the_text_that_the_user_composes(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let long = "Plan for the summer";
    pages(
        &folder.paths().database,
        &[(long, ""), ("Trip", "See @ now")],
    );
    cx.executor().allow_parking();
    let (window, main) = open_app(folder.paths(), cx);
    wait_for_rows(&[(long, 0), ("Trip", 0)], window, cx);
    open(1, "Trip", window, cx);
    let input = |window: &mut Window, cx: &mut App, run: fn(&mut TestInput, &mut App)| {
        let editor = main.read(cx).tabs().read(cx).active_editor();
        let editor = editor.expect("the note is open").clone();
        let bounds = window.find("editor").bounds();
        let mut input = TestInput::new(ElementInputHandler::new(bounds, editor), window);
        run(&mut input, cx);
    };
    // The links get a longer title and then a shorter one, between the "´" and the "é".
    for (title, text) in [
        (
            "The plan for the long summer",
            "See The plan for the long summer nowé",
        ),
        ("X", "See X nowéé"),
    ] {
        rename(title, window, cx);
        click(("block", 0u32), window, cx);
        keys(&["cmd-right"], window, cx);
        cx.update_window(window, |_, window, cx| {
            input(window, cx, |input, cx| {
                input.compose_text(None, "´", Some(1..1), cx)
            });
        })
        .unwrap();
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            input(window, cx, |input, cx| input.commit_text("é", cx));
        })
        .unwrap();
        wait_for_text(0, text, window, cx);
    }
}

#[gpui_kit::test]
fn a_link_to_a_page_in_the_trash_looks_different_and_tells_the_user(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let list = [("Plan", ""), ("Trip", "@")];
    let (_, ids) = pages(&folder.paths().database, &list);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Trip", 0)], window, cx);
    open(1, "Trip", window, cx);
    let works = link("Plan", ids[0]);
    assert_eq!(styles(0, window, cx), works);

    menu_item(0, MOVE_TO_TRASH, window, cx);
    wait_for_rows(&[("Trip", 0)], window, cx);
    let gone = works
        .clone()
        .map(|link| link + "; linked page in the Trash");
    assert_eq!(styles(0, window, cx), gone);
    click_text(0, window, cx);
    close_alert("This page is not in your notes", cx);
    wait_for_title("Trip", window, cx);

    // Undo takes the page back, and the link works again.
    click("undo", window, cx);
    wait_for_rows(&[("Plan", 0), ("Trip", 0)], window, cx);
    assert_eq!(styles(0, window, cx), works);
    click_text(0, window, cx);
    wait_for_title("Plan", window, cx);
}

#[gpui_kit::test]
fn a_write_that_fails_tells_the_user_and_the_next_start_does_it(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let (service, ids) = pages(&database, &[("Plan", ""), ("Trip", "@")]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Trip", 0)], window, cx);
    let other = Connection::open(&database).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER no_text BEFORE UPDATE OF text ON block \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END; \
             CREATE TRIGGER no_page BEFORE INSERT ON page \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();

    // The links keep the old title, and the title is new.
    name(0, "Goal", window, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    close_alert("Mind could not change the links to the page", cx);
    wait_for_rows(&[("Goal", 0), ("Trip", 0)], window, cx);
    wait_for_saved(&service, ids[1], &["Plan"]);

    // A note that opens now has the new title, and an edit saves it. The next rename also does the
    // work that failed.
    open(1, "Trip", window, cx);
    wait_for_text(0, "Goal", window, cx);
    other.execute_batch("DROP TRIGGER no_text;").unwrap();
    click(("block", 0u32), window, cx);
    keys(&["cmd-right", "'!"], window, cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&service, ids[1], &["Goal!"]);
    rename("Way", window, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    wait_for_text(0, "Way!", window, cx);
    wait_for_saved(&service, ids[1], &["Way!"]);

    // A new page that fails keeps the typed text.
    open(0, "Way", window, cx);
    click(("block", 0u32), window, cx);
    keys(&["'[[Rome"], window, cx);
    wait_for_menu(&["New page “Rome”"], window, cx);
    keys(&["enter"], window, cx);
    close_alert("Mind could not make the note", cx);
    wait_for_text(0, "[[Rome", window, cx);
    other.execute_batch("DROP TRIGGER no_page;").unwrap();

    // The next start of Mind changes the links of a rename that failed.
    other
        .execute_batch(
            "CREATE TRIGGER no_text BEFORE UPDATE OF text ON block WHEN old.text = 'Way!' \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();
    rename("Goal", window, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    close_alert("Mind could not change the links to the page", cx);
    other.execute_batch("DROP TRIGGER no_text;").unwrap();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Goal", 0), ("Trip", 0)], window, cx);
    wait_for_saved(&service, ids[1], &["Goal!"]);
}

#[gpui_kit::test]
fn a_title_that_the_database_refuses_goes_out_of_the_links(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let list = [("Plan", ""), ("Open", "See @"), ("Closed", "@")];
    let (service, ids) = pages(&database, &list);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Open", 0), ("Closed", 0)], window, cx);
    let other = Connection::open(&database).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER no_title BEFORE UPDATE OF title ON page \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();

    // The note opens before the answer of the database, thus the links change at once.
    cx.update_window(window, |_, window, cx| {
        window.double_click(("page-row", 0u32), cx);
        window.render_frame(cx);
        window.input("Goal", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.click(("page-row", 1u32), cx);
    })
    .unwrap();
    close_alert("Mind could not save the title", cx);
    wait_for_title("Open", window, cx);
    wait_for_rows(&[("Plan", 0), ("Open", 0), ("Closed", 0)], window, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    wait_for_text(0, "See Plan", window, cx);
    wait_for_saved(&service, ids[1], &["See Plan"]);
    wait_for_saved(&service, ids[2], &["Plan"]);
}

#[gpui_kit::test]
fn a_quit_after_a_rename_that_failed_saves_the_last_title(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let database = folder.paths().database;
    let (service, ids) = pages(&database, &[("Plan", ""), ("Trip", "@")]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    wait_for_rows(&[("Plan", 0), ("Trip", 0)], window, cx);
    open(1, "Trip", window, cx);
    let other = Connection::open(&database).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER no_text BEFORE UPDATE OF text ON block \
             BEGIN SELECT RAISE(ABORT, 'disk is full'); END;",
        )
        .unwrap();
    rename("Goal", window, cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    close_alert("Mind could not change the links to the page", cx);
    other.execute_batch("DROP TRIGGER no_text;").unwrap();

    // The edit saves the title that the database does not have in its links.
    click(("block", 0u32), window, cx);
    keys(&["cmd-right", "'!"], window, cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    wait_for_saved(&service, ids[1], &["Goal!"]);
    rename("Way", window, cx);
    cx.quit();
    wait_for_saved(&service, ids[1], &["Way!"]);
}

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
