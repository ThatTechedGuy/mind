//! What: This file is responsible for testing the commands on the fields and the views of a database: add,
//! rename, change the type, hide, move, and remove a field, and the filter, the sort, and the group of
//! each view.
//! Why: these commands change all the rows. A type that loses values must tell the user, and each
//! command must have Undo. Each view must keep its own settings.
//! How: the tests click the names of the columns and the items of the menus as the user does. They
//! read the names and the cells on the screen, and open the app again to read what the file keeps.

use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{FieldKind, Filter, FilterTest, Value, View};

use crate::{
    databases::{Sample, cells, click_cell, labels, open_database, pick, saved, shown},
    row_menu::{OPEN_IN_NEW_WINDOW, menu_item},
    slow_writes::close_alert,
    support::{TempFolder, click, keys, label, open_app, wait_until},
};

/// The first items of the menu of a field that can give groups.
pub const RENAME: usize = 0;
pub const CHANGE_TYPE: usize = 1;
const SORT_DESCENDING: usize = 4;
const FILTER: usize = 5;
const GROUP: usize = 6;
const MOVE_LEFT: usize = 8;
const HIDE: usize = 10;
const DELETE: usize = 11;

/// Clicks the name of the column `column`, and the item at `item` of its menu.
pub fn field_menu(column: u32, item: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    click(("database-column", column), window, cx);
    pick(item, window, cx);
}

/// The first cell of each row on the screen.
fn titles(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    let rows = shown(window, cx);
    rows.into_iter().map(|mut row| row.remove(0)).collect()
}

/// The names of the groups on the screen.
fn groups(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    labels("database-group", window, cx)
}

#[gpui_kit::test]
fn a_field_changes_and_each_command_has_undo(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Text, FieldKind::Checkbox];
    let rows: [&[&str]; 3] = [
        &["Dune", "12", "Yes"],
        &["Emma", "many", ""],
        &["Ulysses", "", ""],
    ];
    let sample = Sample::new(&folder, &kinds, &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    let names = |cx: &mut TestAppContext| labels("database-column", window, cx);

    // The name opens in its place. Esc keeps the old name.
    field_menu(1, RENAME, window, cx);
    keys(&["'Copies", "enter"], window, cx);
    field_menu(1, RENAME, window, cx);
    keys(&["'Other", "escape"], window, cx);
    assert_eq!(names(cx), ["Name", "Copies", "Checkbox"]);

    // Text to number: "many" goes, and Mind tells it. Undo brings it back.
    field_menu(1, CHANGE_TYPE, window, cx);
    pick(2, window, cx);
    assert!(cx.has_pending_prompt(), "Mind tells that a value went");
    cx.simulate_prompt_answer("OK");
    let values = |cx: &mut TestAppContext| -> Vec<String> {
        let rows = shown(window, cx);
        rows.into_iter().map(|mut row| row.remove(1)).collect()
    };
    assert_eq!(values(cx), ["12", "", ""]);
    click_cell(0, 1, window, cx);
    keys(&["cmd-z"], window, cx);
    assert_eq!(values(cx), ["12", "many", ""]);

    // Move, hide, and delete, and then back with Undo, one step for each.
    field_menu(2, MOVE_LEFT, window, cx);
    assert_eq!(names(cx), ["Name", "Checkbox", "Copies"]);
    field_menu(2, HIDE, window, cx);
    assert_eq!(names(cx), ["Name", "Checkbox"]);
    field_menu(1, DELETE, window, cx);
    assert_eq!(names(cx), ["Name"]);
    keys(&["cmd-z", "cmd-z", "cmd-z"], window, cx);
    assert_eq!(names(cx), ["Name", "Copies", "Checkbox"]);

    // The menu of the fields shows a hidden field again.
    field_menu(1, HIDE, window, cx);
    assert_eq!(names(cx), ["Name", "Checkbox"]);
    click("database-fields", window, cx);
    pick(1, window, cx);
    let screen = shown(window, cx);
    assert_eq!(screen[1], ["Emma", "many", ""]);
    assert_eq!(saved(&sample, window, cx), screen);
}

