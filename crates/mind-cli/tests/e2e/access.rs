//! What: This file is responsible for testing the access that the user gives, with the real program and the
//! real app.
//! Why: the user must be sure that an assistant changes nothing without the access for it.
//! How: the test sets the access as the settings do, and runs commands. In the mode "ask", the program waits
//! in the background while the test answers in the app.

use std::{process::Child, thread, time::Duration};

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use mind_core::{Access, AccessMode, AssistantsService};
use uuid::Uuid;

use crate::{
    program::{Home, errors},
    support::{open_app, wait_until},
};

/// Sets the access as the settings do.
pub fn set(home: &Home, mode: AccessMode, pages: Option<&[&str]>) {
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
    let question = "Change “Book a tent” to “Book two tents” in “Trip”";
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
