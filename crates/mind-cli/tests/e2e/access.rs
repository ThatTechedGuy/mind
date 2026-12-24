//! What: This file is responsible for testing the access that the user gives, with the real program and the
//! real app.
//! Why: the user must be sure that an assistant changes nothing without the access for it.
//! How: the test sets the access as the settings do, and runs commands. In the mode "ask", the program waits
//! in the background while the test answers in the app.

use std::{
    process::Child,
    thread,
    time::{Duration, Instant},
};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use mind_core::{Access, AccessMode, AssistantsService, DatabasesService, Request, RequestState};
use uuid::Uuid;

use crate::{
    program::{Home, errors},
    support::{open_app, wait_until},
};

fn set(home: &Home, mode: AccessMode, pages: Option<&[&str]>) {
    let id = |page: &&str| Uuid::parse_str(page).unwrap().into();
    let pages = pages.map(|pages| pages.iter().map(id).collect());
    block_on(AssistantsService::new(&home.db).set_access(Access { mode, pages })).unwrap();
}

/// Assistants can read in each mode. "Only read" refuses each change, and with limited pages, a change works
/// only inside them.
#[test]
fn the_program_keeps_the_access() {
    let home = Home::new();
    let work = home.made(&["page", "new", "Work", "--text", "a"]);
    let diary = home.made(&["page", "new", "Diary", "--text", "b"]);
    set(&home, AccessMode::OnlyRead, None);
    let error = home.error(&["block", "add", &work, "x"]);
    assert!(error.contains("assistants can only read"), "{error}");
    assert_eq!(home.markdown(&work), "a");
    assert!(home.mind(&["access"]).contains("mode: only read"));

    set(&home, AccessMode::Free, Some(&[&work]));
    let inside = home.made(&["page", "new", "Plan", "--inside", &work]);
    home.mind(&["block", "add", &inside, "x"]);
    for args in [
        &["block", "add", &diary, "x"][..],
        &["page", "new", "x"],
        &["page", "move", &diary, "--inside", &work],
        &["page", "move", &inside],
        &["page", "trash", &diary],
        &["setting", "set", "user_name", "x"],
    ] {
        let error = home.error(args);
        assert!(
            error.contains("assistants cannot write here"),
            "{args:?}: {error}"
        );
    }
    assert_eq!(home.markdown(&diary), "b");
    assert!(home.mind(&["access"]).contains(r#""title":"Work""#));
}

/// Waits for the question of the program `child` in the app, checks its text, and answers it. Returns the
/// error of the program, or an empty text.
fn answer(
    child: Child,
    (summary, answer): (&str, &str),
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> String {
    for _ in 0..1000 {
        cx.executor().advance_clock(Duration::from_millis(250));
        wait_until(window, cx, |_| true);
        if cx.has_pending_prompt() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let question = "Let Claude Code change your notes?".to_owned();
    assert_eq!(cx.pending_prompt(), Some((question, summary.to_owned())));
    // A faster answer is a key that the user typed for the page.
    thread::sleep(Duration::from_millis(750));
    cx.simulate_prompt_answer(answer);
    wait_until(window, cx, |_| true);
    let output = thread::spawn(|| child.wait_with_output().unwrap());
    wait_until(window, cx, |_| output.is_finished());
    let output = output.join().unwrap();
    assert_eq!(output.status.success(), output.stderr.is_empty());
    errors(&output)
}

/// In the mode "ask", the app shows what the assistant wants. The change comes only after "Allow". A change
/// that cannot work asks nothing, and with Mind closed, each change fails.
#[gpui_kit::test]
fn the_user_allows_each_change(cx: &mut TestAppContext) {
    let home = Home::new();
    let trip = home.made(&["page", "new", "Trip", "--text", "Book a tent"]);
    let diary = home.made(&["page", "new", "Diary"]);
    set(&home, AccessMode::Ask, Some(&[&trip]));
    let edit = ["page", "edit", &trip, "a tent", "two tents"];
    let error = home.error(&edit);
    assert!(error.contains("Mind must be open"), "{error}");

    cx.executor().allow_parking();
    let (window, _) = open_app(home.paths(), cx);
    let question = "Change “a tent” to “two tents” in “Trip”";
    let refused = answer(home.start(&edit), (question, "Don’t allow"), window, cx);
    assert!(
        refused.contains("the user did not allow this change"),
        "{refused}"
    );
    assert_eq!(home.markdown(&trip), "Book a tent");
    assert_eq!(
        answer(home.start(&edit), (question, "Allow"), window, cx),
        ""
    );
    assert_eq!(home.markdown(&trip), "Book two tents");

    // A rename also changes the links, with one question.
    let rename = home.start(&["page", "rename", &trip, "Holiday"]);
    let question = "Rename “Trip” to “Holiday”";
    assert_eq!(answer(rename, (question, "Allow"), window, cx), "");
    let error = home.error(&["block", "add", &diary, "x"]);
    assert!(error.contains("assistants cannot write here"), "{error}");
    wait_until(window, cx, |_| true);
    assert!(!cx.has_pending_prompt());
}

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
            "Change the row “Tent” in “Camping”: “title” from “Tent” to “Big”, “Price” from “cheap” to \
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
             “number”, “next field” from “Is” to nothing. It removes 1 values",
        ),
        (
            &["field", "edit", db, "Is", "--choices", "Done"],
            "Change the field “Is” in “Camping”: “choices” from “Open” to “Open, Done”",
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
            "Change the view “Table” in “Camping”: “name” from “Table” to “All”, “filters” from nothing to \
             “Is is Open”",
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

    // The user changes the table during the question. The yes was for the table as it was.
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
    let error = errors(&child.wait_with_output().unwrap());
    assert!(
        error.contains("the database changed at the same time"),
        "{error}"
    );
    let view = home.json(&["database", "read", db])["views"][0].clone();
    assert_eq!(
        (&view["hidden"][0], view["sorts"].as_array().unwrap().len()),
        (&"Is".into(), 0)
    );
    assert_eq!(
        block_on(user.request_state(question.id)).unwrap(),
        RequestState::Refused,
        "the yes is gone"
    );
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
