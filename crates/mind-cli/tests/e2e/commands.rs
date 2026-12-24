//! What: This file is responsible for testing the commands on pages, blocks, and pictures, with the real
//! program.
//! Why: an assistant changes one part of a note. The other parts must stay, also those that Markdown cannot
//! show, and a mistake of the assistant must change nothing.
//! How: the tests run `mind` as Claude Code does, and read the result with the core.

use std::{collections::HashSet, fs, thread};

use futures_executor::block_on;
use mind_core::{HistoryService, PageId, markdown};
use mind_editor::{Block, BlockId, BlockKind, Document, Picture};
use uuid::Uuid;

use crate::program::{Home, all};

/// A PNG picture of 1 × 1 pixels.
pub const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 100, 248, 207, 80, 15, 0, 3,
    134, 1, 128, 90, 52, 125, 107, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn page_id(id: &str) -> PageId {
    Uuid::parse_str(id).unwrap().into()
}

/// The blocks of the page `id` in the database.
fn blocks(home: &Home, id: &str) -> Vec<Block> {
    let (_, text) = block_on(home.pages().open(page_id(id))).unwrap();
    text.blocks().to_vec()
}

/// A picture has a width, and a toggle is closed: Markdown shows neither. An edit of one line, a write of the
/// whole text, and a move of a block keep both.
#[test]
fn an_edit_keeps_what_markdown_cannot_show() {
    let home = Home::new();
    let id = home.made(&["page", "new", "Trip", "--text", "one\n\n- two\n- three"]);
    let file = home.file("tent.png", PNG);
    let picture = home.json(&["picture", "add", &id, &file]);
    let picture = picture["picture"].as_str().unwrap();
    let mut old = blocks(&home, &id);
    let last = old.pop().unwrap();
    let kind = last.kind().picture().unwrap();
    assert_eq!(kind.size, (1, 1));
    let narrow = BlockKind::Image(Picture { width: 7, ..kind });
    old.push(Block::new(last.id(), String::new()).with_kind(narrow, 0));
    let closed = BlockKind::Toggle { open: false };
    old.push(Block::new(BlockId::new(), "More".into()).with_kind(closed, 0));
    old.push(Block::new(BlockId::new(), "inside".into()).with_kind(BlockKind::Paragraph, 1));
    let page = page_id(&id);
    let base = block_on(home.pages().open(page)).unwrap().1;
    block_on(
        home.pages()
            .save_merged(page, base, Document::new(old.clone())),
    )
    .unwrap();

    home.mind(&["page", "edit", &id, "two", "**2**"]);
    let new = blocks(&home, &id);
    assert_eq!((new[1].id(), new[1].text()), (old[1].id(), "2"));
    assert_eq!([&new[..1], &new[2..]], [&old[..1], &old[2..]]);

    let text = home.markdown(&id);
    let version = home.json(&["page", "read", &id])["version"].clone();
    let version = version.as_str().unwrap();
    let write = ["page", "write", &id, version, "-"];
    let output = home.run_with(&write, &text.replace("one", "- 1"));
    assert!(output.status.success());
    let after = blocks(&home, &id);
    assert_eq!(after[0].kind(), BlockKind::BulletItem);
    assert_eq!(after[1..], new[1..]);
    // The page changed since `version`, thus the same write again does nothing.
    let error = home.error(&["page", "write", &id, version, "x"]);
    assert!(error.contains("not the version of the text now"), "{error}");

    let toggle = old[4].id().uuid().to_string();
    let two = old[1].id().uuid().to_string();
    home.mind(&["block", "move", &id, &toggle, "--before", &two]);
    let moved = blocks(&home, &id);
    assert_eq!(moved[1..3], old[4..6], "the toggle has its child");
    assert_eq!(moved[5], after[3], "the picture");

    let copy = home.file("x", b"").replace("/x", "/copy.png");
    home.mind(&["picture", "save", picture, &copy]);
    assert_eq!(fs::read(&copy).unwrap(), PNG);
    for (path, expected) in [
        (&*copy, "exists"),
        ("copy.png", "is not a full path"),
        (&*copy.replace("png", "zshrc"), "must end with .png"),
    ] {
        let error = home.error(&["picture", "save", picture, path]);
        assert!(error.contains(expected), "{error}");
    }
}

