//! What: This file is responsible for testing the questions to the user in the mode "ask", and what a yes
//! allows.
//! Why: the question is all that the user sees before the change. It must hide nothing, and the yes must not
//! take a newer change of the user back.
//! How: the test is the app here. It reads each question from the database, changes the notes as the user, and
//! answers. The program waits in the background.

use std::{
    fs, thread,
    time::{Duration, Instant},
};

use futures_executor::block_on;
use mind_core::{
    AccessMode, AssistantsService, Change, DatabaseContent, DatabasesService, Direction, DropSpot,
    Request, RequestState, Sort, TreeRow, Value,
};
use uuid::Uuid;

use crate::{
    access::set,
    program::{Home, all, errors},
};

/// Each question tells the old and the new values. The test is the app here: it reads the questions from the
/// database, and says no.
#[test]
fn a_question_tells_what_changes() {
    let home = Home::new();
    let trip = home.made(&["page", "new", "Trip", "--text", "Book a tent"]);
    let version = home.json(&["page", "read", &trip])["version"].clone();
    let version = version.as_str().unwrap();
    let db = home.made(&["database", "new", "Camping"]);
    let db = db.as_str();
    home.mind(&["field", "new", db, "Price", "text"]);
    home.mind(&["field", "new", db, "Is", "one choice", "--choices", "Open"]);
    let tent = home.made(&["row", "new", db, "Tent", "--values", "Price=cheap"]);
    let picture = home.file("a\nb.gif", b"GIF89a\x02\0\x03\0\0\0\0;");
    let line = picture.replace('\n', " ");
    set(&home, AccessMode::Ask, None);
    let user = AssistantsService::new(&home.db);
    let cases: [(&[&str], &str); 9] = [
        (
            &[
                "row", "edit", &tent, "--title", "Big", "--values", "Price=", "--values", "Is=Open",
            ],
            "Change the row “Tent” in “Camping”: “Name” from “Tent” to “Big”, “Price” from “cheap” to \
             nothing, “Is” from nothing to “Open”",
        ),
        (
            &["row", "new", db, "Rope", "--values", "Price=5"],
            "Add the row “Rope” to “Camping”: “Price” from nothing to “5”",
        ),
        (
            &[
                "field", "edit", db, "Price", "--kind", "number", "--name", "Cost", "--before", "",
            ],
            "Change the field “Price” in “Camping”: “name” from “Price” to “Cost”, “type” from “text” to \
             “number”, “next field” from “Is” to nothing. It removes 1 value",
        ),
        (
            &["field", "edit", db, "Is", "--choices", "Done"],
            "Change the field “Is” in “Camping”: “choices” with “Done”",
        ),
        (
            &["choice", "edit", db, "Is", "Open", "--name", "New"],
            "Change the choice “Open” of the field “Is” in “Camping”: “name” from “Open” to “New”",
        ),
        (
            &[
                "view",
                "edit",
                db,
                "Table",
                "--name",
                "All",
                "--filters",
                "Is is Open",
            ],
            "Change the view “Table” in “Camping”: “name” from “Table” to “All”, “filters” with “Is is \
             Open”",
        ),
        (
            &["page", "write", &trip, version, "Book two tents"],
            "Change “Book a tent” to “Book two tents” in “Trip”",
        ),
        (
            &["page", "new", "x", "--text", "- a"],
            "Make the page “x” with the text “- a”",
        ),
        (
            &["picture", "add", &trip, &picture],
            &format!("Add the picture “{line}” to “Trip”"),
        ),
    ];
    for (args, expected) in cases {
        let child = home.start(args);
        let question = question(&user);
        assert_eq!(question.summary, expected);
        block_on(user.answer(question.id, false)).unwrap();
        assert!(errors(&child.wait_with_output().unwrap()).contains("did not allow"));
    }

    // The user changes another part of the table during the question. Both changes stay.
    let child = home.start(&["view", "edit", db, "Table", "--sorts", "Price"]);
    let question = question(&user);
    let databases = DatabasesService::new(&home.db);
    let id = Uuid::parse_str(db).unwrap().into();
    let content = block_on(databases.load(id)).unwrap();
    let hide = content.fields()[2].id;
    let view = content.views()[0].id;
    let hidden = content.edit_view(view, |view| view.settings.hidden.push(hide));
    block_on(databases.save(id, hidden, Vec::new())).unwrap();
    block_on(user.answer(question.id, true)).unwrap();
    assert_eq!(errors(&child.wait_with_output().unwrap()), "");
    let view = home.json(&["database", "read", db])["views"][0].clone();
    assert_eq!(
        (&view["hidden"][0], view["sorts"].as_array().unwrap().len()),
        (&"Is".into(), 1)
    );
    assert_eq!(
        block_on(user.request_state(question.id)).unwrap(),
        RequestState::Refused,
        "the yes is gone"
    );
}

