//! What: This file is responsible for testing the commands on databases with the real program.
//! Why: an assistant writes the names and the values as texts. Each text must become the right value, and a
//! text that fits nothing must change nothing.
//! How: the test builds one database step by step, and reads it back after each step.

use crate::program::{Home, all};

/// Fields, rows, filters, sorts, and views, from an empty database to a board.
#[test]
fn an_assistant_builds_a_database() {
    let home = Home::new();
    let db = home.made(&["database", "new", "Camping"]);
    let db = db.as_str();
    home.mind(&[
        "field",
        "new",
        db,
        "Is",
        "one choice",
        "--choices",
        "To buy",
        "--choices",
        "Done",
    ]);
    home.mind(&["field", "new", db, "Is packed", "checkbox"]);
    home.mind(&["field", "new", db, "Price", "text"]);
    home.mind(&["field", "new", db, "Due", "date"]);
    home.mind(&["field", "new", db, "Needs", "link to pages", "--to", db]);
    let row = |title: &str, values: &[&str]| {
        let mut args = vec!["row", "new", db, title];
        for value in values {
            args.extend(["--values", value]);
        }
        home.made(&args)
    };
    let tent = row(
        "Tent",
        &["Is=done", "Is packed=Yes", "Price=90", "Due=2026-05-01"],
    );
    row("Stove", &["Is=Lent", "Price=cheap", "Needs=Tent"]);
    row("Rope", &["Price=7.5"]);

    let titles = |args: &[&str]| {
        let args = [&["row", "list", db], args].concat();
        all(&home.json(&args), "rows", "title")
    };
    assert_eq!(titles(&[]), ["Tent", "Stove", "Rope"]);
    // "Is" is a field, a part of the name of a field, and a test.
    assert_eq!(titles(&["--filters", "is is Done"]), ["Tent"]);
    assert_eq!(titles(&["--filters", "Is is not empty"]), ["Tent", "Stove"]);
    assert_eq!(
        titles(&["--filters", "Is packed is not Yes"]),
        ["Stove", "Rope"]
    );
    assert_eq!(
        titles(&["--filters", "Due is before May 2, 2026"]),
        ["Tent"]
    );
    assert_eq!(titles(&["--filters", "Needs contains Tent"]), ["Stove"]);
    assert_eq!(
        titles(&["--filters", "Name contains o", "--filters", "Is is empty"]),
        ["Rope"]
    );
    assert_eq!(
        titles(&["--sorts", "Name descending"]),
        ["Tent", "Stove", "Rope"]
    );
    assert_eq!(
        titles(&["--sorts", "Name", "--limit", "2"]),
        ["Rope", "Stove"]
    );

    // "cheap" is not a number, and the program tells it.
    let edited = home.json(&[
        "field", "edit", db, "Price", "--kind", "number", "--name", "Cost",
    ]);
    assert_eq!(edited["lost_values"], 1);
    assert_eq!(titles(&["--filters", "Cost is less than 50"]), ["Rope"]);
    home.mind(&[
        "row",
        "edit",
        &tent,
        "--title",
        "Big tent",
        "--values",
        "Cost=",
        "--values",
        "Is=To buy",
    ]);
    let rows = home.json(&["row", "list", db]);
    let big = &rows["rows"][0];
    assert_eq!(big["title"], "Big tent");
    assert_eq!(
        big["values"].to_string(),
        r#"{"Is":"To buy","Is packed":"Yes","Due":"May 1, 2026"}"#
    );

    let view = [
        "view",
        "new",
        db,
        "Shopping",
        "--layout",
        "board",
        "--filters",
        "Is is To buy",
    ];
    let made = home.json(
        &[
            &view[..],
            &["--sorts", "Cost descending", "--hidden", "Due"],
        ]
        .concat(),
    );
    assert_eq!(made["group"], "Is");
    assert_eq!(titles(&["--view", "shopping"]), ["Big tent"]);
    home.mind(&[
        "view",
        "edit",
        db,
        "Shopping",
        "--filters",
        "",
        "--name",
        "All",
    ]);
    let read = home.json(&["database", "read", db]);
    let view = &read["views"][1];
    assert_eq!(
        [&view["name"], &view["filters"][0]],
        [&"All".into(), &serde_json::Value::Null]
    );
    assert_eq!(
        [&view["sorts"][0], &view["hidden"][0]],
        ["Cost descending", "Due"]
    );
    assert_eq!(
        all(&read["fields"][1], "choices", "name"),
        ["To buy", "Done", "Lent"]
    );

    home.mind(&[
        "choice", "edit", db, "Is", "Lent", "--name", "Away", "--colour", "red",
    ]);
    home.mind(&["choice", "remove", db, "Is", "Done"]);
    home.mind(&["field", "edit", db, "Due", "--before", "Is"]);
    home.mind(&["field", "remove", db, "Needs"]);
    home.mind(&["view", "remove", db, "Table"]);
    let read = home.json(&["database", "read", db]);
    assert_eq!(
        all(&read, "fields", "name"),
        ["Name", "Due", "Is", "Is packed", "Cost"]
    );
    assert_eq!(
        all(&read["fields"][2], "choices", "name"),
        ["To buy", "Away"]
    );
    assert_eq!(read["fields"][2]["choices"][1]["colour"], "red");

    let changes = home.json(&["change", "list"])["total"].clone();
    let cases: [(&[&str], &str); 10] = [
        (
            &["row", "new", db, "x", "--values", "Cost=much"],
            "Cost: “much” is not a number",
        ),
        (
            &["row", "new", db, "x", "--values", "Colour=red"],
            "no field “Colour”. There are: Name",
        ),
        (
            &["row", "list", db, "--filters", "Is is Sold"],
            "“Is” has no choice “Sold”",
        ),
        (
            &["row", "list", db, "--filters", "Cost over 5"],
            "After “Cost” comes one of: is, is not",
        ),
        (
            &["row", "list", db, "--filters", "Size is 5"],
            "starts with no field",
        ),
        (&["row", "list", db, "--sorts", "Size"], "no field “Size”"),
        (&["view", "remove", db, "All"], "must have one view"),
        (&["field", "remove", db, "Name"], "must have its title"),
        (
            &["field", "new", db, "x", "link to pages"],
            "needs a database in “to”",
        ),
        (&["page", "write", db, "x"], "this page is a database"),
    ];
    for (args, expected) in cases {
        let error = home.error(args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    assert_eq!(home.json(&["change", "list"])["total"], changes);
}