#[gpui_kit::test]
fn each_view_keeps_its_filter_sort_and_group(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let kinds = [FieldKind::Choice, FieldKind::Number];
    let rows: [&[&str]; 4] = [
        &["Dune", "Read", "9"],
        &["Emma", "Next", "7"],
        &["Ulysses", "", "3"],
        &["Hamlet", "Read", "8"],
    ];
    let sample = Sample::new(&folder, &kinds, &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);

    field_menu(2, SORT_DESCENDING, window, cx);
    assert_eq!(titles(window, cx), ["Dune", "Hamlet", "Emma", "Ulysses"]);

    // A filter opens its value at once. With no value yet, all the rows show.
    field_menu(2, FILTER, window, cx);
    assert_eq!(titles(window, cx).len(), 4);
    keys(&["'7", "enter"], window, cx);
    assert_eq!(titles(window, cx), ["Emma"]);
    // A filter that no row passes tells it. A new row gets the value of the filter.
    click(("filter-value", 0u32), window, cx);
    keys(&["cmd-a", "'50", "enter"], window, cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("database-no-match").is_some());
    })
    .unwrap();
    click(("filter-value", 0u32), window, cx);
    keys(&["cmd-a", "'7", "enter"], window, cx);
    // "is" changes to "is more than" with the menu of the tests.
    click(("filter-test", 0u32), window, cx);
    pick(2, window, cx);
    assert_eq!(titles(window, cx), ["Dune", "Hamlet"]);
    // An empty row does not pass this filter, thus Mind tells that the view hides it.
    click("database-add-row", window, cx);
    close_alert("Mind added an empty row", cx);
    assert_eq!(titles(window, cx), ["Dune", "Hamlet"]);
    click_cell(0, 0, window, cx);
    keys(&["cmd-z"], window, cx);

    // A second view of the same rows starts with no settings.
    click("tab-add", window, cx);
    pick(1, window, cx);
    assert_eq!(labels("tab-name", window, cx), ["Table", "Table"]);
    assert_eq!(titles(window, cx), ["Dune", "Emma", "Ulysses", "Hamlet"]);
    cx.update_window(window, |_, window, cx| {
        window.double_click(("tab-name", 1u32), cx);
    })
    .unwrap();
    keys(&["cmd-a", "'By status", "enter"], window, cx);
    field_menu(1, GROUP, window, cx);
    assert_eq!(labels("tab-name", window, cx), ["Table", "By status"]);
    // The rows with no choice are first, then the choices in their order.
    assert_eq!(titles(window, cx), ["Ulysses", "Dune", "Hamlet", "Emma"]);
    assert_eq!(groups(window, cx), ["", "Read", "Next"]);

    // A new row in a group gets its value, thus it stays there. Its title is open.
    click(("database-group-add", 2u32), window, cx);
    wait_until(window, cx, |window| cells(window).len() == 5);
    keys(&["'Persuasion", "enter"], window, cx);
    assert_eq!(shown(window, cx)[4], ["Persuasion", "Next", ""]);

    // The first view still has its settings, also after the app opens again.
    let check = |window: AnyWindowHandle, cx: &mut TestAppContext| {
        assert_eq!(titles(window, cx), ["Dune", "Hamlet"]);
        click(("tab-name", 1u32), window, cx);
        assert_eq!(groups(window, cx), ["", "Read", "Next"]);
    };
    click(("tab-name", 0u32), window, cx);
    check(window, cx);
    wait_until(window, cx, |_| {
        let content = sample.content();
        let group = |view: &View| view.settings.group.is_some();
        content.views().iter().map(group).eq([false, true])
    });
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    check(window, cx);

    // × takes a setting away, and a view goes with its menu. The last view stays.
    click("group-remove", window, cx);
    assert_eq!(groups(window, cx), Vec::<String>::new());
    cx.update_window(window, |_, window, cx| {
        window.right_click(("tab-name", 1u32), cx);
    })
    .unwrap();
    pick(1, window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(label(window, ("tab-name", 0u32)).as_deref(), Some("Table"));
        assert!(window.try_find(("tab-name", 1u32)).is_none());
    })
    .unwrap();
    click(("filter-remove", 0u32), window, cx);
    click(("sort-remove", 0u32), window, cx);
    assert_eq!(titles(window, cx).len(), 5);
}