/// A question tells all that changes, also when a text of the assistant changes the blocks after it, and when
/// a field has the name of a part of an answer.
#[test]
fn a_question_hides_no_change() {
    let home = Home::new();
    let trip = home.made(&["page", "new", "Trip", "--text", "one\n\ntwo\n\nthree"]);
    let db = home.made(&["database", "new", "Camping"]);
    let db = db.as_str();
    for name in ["title", "id"] {
        home.mind(&["field", "new", db, name, "text"]);
    }
    let two = [0, 1].map(|_| home.made(&["field", "new", db, "Price", "text"]));
    let tent = home.made(&["row", "new", db, "Tent", "--values", "title=x"]);
    let price = format!("{}=5", two[1]);
    let same = [0, 1].map(|_| home.made(&["database", "new", "People"]));
    let link = ["--kind", "link to pages", "--to"];
    let who = ["field", "new", db, "Who", "link to pages", "--to", &same[0]];
    home.mind(&who);
    home.mind(&["favourite", "add", &trip, &tent]);
    home.mind(&["page", "icon", &trip, "🚗"]);
    let old = home.made(&["page", "new", "Old"]);
    let id = Uuid::parse_str(&old).unwrap().into();
    block_on(home.pages().rename(id, "New")).unwrap();
    let first = &all(&home.json(&["history", "list", &old]), "versions", "id")[1];
    let read = home.json(&["history", "list", &old]);
    let time = &all(&read, "versions", "edited")[1];
    for name in ["a", "b", "a, b"] {
        home.mind(&["field", "new", db, name, "text"]);
    }
    home.mind(&["view", "edit", db, "Table", "--hidden", "a, b"]);
    set(&home, AccessMode::Ask, None);
    let user = AssistantsService::new(&home.db);
    let cases: [(&[&str], &str); 10] = [
        (
            &[&["field", "edit", db, "Who"][..], &link, &[&same[1]]].concat(),
            &format!(
                "Change the field “Who” in “Camping”: “links to” from “People ({})” to “People ({})”",
                same[0], same[1]
            ),
        ),
        (
            &[
                "view", "edit", db, "Table", "--hidden", "a", "--hidden", "b",
            ],
            "Change the view “Table” in “Camping”: “hidden” without “a, b” and with “a”, “b”",
        ),
        (
            &["favourite", "move", &tent, "--before", &trip],
            "Move “Tent” before “Trip” in the favourites",
        ),
        (
            &["page", "icon", &trip, "🌴"],
            "Change the icon of “Trip” from “🚗” to “🌴”",
        ),
        (
            &["setting", "set", "user_name", "Kim"],
            "Change the setting “user_name” from “” to “Kim”",
        ),
        (
            &["history", "restore", &old, first],
            &format!("Restore the version of “New” of {time} by Claude Code with its title “Old”"),
        ),
        (
            &["page", "edit", &trip, "two", "```"],
            "Change “two” to “```”; add “```” after “three” in “Trip”",
        ),
        (
            &[
                "row", "edit", &tent, "--title", "Hidden", "--values", "id=7",
            ],
            "Change the row “Tent” in “Camping”: “Name” from “Tent” to “Hidden”, “id” from nothing to “7”",
        ),
        (
            &["row", "edit", &tent, "--values", &price],
            &format!(
                "Change the row “Tent” in “Camping”: “Price ({})” from nothing to “5”",
                two[1]
            ),
        ),
        (
            &["view", "new", db, "Plan", "--layout", "board"],
            "Add the view “Plan” in “Camping”: “layout” from nothing to “board”, “group” from nothing to \
             “Status”. It also adds the field “Status”",
        ),
    ];
    for (args, expected) in cases {
        let child = home.start(args);
        let question = question(&user);
        assert_eq!(question.summary, expected);
        block_on(user.answer(question.id, false)).unwrap();
        child.wait_with_output().unwrap();
    }
}