/// The assistant reads a page, the user adds words, and the assistant edits another part. A write with a
/// version from before the words does nothing, also after that edit. A part of a page has no version.
#[test]
fn a_write_never_removes_words_that_the_assistant_did_not_read() {
    let home = Home::new();
    let id = home.made(&[
        "page",
        "new",
        "Trip",
        "--text",
        "one\n\n- two\n  - three\n\nfour",
    ]);
    let read = home.json(&["page", "read", &id]);
    let page = page_id(&id);
    let base = block_on(home.pages().text(page)).unwrap();
    let mut new = base.blocks().to_vec();
    new.push(Block::new(BlockId::new(), "of the user".into()));
    block_on(home.pages().save_merged(page, base, Document::new(new))).unwrap();
    let edited = home.json(&["page", "edit", &id, "one", "ONE"]);
    assert_eq!(edited["version"], serde_json::Value::Null);
    let version = read["version"].as_str().unwrap();
    home.error(&["page", "write", &id, version, "mine"]);
    let all = "ONE\n\n- two\n  - three\n\nfour\n\nof the user";
    assert_eq!(home.markdown(&id), all);

    let part = home.json(&["page", "read", &id, "--skip", "1", "--limit", "2"]);
    assert_eq!(part["markdown"], "- two\n  - three\n\nfour\n");
    assert_eq!(
        [&part["total"], &part["version"]],
        [&4.into(), &serde_json::Value::Null]
    );
    let part = home.json(&["block", "list", &id, "--skip", "4", "--limit", "9"]);
    assert_eq!(all_texts(&part), ["of the user"]);
    assert_eq!(part["total"], 5);
}

/// A part of a page has the numbers of the whole page, thus an edit of its text changes the right item.
#[test]
fn a_part_of_a_page_has_its_own_place() {
    let home = Home::new();
    let list = "1. a\n2. b\n3. a\n4. c";
    let id = home.made(&["page", "new", "Plan", "--text", list]);
    let part = home.json(&["page", "read", &id, "--skip", "2"]);
    assert_eq!(part["markdown"], "3. a\n4. c\n");
    home.mind(&["page", "edit", &id, "3. a", "3. A"]);
    assert_eq!(home.markdown(&id), "1. a\n2. b\n3. A\n4. c");
}

/// The texts of the blocks in `answer`.
fn all_texts(answer: &serde_json::Value) -> Vec<String> {
    all(answer, "blocks", "text")
}

/// Blocks go to a place, change with their children, and go away. A place that the kind does not allow is
/// an error, and the page stays.
#[test]
fn blocks_have_places() {
    let home = Home::new();
    let table = "| a | b |\n| --- | --- |\n| c | d |";
    let id = home.made(&["page", "new", "Plan", "--text", &format!("one\n\n{table}")]);
    let list = home.json(&["block", "list", &id]);
    let ids = all(&list, "blocks", "id");
    let (one, table, row) = (&ids[0], &ids[1], &ids[2]);
    let added = home.json(&["block", "add", &id, "- x\n  - y\n- z", "--after", one]);
    let x = added["blocks"][0].as_str().unwrap();
    assert_eq!(added["blocks"].as_array().unwrap().len(), 2, "x and z");
    home.mind(&["block", "add", &id, "last child", "--inside", x]);
    home.mind(&["block", "add", &id, "- first", "--before", one]);
    let start = "- first\n\none\n\n- x\n  - y\n\n  last child\n\n- z\n\n";
    let shown = home.markdown(&id);
    assert!(shown.starts_with(start), "{shown}");
    assert_eq!(
        home.json(&["block", "read", &id, x])["markdown"],
        "- x\n  - y\n\n  last child\n"
    );

    home.mind(&["block", "edit", &id, x, "- X"]);
    assert!(
        home.markdown(&id)
            .starts_with("- first\n\none\n\n- X\n- z\n\n")
    );
    let before = home.markdown(&id);
    for place in ["--before", "--after", "--inside"] {
        let error = home.error(&["block", "add", &id, "text", place, row]);
        assert!(
            error.contains("a block of this kind cannot go there"),
            "{error}"
        );
    }
    let error = home.error(&["block", "add", &id, "text", "--before", one, "--after", one]);
    assert!(error.contains("give only one of"), "{error}");
    // A block cannot go next to itself or into itself.
    let error = home.error(&["block", "move", &id, table, "--after", row]);
    assert!(error.contains("no block with this id"), "{error}");
    // A row goes only into a table, and there only next to rows with as many cells.
    let error = home.error(&["block", "move", &id, row]);
    assert!(
        error.contains("a block of this kind cannot go there"),
        "{error}"
    );
    let error = home.error(&["page", "edit", &id, "zebra", "E"]);
    assert!(error.contains("“old” is not in the page"), "{error}");
    let error = home.error(&["page", "edit", &id, "| ", "E"]);
    assert!(error.contains("times. Give more"), "{error}");
    assert_eq!(home.markdown(&id), before);

    for block in all(&home.json(&["block", "list", &id]), "blocks", "id") {
        // The children of the table go with it.
        let _ = home.run_with(&["block", "remove", &id, &block], "");
    }
    assert_eq!(
        blocks(&home, &id).len(),
        1,
        "a page has at least one paragraph"
    );
}