/// Two filters test one field. An Undo in a second window puts the first one back in the place of the
/// second one, whose value is open. The typed text must not go into the wrong filter.
#[gpui_kit::test]
fn an_open_filter_does_not_save_into_another_one(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Sand"]]);
    let content = sample.content();
    let filter = |text: &str| Filter {
        field: content.fields()[1].id,
        test: FilterTest::Contains,
        value: Some(Value::Text(text.to_owned())),
    };
    sample.save(content.edit_view(content.views()[0].id, |view| {
        view.settings.filters = vec![filter("S"), filter("nd")];
    }));
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    menu_item(0, OPEN_IN_NEW_WINDOW, window, cx);
    cx.run_until_parked();
    let second = cx.windows().into_iter().find(|other| *other != window);
    let second = second.expect("a second window");
    wait_until(second, cx, |window| window.try_find("database").is_some());

    click(("filter-remove", 0u32), window, cx);
    click(("filter-value", 0u32), window, cx);
    keys(&["'x"], window, cx);
    click_cell(0, 0, second, cx);
    keys(&["cmd-z"], second, cx);
    keys(&["enter"], window, cx);
    assert_eq!(labels("filter-value", window, cx), ["S", "nd"]);

    // An edit that nothing changes still saves.
    click(("filter-value", 1u32), window, cx);
    keys(&["cmd-a", "'an", "enter"], window, cx);
    assert_eq!(labels("filter-value", second, cx), ["S", "an"]);
}

/// A table with groups and no rows has no group, thus it needs its own line to add the first row.
#[gpui_kit::test]
fn a_table_with_groups_and_no_rows_adds_a_row(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let _sample = Sample::new(&folder, &[FieldKind::Choice], &[]);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    field_menu(1, GROUP, window, cx);
    click("database-add-row", window, cx);
    wait_until(window, cx, |window| cells(window).len() == 1);
    keys(&["'Dune", "enter"], window, cx);
    assert_eq!(shown(window, cx), [["Dune", ""]]);
    assert_eq!(groups(window, cx), [""]);
}

/// The value of a filter does not fit after a change of the type of its field, thus all the rows show.
/// Enter on the same text gives it the new type.
#[gpui_kit::test]
fn enter_repairs_a_filter_after_a_change_of_type(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let rows: [&[&str]; 2] = [&["Dune", "8"], &["Emma", "7"]];
    let _sample = Sample::new(&folder, &[FieldKind::Number], &rows);
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    field_menu(1, FILTER, window, cx);
    keys(&["'7", "enter"], window, cx);
    assert_eq!(titles(window, cx), ["Emma"]);
    field_menu(1, CHANGE_TYPE, window, cx);
    pick(1, window, cx);
    assert_eq!(titles(window, cx), ["Dune", "Emma"]);
    click(("filter-value", 0u32), window, cx);
    keys(&["enter"], window, cx);
    assert_eq!(titles(window, cx), ["Emma"]);
}

/// A drag of the edge of a column sets its width in one step of Undo, and the view keeps it.
#[gpui_kit::test]
fn a_drag_sets_the_width_of_a_column(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let sample = Sample::new(&folder, &[FieldKind::Text], &[&["Dune", "Read"]]);
    let field = sample.content().fields()[1].id;
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);
    open_database(window, cx);
    let bounds = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find(("database-column", 1u32)).bounds()
        })
        .unwrap()
    };
    let old = bounds(cx);
    cx.update_window(window, |_, window, cx| {
        let edge = point(old.right() - px(1.), old.center().y);
        window.drag(edge, edge + point(px(60.), px(0.)), cx);
    })
    .unwrap();
    let new = bounds(cx);
    assert_eq!(new.left(), old.left());
    assert!((new.size.width - old.size.width - px(60.)).abs() <= px(2.));
    let width = |sample: &Sample| sample.content().views()[0].settings.width(field);
    wait_until(window, cx, |_| width(&sample).is_some());
    click_cell(0, 0, window, cx);
    keys(&["cmd-z"], window, cx);
    assert_eq!(bounds(cx), old);
    wait_until(window, cx, |_| width(&sample).is_none());
}