/// The user changes the same thing while the question is open. The yes was for the notes as they were, thus it
/// takes nothing of the user back.
#[test]
fn a_yes_takes_no_newer_change_back() {
    let home = Home::new();
    let [a, b, c, x] = ["A", "B", "C", "X"].map(|title| home.made(&["page", "new", title]));
    let id = |page: &str| Uuid::parse_str(page).unwrap().into();
    let spot = |page: &str| TreeRow {
        id: id(page),
        depth: 0,
        open: None,
    };
    // Many moves into one gap: then the next one there gives the pages after it new places also.
    let below = || DropSpot::Below(spot(&a));
    let tree = || block_on(home.pages().tree()).unwrap();
    for moved in [&c, &x].into_iter().cycle() {
        let places = tree().places_after_drop(id(&b), below());
        if places.is_some_and(|places| places.len() > 1) {
            break;
        }
        block_on(home.pages().move_page(id(moved), below())).unwrap();
    }
    let db = home.made(&["database", "new", "Camping"]);
    let tent = home.made(&["row", "new", &db, "Tent"]);
    set(&home, AccessMode::Ask, None);
    let user = AssistantsService::new(&home.db);

    let child = home.start(&["page", "move", &b, "--after", &a]);
    let question_1 = question(&user);
    let into = DropSpot::Inside(spot(&db));
    block_on(home.pages().move_page(id(&c), into)).unwrap();
    block_on(user.answer(question_1.id, true)).unwrap();
    assert_eq!(errors(&child.wait_with_output().unwrap()), "");
    assert_eq!(tree().parent(id(&c)), Some(id(&db)));

    // An icon, and a page that goes to the Trash.
    type Act<'a> = (&'a [&'a str], &'a dyn Fn(), &'a str);
    let icon = || block_on(home.pages().set_icon(id(&a), Some("🌴"))).unwrap();
    let trash = || drop(block_on(home.pages().trash(vec![id(&a)])).unwrap());
    let acts: [Act<'_>; 2] = [
        (
            &["page", "icon", &a, "🚗"],
            &icon,
            "another program changed",
        ),
        (
            &["block", "add", &a, "x"],
            &trash,
            "the page is in the Trash",
        ),
    ];
    for (args, act, expected) in acts {
        let child = home.start(args);
        let question = question(&user);
        act();
        block_on(user.answer(question.id, true)).unwrap();
        let error = errors(&child.wait_with_output().unwrap());
        assert!(error.contains(expected), "{error}");
    }

    for args in [
        &["page", "rename", &b, "Of the assistant"][..],
        &["row", "edit", &tent, "--title", "Of the assistant"],
    ] {
        let child = home.start(args);
        let question = question(&user);
        let page = args.iter().find_map(|arg| Uuid::parse_str(arg).ok());
        let page = page.unwrap().into();
        block_on(home.pages().rename(page, "Of the user")).unwrap();
        block_on(user.answer(question.id, true)).unwrap();
        let error = errors(&child.wait_with_output().unwrap());
        assert!(error.contains("another program changed"), "{error}");
        let title = block_on(home.pages().open(page)).unwrap().0;
        assert_eq!(title.title(), "Of the user");
    }
}

/// A question shows only the start of a long text, and no values of a field that goes. The yes counts only when
/// all that goes is still the same.
#[test]
fn a_yes_counts_only_for_all_that_goes() {
    let home = Home::new();
    let long = "word ".repeat(40);
    let text = format!("- {long} pay 100 now\n- end");
    let trip = home.made(&["page", "new", "Trip", "--text", &text]);
    let trip = trip.as_str();
    let block = &all(&home.json(&["block", "list", trip]), "blocks", "id")[0];
    let db = home.made(&["database", "new", "Camping"]);
    let db = db.as_str();
    for name in ["Price", "Notes"] {
        home.mind(&["field", "new", db, name, "text"]);
    }
    let choices = ["--choices", "Open", "--choices", "Done"];
    home.mind(&[&["field", "new", db, "Is", "one choice"][..], &choices].concat());
    // A board needs a field of one choice for its columns, and this database has only a text.
    let boards = home.made(&["database", "new", "Boards"]);
    home.mind(&["field", "new", &boards, "Status", "text"]);
    home.mind(&["view", "new", db, "Plan"]);
    let notes = format!("Notes={long} pay 100");
    let tent = home.made(&["row", "new", db, "Tent", "--values", &notes]);
    let rope = home.made(&["row", "new", db, "Rope", "--values", "Notes=x"]);
    let [work, inner, other] =
        ["Work", "Inner", "Other"].map(|title| home.made(&["page", "new", title]));
    let same = [0, 1].map(|_| home.made(&["page", "new", "Same"]));
    let list = home.made(&["page", "new", "List", "--inside", &same[0]]);
    let gif = b"GIF89a\x02\0\x03\0\0\0\0;";
    let picture = home.file("a.gif", gif);

    let id = |id: &str| Uuid::parse_str(id).unwrap();
    let databases = DatabasesService::new(&home.db);
    let load = || block_on(databases.load(id(db).into())).unwrap();
    let save = |changes| block_on(databases.save(id(db).into(), changes, Vec::new())).unwrap();
    let field = |content: &DatabaseContent, name: &str| {
        let field = content.fields().iter().find(|field| field.name == name);
        field.unwrap().id
    };
    let value = |name: &str, text: &str| {
        let value = Some(Value::Text(text.into()));
        save(vec![Change::Value(
            id(&tent).into(),
            field(&load(), name),
            value,
        )]);
    };
    // The user changes the last word of a block, and the text keeps its length.
    let write = |at: usize, word: &str| {
        let old = block_on(home.pages().open(id(trip).into())).unwrap().1;
        let mut blocks = old.blocks().to_vec();
        let text = blocks[at].text();
        let text = format!("{}{word}", &text[..text.len() - word.len()]);
        blocks[at] = mind_editor::Block::new(blocks[at].id(), text)
            .with_kind(blocks[at].kind(), blocks[at].depth());
        let new = mind_editor::Document::new(blocks);
        block_on(home.pages().save_merged(id(trip).into(), old, new)).unwrap();
    };
    let move_into = |page: &str, parent: &str| {
        let spot = TreeRow {
            id: id(parent).into(),
            depth: 0,
            open: None,
        };
        block_on(
            home.pages()
                .move_page(id(page).into(), DropSpot::Inside(spot)),
        )
        .unwrap();
    };
    write(0, "one");
    let version = &all(&home.json(&["history", "list", trip]), "versions", "id")[1];
    let pick = |row: &str, name: &str| {
        let content = load();
        let status = field(&content, "Is");
        let choices = content.choices(status).into_iter();
        let choice = choices
            .filter(|choice| choice.name == name)
            .map(|one| one.id);
        let value = Some(Value::Choices(choice.collect()));
        save(vec![Change::Value(id(row).into(), status, value)]);
    };
    let sort = || {
        let (content, direction) = (load(), Direction::Descending);
        let field = field(&content, "Price");
        let plan = content.views().iter().find(|view| view.name == "Plan");
        save(content.edit_view(plan.unwrap().id, |view| {
            view.settings.sorts.push(Sort { field, direction });
        }));
    };
    let cases: [(&[&str], &dyn Fn()); 12] = [
        (&["block", "edit", trip, block, "New"], &|| write(0, "two")),
        (&["block", "remove", trip, block], &|| write(0, "six")),
        (&["row", "edit", &tent, "--values", "Notes=short"], &|| {
            value("Notes", &format!("{long} pay 900"));
        }),
        (&["field", "remove", db, "Price"], &|| value("Price", "5")),
        (&["field", "edit", db, "Price", "--kind", "number"], &|| {
            value("Price", "6")
        }),
        (&["choice", "remove", db, "Is", "Open"], &|| {
            pick(&tent, "Open")
        }),
        (&["view", "remove", db, "Plan"], &sort),
        (&["page", "move", &work, "--before", trip], &|| {
            move_into(trip, &other);
        }),
        (&["page", "move", &work, "--before", &list], &|| {
            move_into(&list, &same[1]);
        }),
        (&["page", "trash", &work], &|| move_into(&inner, &work)),
        (&["history", "restore", trip, version], &|| write(0, "ten")),
        (&["picture", "add", trip, &picture], &|| {
            fs::write(&picture, [&gif[..], b"x"].concat()).unwrap();
        }),
    ];
    set(&home, AccessMode::Ask, None);
    let user = AssistantsService::new(&home.db);
    for (args, act) in cases {
        let child = home.start(args);
        let question = question(&user);
        act();
        let state = || {
            (
                home.markdown(trip),
                load(),
                block_on(home.pages().tree()).unwrap(),
            )
        };
        let before = state();
        block_on(user.answer(question.id, true)).unwrap();
        let error = errors(&child.wait_with_output().unwrap());
        assert!(
            error.contains("another program changed"),
            "{args:?}: {error}"
        );
        assert_eq!(state(), before, "{args:?}");
    }

    // A change next to it stops nothing. A new field has a new id each time that the action starts.
    let controls: [(&[&str], &dyn Fn()); 4] = [
        (&["block", "edit", trip, block, "- New"], &|| {
            write(1, "END")
        }),
        (&["choice", "remove", db, "Is", "Open"], &|| {
            pick(&rope, "Done")
        }),
        (&["field", "remove", db, "Notes"], &|| {
            let places = block_on(home.pages().tree()).unwrap();
            let places = places.places_before(id(&rope).into(), id(&tent).into());
            block_on(home.pages().set_places(places.unwrap())).unwrap();
        }),
        (
            &["view", "new", &boards, "Board", "--layout", "board"],
            &|| (),
        ),
    ];
    for (args, act) in controls {
        let child = home.start(args);
        let question = question(&user);
        act();
        block_on(user.answer(question.id, true)).unwrap();
        assert_eq!(errors(&child.wait_with_output().unwrap()), "", "{args:?}");
    }
    assert_eq!(home.markdown(trip), "- New\n- END");
    // The pages inside go also.
    let child = home.start(&["page", "trash", &work]);
    let last = question(&user);
    assert_eq!(last.summary, "Move “Work” to the Trash, with 1 page inside");
    block_on(user.answer(last.id, false)).unwrap();
    child.wait_with_output().unwrap();
}

/// Waits for the next question of the program.
fn question(user: &AssistantsService) -> Request {
    let start = Instant::now();
    loop {
        if let Some(question) = block_on(user.waiting()).unwrap().pop() {
            return question;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(10));
    }
}
