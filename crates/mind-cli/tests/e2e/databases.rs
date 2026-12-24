//! What: This file is responsible for testing the commands on databases with the real program.
//! Why: an assistant writes the names and the values as texts. Each text must become the right value, and a
//! text that fits nothing must change nothing.
//! How: the test builds one database step by step, and reads it back after each step.

use std::thread;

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
    let cases: [(&[&str], &str); 13] = [
        (
            &["field", "edit", db, "Cost", "--before", "Name"],
            "the title is always the first field",
        ),
        (
            &["field", "edit", db, "Name", "--before", "Cost"],
            "the title is always the first field",
        ),
        (
            &["row", "list", db, "--filters", "Is packed is No"],
            "write “Is packed is not Yes”",
        ),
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
        (&["page", "write", db, "v1", "x"], "this page is a database"),
    ];
    for (args, expected) in cases {
        let error = home.error(args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    assert_eq!(home.json(&["change", "list"])["total"], changes);
}

/// Six programs change one view, each another setting of it, and six programs add a row with a new choice.
/// Each change has the whole view, thus one that comes from an old copy would take the others back.
#[test]
fn many_writers_lose_no_change_of_a_database() {
    let home = Home::new();
    let db = home.made(&["database", "new", "Tasks"]);
    let db = db.as_str();
    for name in ["Status", "Area"] {
        home.mind(&["field", "new", db, name, "one choice", "--choices", "Open"]);
    }
    home.mind(&["field", "new", db, "Price", "number"]);
    let edits: [&[&str]; 6] = [
        &[
            "view",
            "edit",
            db,
            "Table",
            "--filters",
            "Price is not empty",
        ],
        &["view", "edit", db, "Table", "--sorts", "Price descending"],
        &["view", "edit", db, "Table", "--hidden", "Area"],
        &["view", "edit", db, "Table", "--group", "Status"],
        &["field", "edit", db, "Price", "--before", "Area"],
        &["choice", "edit", db, "Area", "Open", "--colour", "red"],
    ];
    thread::scope(|scope| {
        for (n, edit) in edits.into_iter().enumerate() {
            let home = &home;
            scope.spawn(move || home.mind(edit));
            let values = [format!("Status=New {n}"), "Area=Shared".to_owned()];
            scope.spawn(move || {
                let [status, area] = &values;
                let row = [
                    "row", "new", db, "Row", "--values", status, "--values", area,
                ];
                home.mind(&row)
            });
        }
    });
    let read = home.json(&["database", "read", db]);
    let view = &read["views"][0];
    assert_eq!(view["filters"][0], "Price is not empty", "{view}");
    assert_eq!(view["sorts"][0], "Price descending", "{view}");
    assert_eq!([&view["hidden"][0], &view["group"]], ["Area", "Status"]);
    let fields = all(&read, "fields", "name");
    assert_eq!(fields, ["Name", "Status", "Price", "Area"]);
    assert_eq!(read["fields"][3]["choices"][0]["colour"], "red");
    // "Shared" is one choice, although six programs made it at the same time.
    assert_eq!(
        all(&read["fields"][3], "choices", "name"),
        ["Open", "Shared"]
    );
    let mut made = all(&read["fields"][1], "choices", "name");
    made.sort();
    assert_eq!(made[..2], ["New 0", "New 1"]);
    assert_eq!((made.len(), &read["rows"]), (7, &6.into()));
}

/// Two rows, two choices, and two fields have the same name. A list shows their ids, and the text of a list
/// gives the same value back. A name that two of them have is an error. A value can start with "-".
#[test]
fn two_things_with_one_name_are_never_mixed_up() {
    let home = Home::new();
    let people = home.made(&["database", "new", "People"]);
    let [_, second] = [0, 1].map(|_| home.made(&["row", "new", &people, "Sam"]));
    let db = home.made(&["database", "new", "Tasks"]);
    let db = db.as_str();
    home.mind(&["field", "new", db, "Who", "link to pages", "--to", &people]);
    home.mind(&[
        "field",
        "new",
        db,
        "Tag",
        "one choice",
        "--choices",
        "-a",
        "--choices",
        "b",
    ]);
    let choices = &home.json(&["database", "read", db])["fields"][2];
    let b = &all(choices, "choices", "id")[1];
    home.mind(&["choice", "edit", db, "Tag", "b", "--name", "-A"]);
    let [first, price] = [0, 1].map(|_| home.made(&["field", "new", db, "-Price", "number"]));

    let error = home.error(&["row", "new", db, "x", "--values", "Who=Sam"]);
    assert!(
        error.contains("more than one has the name “Sam”"),
        "{error}"
    );
    let who = format!("Who={second}");
    let row = home.made(&["row", "new", db, "Call", "--values", &who]);
    for value in [
        format!("Tag={b}"),
        format!("{first}=5"),
        format!("{price}=7"),
    ] {
        home.mind(&["row", "edit", &row, "--values", &value]);
    }
    let values = || home.json(&["row", "list", db])["rows"][0]["values"].clone();
    let before = values();
    assert_eq!([&before["Who"], &before["Tag"]], [&*second, &**b]);
    assert_eq!([&before[&first], &before[&price]], ["5", "7"]);
    let edit = ["row", "edit", &row, "--title", "Phone"]
        .map(str::to_owned)
        .to_vec();
    let given = before.as_object().unwrap().iter();
    let given = given.flat_map(|(name, value)| {
        [
            "--values".to_owned(),
            format!("{name}={}", value.as_str().unwrap()),
        ]
    });
    let edit: Vec<String> = edit.into_iter().chain(given).collect();
    home.mind(&edit.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(values(), before);

    let rows = |filter: &str| home.json(&["row", "list", db, "--filters", filter])["total"].clone();
    assert_eq!(rows(&format!("{first} is 5")), 1);
    assert_eq!(rows(&format!("{price} is 5")), 0);
    for args in [
        ["row", "list", db, "--filters", "-Price is 5"],
        ["row", "list", db, "--sorts", "-Price descending"],
        ["row", "edit", &row, "--values", "-Price=1"],
    ] {
        let error = home.error(&args);
        assert!(error.contains("more than one field"), "{error}");
    }
    let filter = format!("{price} is more than 6");
    let sort = format!("{first} descending");
    let view = home.json(&[
        "view",
        "edit",
        db,
        "Table",
        "--filters",
        &filter,
        "--sorts",
        &sort,
    ]);
    assert_eq!([&view["filters"][0], &view["sorts"][0]], [&*filter, &*sort]);
}

/// An Undo can leave a database with no view, and Mind then shows a table. The assistant can still change the
/// database. A page that left the linked database is not in the value that the assistant reads.
#[test]
fn a_database_works_after_an_undo_and_a_move() {
    let home = Home::new();
    let people = home.made(&["database", "new", "People"]);
    let sam = home.made(&["row", "new", &people, "Sam"]);
    let db = home.made(&["database", "new", "Tasks"]);
    let db = db.as_str();
    home.mind(&["view", "new", db, "Board"]);
    let made = &all(&home.json(&["change", "list"]), "changes", "id")[0];
    home.mind(&["view", "remove", db, "Table"]);
    home.mind(&["change", "undo", made]);
    home.mind(&["field", "new", db, "Who", "link to pages", "--to", &people]);
    let row = home.made(&["row", "new", db, "Call", "--values", "Who=Sam"]);
    let read = home.json(&["database", "read", db]);
    assert_eq!(all(&read, "views", "name"), ["Table"]);

    // The value that it writes back also keeps that page, and one in the Trash.
    let [bob, _] = ["Bob", "Ann"].map(|name| home.made(&["row", "new", &people, name]));
    home.mind(&["row", "edit", &row, "--values", "Who=Sam, Bob"]);
    let who = || home.json(&["row", "list", db])["rows"][0]["values"]["Who"].clone();
    home.mind(&["page", "move", &sam]);
    home.mind(&["page", "trash", &bob]);
    assert_eq!(who(), serde_json::Value::Null);
    // An empty value also keeps the links that do not show.
    home.mind(&["row", "edit", &row, "--values", "Who="]);
    home.mind(&["row", "edit", &row, "--values", "Who=Ann"]);
    assert_eq!(who(), "Ann");
    home.mind(&["trash", "restore", &bob]);
    home.mind(&["page", "move", &sam, "--inside", &people]);
    assert_eq!(who(), "Ann, Sam, Bob");
    home.mind(&["row", "edit", &row, "--values", "Who="]);
    assert_eq!(who(), serde_json::Value::Null);
}