/// The tree, the favourites, the Trash, the links, the history, and the changes, one after the other.
#[test]
fn pages_have_places_links_and_versions() {
    let home = Home::new();
    let [a, b, c] = ["Alpha", "Beta", "Gamma"].map(|title| home.made(&["page", "new", title]));
    let titles = |args: &[&str]| all(&home.json(args), "pages", "title");
    home.mind(&["page", "move", &c, "--before", &a]);
    assert_eq!(titles(&["page", "list"]), ["Gamma", "Alpha", "Beta"]);
    home.mind(&["page", "move", &c, "--after", &a]);
    assert_eq!(titles(&["page", "list"]), ["Alpha", "Gamma", "Beta"]);
    home.mind(&["page", "move", &c, "--inside", &b]);
    assert_eq!(titles(&["page", "list"]), ["Alpha", "Beta"]);
    assert_eq!(
        titles(&["page", "list", "--all"]),
        ["Alpha", "Beta", "Gamma"]
    );
    assert_eq!(titles(&["page", "list", "--inside", &b]), ["Gamma"]);
    let error = home.error(&["page", "move", &b, "--inside", &c]);
    assert!(error.contains("inside the page itself"), "{error}");
    assert!(
        home.mind(&["page", "info", &c])
            .contains("path: Beta / Gamma\n")
    );

    home.mind(&["favourite", "add", &a, &b]);
    home.mind(&["favourite", "move", &b, "--before", &a]);
    assert_eq!(titles(&["favourite", "list"]), ["Beta", "Alpha"]);
    home.mind(&["favourite", "remove", &b]);
    assert_eq!(titles(&["favourite", "list"]), ["Alpha"]);

    home.mind(&[
        "block",
        "add",
        &a,
        &format!("- See [Beta](mind://page/{b})"),
    ]);
    home.mind(&["page", "rename", &b, "-Bravo-"]);
    assert_eq!(
        home.markdown(&a),
        format!("<br>\n\n- See [-Bravo-](mind://page/{b})")
    );
    let links = home.json(&["link", "list", &b]);
    assert_eq!(all(&links, "from", "title"), ["Alpha"]);
    assert_eq!(
        all(&home.json(&["link", "list", &a]), "to", "title"),
        ["-Bravo-"]
    );
    assert_eq!(titles(&["page", "find", "bravo"])[0], "-Bravo-");

    home.mind(&["page", "trash", &b]);
    assert_eq!(titles(&["page", "list", "--all"]), ["Alpha"]);
    assert_eq!(titles(&["trash", "list"]), ["-Bravo-"]);
    let error = home.error(&["page", "read", &b]);
    assert!(error.contains("in the Trash"), "{error}");
    home.mind(&["trash", "restore", &b]);
    assert_eq!(
        titles(&["page", "list", "--all"]),
        ["Alpha", "-Bravo-", "Gamma"]
    );

    // The user changes the page. The change of the assistant after it makes a version of the text of the
    // user.
    let page = page_id(&a);
    let base = block_on(home.pages().open(page)).unwrap().1;
    let mine = Document::new(markdown::read("of the user"));
    block_on(home.pages().save_merged(page, base, mine)).unwrap();
    let version = home.json(&["page", "read", &a])["version"].clone();
    let version = version.as_str().unwrap();
    home.mind(&["page", "write", &a, version, "of the assistant"]);
    let versions = home.json(&["history", "list", &a]);
    let by = all(&versions, "versions", "by");
    assert_eq!(by[..2], ["Claude Code", "the user"]);
    let old = &all(&versions, "versions", "id")[1];
    assert_eq!(
        home.json(&["history", "read", &a, old])["markdown"],
        "of the user\n"
    );
    home.mind(&["history", "restore", &a, old]);
    assert_eq!(home.markdown(&a), "of the user");
    let user = HistoryService::new(&home.db);
    let versions = block_on(user.list(page)).unwrap();
    assert_eq!(versions[0].author(), Some("Claude Code"));

    let last = &all(&home.json(&["change", "list"]), "changes", "id")[0];
    home.mind(&["change", "undo", last]);
    assert_eq!(home.markdown(&a), "of the assistant");
    let time = &all(&home.json(&["history", "list", &a]), "versions", "edited");
    assert!(time[1].contains("20"));
    let changes = home.json(&["change", "list", "--limit", "2"]);
    let what = all(&changes, "changes", "what");
    let start = "Undo of Claude Code: Restore the version of “Alpha” of ";
    assert!(
        what[0].starts_with(start) && what[0].ends_with(" by the user"),
        "{what:?}"
    );
    assert_eq!(
        what[1],
        "Change “of the user” to “of the assistant” in “Alpha”"
    );
    assert!(all(&changes, "changes", "made")[0].contains("20"));
    let error = home.error(&["change", "undo", last]);
    assert!(error.contains("taken back already"), "{error}");
}

