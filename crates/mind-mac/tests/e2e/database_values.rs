//! What: This file is responsible for testing the values that the user picks in place of typing them: a
//! choice, many choices, a day in the calendar, and the pages of another database.
//! Why: these values are ids in the file. A wrong pick puts the wrong value on a row, and the user can
//! not see that in a text.
//! How: the tests use the keys, as a person with no mouse, and then the mouse for the parts that need
//! it. They read the cells on the screen, and then the same values from the file.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::FieldKind;

use crate::{
    databases::{Sample, click_cell, click_on_hover, labels, open_database, pick, saved, shown},
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// The value in front of the text of an open list, or `None` when it is empty.
fn picked(window: AnyWindowHandle, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        label(window, "value-picked")
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_user_picks_makes_and_changes_choices(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Choice, FieldKind::Choices];
    let rows: [&[&str]; 2] = [&["Dune", "Read", "Old, Long"], &["Emma", "", ""]];
    let sample = Sample::new(&folder, &kinds, &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // Enter on an empty value picks nothing. The typed letters find the choice, and Enter picks it.
    click_cell(1, 1, window, cx);
    keys(&["enter", "enter"], window, cx);
    assert_eq!(shown(window, cx)[1], ["Emma", "", ""]);
    keys(&["'rea", "enter"], window, cx);
    assert_eq!(shown(window, cx)[1], ["Emma", "Read", ""]);

    // A new name makes a choice, and takes the place of the old one, which shows until then.
    keys(&["enter", "'Next"], window, cx);
    assert_eq!(picked(window, cx).as_deref(), Some("Read"));
    assert_eq!(labels("value-option", window, cx), ["Make “Next”"]);
    keys(&["enter"], window, cx);
    assert_eq!(shown(window, cx)[1], ["Emma", "Next", ""]);

    // A field of many choices keeps its list open. A second pick takes the choice out, and Backspace
    // in the empty text takes out the last one.
    keys(
        &["right", "enter", "down", "enter", "down", "enter"],
        window,
        cx,
    );
    assert_eq!(shown(window, cx)[1][2], "Old, Long");
    keys(&["up", "enter"], window, cx);
    assert_eq!(shown(window, cx)[1][2], "Long");
    assert_eq!(picked(window, cx).as_deref(), Some("Long"));
    keys(&["backspace", "'Old", "enter", "escape"], window, cx);
    assert_eq!(shown(window, cx)[1], ["Emma", "Next", "Old"]);

    // The `…` of a choice gives it a new name on each row.
    keys(&["left", "enter"], window, cx);
    click_on_hover(
        ("value-option", 0u32),
        ("value-option-edit", 0u32),
        window,
        cx,
    );
    keys(&["cmd-a", "'Done", "enter"], window, cx);
    assert_eq!(labels("value-option", window, cx), ["Done", "Next"]);
    keys(&["escape"], window, cx);
    let screen = shown(window, cx);
    assert_eq!(screen[0][1], "Done");
    assert_eq!(saved(&sample, window, cx), screen);

    // A choice that goes leaves each row, and Undo brings it back.
    keys(&["enter"], window, cx);
    click_on_hover(
        ("value-option", 0u32),
        ("value-option-edit", 0u32),
        window,
        cx,
    );
    click("value-choice-remove", window, cx);
    keys(&["escape"], window, cx);
    assert_eq!(shown(window, cx)[0][1], "");
    keys(&["cmd-z"], window, cx);
    assert_eq!(shown(window, cx), screen);
}

#[gpui_kit::test]
fn a_day_comes_from_the_calendar_or_from_text(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: [&[&str]; 1] = [&["Dune", "2026-12-23"]];
    let sample = Sample::new(&folder, &[FieldKind::Date], &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    click_cell(0, 1, window, cx);
    keys(&["'2026-02-03", "enter"], window, cx);
    assert_eq!(shown(window, cx)[0][1], "Feb 3, 2026");
    keys(&["enter", "'x", "enter"], window, cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("value-problem").is_some());
    })
    .unwrap();
    // The calendar shows again with the old day, and Esc keeps it.
    keys(&["backspace"], window, cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("value-calendar").is_some());
    })
    .unwrap();
    keys(&["escape"], window, cx);
    assert_eq!(shown(window, cx)[0][1], "Feb 3, 2026");

    // February 2026 starts on a Sunday, thus the 5th is in the first week, on the fifth day.
    keys(&["enter"], window, cx);
    cx.update_window(window, |_, window, cx| {
        window.click_at("value-calendar", point(px(156.), px(98.)), cx);
    })
    .unwrap();
    let screen = shown(window, cx);
    assert_eq!(screen[0][1], "Feb 5, 2026");
    assert_eq!(saved(&sample, window, cx), screen);
}

#[gpui_kit::test]
fn a_field_links_to_the_rows_of_another_database(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let books = Sample::new(&folder, &[], &[&["Dune"], &["Emma"]]);
    let people = Sample::new(&folder, &[], &[&["Frank Herbert"], &["Jane Austen"]]);
    block_on(people.pages.rename(people.id, "People")).unwrap();
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // The last type of the menu asks for the database. The new field gets a name at once.
    click("database-add-field", window, cx);
    pick(8, window, cx);
    pick(2, window, cx);
    keys(&["'Author", "enter"], window, cx);
    assert_eq!(labels("database-column", window, cx), ["Name", "Author"]);

    click_cell(0, 1, window, cx);
    keys(&["enter"], window, cx);
    assert_eq!(
        labels("value-option", window, cx),
        ["Frank Herbert", "Jane Austen"]
    );
    keys(&["'frank", "enter", "escape"], window, cx);
    let screen = shown(window, cx);
    assert_eq!(screen, [["Dune", "Frank Herbert"], ["Emma", ""]]);
    assert_eq!(saved(&books, window, cx), screen);

    // The button of the cell opens the linked page next to the database.
    click_on_hover("database-cell-0-1", "database-open-0-1", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_some()
            && window.within("side-peek").try_find("editor").is_some()
    });
}
