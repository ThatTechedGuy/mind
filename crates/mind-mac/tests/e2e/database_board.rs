//! What: This file is responsible for testing the board view of a database. The tests move a card to
//! another column with the mouse and with the keys, add a card, and move a card to the Trash.
//! Why: a drag changes a value of a row. A drop in the wrong column, or a move with no Undo, damages
//! the data of the user.
//! How: the tests make the board from the `+` next to the views, drag a card with the mouse, and read the
//! cards of each column on the screen. Then they read the value from the file.

use gpui_kit::{
    AnyWindowHandle, AppContext as _, ScrollDelta, SharedString, TestAppContext, point, px,
    test::TestWindowExt as _,
};
use mind_core::FieldKind;

use crate::{
    databases::{Sample, labels, open_database, pick, saved, shown},
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// The titles of the cards of each column on the screen.
fn board(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Vec<String>> {
    let columns = labels("board-column", window, cx).len();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        (0..columns)
            .map(|column| {
                (0..)
                    .map_while(|card| {
                        label(window, SharedString::from(format!("card-{column}-{card}")))
                    })
                    .collect()
            })
            .collect()
    })
    .unwrap()
}

/// Drags the card `card` of the column `from` to the column `to`.
fn drag((from, card): (usize, usize), to: u32, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let id = SharedString::from(format!("card-{from}-{card}"));
        window.drag_to(id, ("board-column", to), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_moves_to_a_column_with_the_mouse_and_the_keys(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: [&[&str]; 3] = [&["Dune", "Read"], &["Emma", "Next"], &["Ulysses", "Read"]];
    let sample = Sample::new(&folder, &[FieldKind::Choice], &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    click("tab-add", window, cx);
    pick(2, window, cx);
    assert_eq!(labels("tab-name", window, cx), ["Table", "Board"]);
    assert_eq!(labels("board-column", window, cx), ["", "Read", "Next"]);
    let start: [&[&str]; 3] = [&[], &["Dune", "Ulysses"], &["Emma"]];
    assert_eq!(board(window, cx), start);

    // A drop in the same column changes nothing. A drop in another one gives the card its choice.
    drag((1, 0), 1, window, cx);
    assert_eq!(board(window, cx), start);
    drag((1, 0), 2, window, cx);
    let moved: [&[&str]; 3] = [&[], &["Ulysses"], &["Dune", "Emma"]];
    assert_eq!(board(window, cx), moved);
    // The first column has no choice, thus a card there loses its value.
    drag((2, 1), 0, window, cx);
    assert_eq!(board(window, cx)[0], ["Emma"]);

    // The arrows go from card to card, ⇧ moves the card, and ⌘Z takes a move back.
    keys(&["down", "right"], window, cx);
    keys(&["shift-right"], window, cx);
    let last: [&[&str]; 3] = [&["Emma"], &[], &["Dune", "Ulysses"]];
    assert_eq!(board(window, cx), last);
    keys(&["cmd-z", "cmd-z"], window, cx);
    assert_eq!(board(window, cx), moved);

    // The table of the same database shows the new value, also in the file.
    click(("tab-name", 0u32), window, cx);
    let screen = shown(window, cx);
    assert_eq!(screen[0], ["Dune", "Next"]);
    assert_eq!(saved(&sample, window, cx), screen);
}

#[gpui_kit::test]
fn a_new_card_gets_the_choice_and_a_card_goes_to_the_trash(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[], &[&["Dune"]]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    // A database with no choices gets a field for the columns.
    click("tab-add", window, cx);
    pick(2, window, cx);
    assert_eq!(
        labels("board-column", window, cx),
        ["", "Not started", "In progress", "Done"]
    );
    click(("database-group-add", 2u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find("value-editor").is_some()
    });
    keys(&["'Emma", "enter"], window, cx);
    assert_eq!(board(window, cx)[2], ["Emma"]);

    cx.update_window(window, |_, window, cx| {
        window.right_click("card-2-0", cx);
    })
    .unwrap();
    // The items are "Open", "Open in side peek", a line, and "Move to trash".
    pick(3, window, cx);
    wait_until(window, cx, |window| window.try_find("card-2-0").is_none());
    keys(&["cmd-z"], window, cx);
    wait_until(window, cx, |window| window.try_find("card-2-0").is_some());
    // Enter opens the card next to the board.
    keys(&["down", "enter"], window, cx);
    wait_until(window, cx, |window| {
        window.try_find("side-peek").is_some()
            && window.within("side-peek").try_find("editor").is_some()
    });

    click(("tab-name", 0u32), window, cx);
    let screen = shown(window, cx);
    assert_eq!(screen, [["Dune", ""], ["Emma", "In progress"]]);
    assert_eq!(saved(&sample, window, cx), screen);
}

/// The table goes down and to the side. The board and the second table then start at their first column and
/// their first row.
#[gpui_kit::test]
fn each_view_starts_at_its_first_row_and_field(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: Vec<Vec<String>> = (0..200)
        .map(|row| {
            [
                vec![format!("Row {row}")],
                vec![format!("Choice {}", row % 8); 8],
            ]
            .concat()
        })
        .collect();
    let rows: Vec<Vec<&str>> = (rows.iter())
        .map(|row| row.iter().map(String::as_str).collect())
        .collect();
    let rows: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    let _sample = Sample::new(&folder, &[FieldKind::Choice; 8], &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    let left = |id: &'static str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find((id, 0u32)).bounds().left() - window.find("database").bounds().left()
        })
        .unwrap()
    };
    let start = left("database-column", cx);
    let scroll = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            for delta in [point(px(0.), px(-900.)), point(px(-400.), px(0.))] {
                window.scroll("database-table", ScrollDelta::Pixels(delta), cx);
                window.render_frame(cx);
            }
        })
        .unwrap();
        assert!(left("database-column", cx) < start);
    };
    for (kind, first) in [(2, "board-column"), (1, "database-column")] {
        scroll(cx);
        click("tab-add", window, cx);
        pick(kind, window, cx);
        assert_eq!(left(first, cx), start);
        click(("tab-name", 0u32), window, cx);
        assert_eq!(left("database-column", cx), start);
        assert_eq!(shown(window, cx)[0][0], "Row 0");
    }

    // The first view takes the place of a view that goes.
    click(("tab-name", 2u32), window, cx);
    scroll(cx);
    cx.update_window(window, |_, window, cx| {
        window.right_click(("tab-name", 2u32), cx);
    })
    .unwrap();
    pick(1, window, cx);
    assert_eq!(labels("tab-name", window, cx), ["Table", "Board"]);
    assert_eq!(left("database-column", cx), start);
    assert_eq!(shown(window, cx)[0][0], "Row 0");
}