/// An assistant adds a row to a table and removes it from the bottom, thus two changes have other rows. Undo of the
/// first one changes nothing and tells where the old page is.
#[test]
fn undo_of_a_table_that_changed_later_changes_nothing() {
    let home = Home::new();
    let table = "| a | b |\n| --- | --- |\n| c | d |";
    let id = home.made(&["page", "new", "Plan", "--text", table]);
    home.mind(&["page", "edit", &id, "| c | d |", "| c | d |\n| e | f |"]);
    let first = all(&home.json(&["change", "list"]), "changes", "id")[0].clone();
    home.mind(&["page", "edit", &id, "| c | d |\n", ""]);
    let now = home.markdown(&id);
    let error = home.error(&["change", "undo", &first]);
    assert!(
        error.contains("Nothing was taken back") && error.contains("page history"),
        "{error}"
    );
    assert_eq!(home.markdown(&id), now);
    assert!(all(&home.json(&["change", "list"]), "changes", "id").contains(&first));
}

/// Eight programs add a line to one page at the same time, and none of the lines goes away.
#[test]
fn many_writers_lose_no_line() {
    let home = Home::new();
    let id = home.made(&["page", "new", "Log", "--text", "start"]);
    thread::scope(|scope| {
        for n in 0..8 {
            let (home, id) = (&home, &id);
            scope.spawn(move || home.mind(&["block", "add", id, &format!("line {n}")]));
        }
    });
    let lines: HashSet<String> = home
        .markdown(&id)
        .split("\n\n")
        .map(str::to_owned)
        .collect();
    let mut expected: HashSet<String> = (0..8).map(|n| format!("line {n}")).collect();
    expected.insert("start".to_owned());
    assert_eq!(lines, expected);
}

/// A wrong input gives an error that tells what to do, and changes nothing. With no notes, the program makes
/// no file.
#[test]
fn a_wrong_input_changes_nothing() {
    let home = Home::new();
    let id = home.made(&["page", "new", "Plan"]);
    let twice = home.made(&["page", "new", "Twice", "--text", "xaaay"]);
    let gone = Uuid::now_v7().to_string();
    let text = home.file("notes.txt", b"no picture");
    let cases: [(&[&str], &str); 13] = [
        (&["page", "write", &id, "v1", "x"], "Read the page again"),
        (
            &["page", "edit", &id, "-", "-"],
            "only one text can come from stdin",
        ),
        (&["page", "edit", &twice, "aa", "b"], "in the page 2 times"),
        (
            &["page", "icon", &id, "not an emoji"],
            "an icon is one emoji",
        ),
        (&["page", "read", "Plan"], "“Plan” is not an id of Mind"),
        (&["page", "read", &gone], "no page has this id"),
        (&["page", "trash", &id, &gone], "no page has this id"),
        (
            &["page", "new", "x", "--inside", &gone],
            "no page has this id",
        ),
        (&["trash", "restore", &id], "the Trash has no page"),
        (
            &["picture", "add", &id, &text],
            "not a PNG, JPEG, GIF, or WebP",
        ),
        (&["picture", "add", &id, "/dev/zero"], "is not a picture"),
        (
            &["setting", "set", "nope", "x"],
            "no setting with this name",
        ),
        (
            &["block", "add", &id, &format!("![](mind://file/{gone})")],
            "no file with this address",
        ),
    ];
    let before = home.json(&["change", "list"])["total"].clone();
    for (args, expected) in cases {
        let error = home.error(args);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    assert_eq!(home.json(&["change", "list"])["total"], before);

    let empty = home.paths().preferences.with_file_name("empty");
    let output = home.command(&["page", "list"]).env("HOME", &empty).output();
    let output = output.unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("Open Mind one time first"));
    assert!(!output.status.success() && !empty.exists());
}
