//! What: This file is responsible for testing the MCP server of the real program.
//! Why: Claude Code and Amp work only through this server. Each tool must do its work with the names that the
//! list of the tools gives.
//! How: the test is a small client. It writes one line of JSON for each request to stdin and reads the
//! answers from stdout, as an assistant does. The library of the server has no part in it.

use std::{
    collections::BTreeSet,
    io::{BufRead as _, BufReader, Write as _},
    process::{Child, ChildStdin, ChildStdout, Command},
    thread,
    time::{Duration, Instant},
};

use futures_executor::block_on;
use mind_core::{Access, AccessMode, AssistantsService, Request};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::program::{Home, all};

/// A client of the server.
struct Client {
    server: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
    /// The tools that the client called.
    called: BTreeSet<String>,
}

impl Client {
    /// Starts the server and does the handshake with the name `name`.
    fn new(home: &Home, name: &str) -> (Self, Value) {
        let mut server = home.start(&["mcp"]);
        let mut client = Self {
            input: server.stdin.take().unwrap(),
            output: BufReader::new(server.stdout.take().unwrap()),
            server,
            next: 0,
            called: BTreeSet::new(),
        };
        let params = json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": name, "version": "1" },
        });
        let hello = client.ask("initialize", params);
        client.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        (client, hello)
    }

    fn send(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
    }

    /// Sends a request and returns the whole answer.
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// Calls the tool `name`. `Err` is the text of an error of the tool.
    fn call(&mut self, name: &str, args: Value) -> Result<String, String> {
        self.called.insert(name.to_owned());
        let answer = self.ask("tools/call", json!({ "name": name, "arguments": args }));
        let text = answer["result"]["content"][0]["text"].as_str();
        let text = text.unwrap_or_else(|| panic!("{answer}")).to_owned();
        match answer["result"]["isError"] == true {
            true => Err(text),
            false => Ok(text),
        }
    }

    /// Calls the tool `name`, which must do its work, and returns the value `value` of the answer.
    #[track_caller]
    fn get(&mut self, value: &str, name: &str, args: Value) -> String {
        let text = self.call(name, args).unwrap();
        let start = format!("{value}: ");
        let line = text.lines().find_map(|line| line.strip_prefix(&start));
        line.unwrap_or_else(|| panic!("{text}")).to_owned()
    }

    /// Closes stdin and waits for the end of the server.
    fn stop(mut self) {
        drop(self.input);
        assert!(self.server.wait().unwrap().success());
    }
}

/// The handshake, the list of the tools, and one call of each tool. The answers have the ids that the next
/// calls need, thus a tool that does nothing breaks the ones after it.
#[test]
fn an_assistant_uses_each_tool() {
    let home = Home::new();
    let (mut mcp, hello) = Client::new(&home, "claude-code");
    assert_eq!(hello["result"]["serverInfo"]["name"], "mind");
    assert!(
        hello["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("page_edit")
    );
    let tools = mcp.ask("tools/list", json!({}))["result"].clone();
    let names: BTreeSet<String> = all(&tools, "tools", "name").into_iter().collect();

    let page = mcp.get(
        "id",
        "page_new",
        json!({ "title": "Trip", "text": "one\n\ntwo" }),
    );
    let copy = mcp.get("id", "page_copy", json!({ "page": page }));
    let read = mcp.call("page_read", json!({ "page": page })).unwrap();
    assert!(
        read.starts_with("id: ") && read.ends_with("\n\none\n\ntwo\n"),
        "{read}"
    );
    let version = mcp.get("version", "page_read", json!({ "page": page }));
    let edit = json!({ "page": page, "old": "two", "new": "**2** \"b\"\n\n- [ ] three" });
    mcp.call("page_edit", edit).unwrap();
    let now = mcp.get("version", "page_read", json!({ "page": copy }));
    let write = json!({ "page": copy, "text": "new", "version": now });
    mcp.call("page_write", write).unwrap();
    mcp.call("page_rename", json!({ "page": copy, "title": "Copy" }))
        .unwrap();
    mcp.call("page_icon", json!({ "page": copy, "icon": "🏕️" }))
        .unwrap();
    mcp.call("page_move", json!({ "page": copy, "inside": page }))
        .unwrap();
    assert_eq!(
        mcp.get("path", "page_info", json!({ "page": copy })),
        "Trip / Copy"
    );
    let list = mcp
        .call("page_list", json!({ "all": true, "limit": 10 }))
        .unwrap();
    assert!(list.contains("🏕️") && list.contains("total: 2"), "{list}");
    let found = mcp.call("page_find", json!({ "text": "three" })).unwrap();
    assert!(found.contains(&page), "{found}");

    let blocks = mcp.call("block_list", json!({ "page": page })).unwrap();
    let block: Value = serde_json::from_str(blocks.lines().nth(2).unwrap()).unwrap();
    let block = json!({ "page": page, "block": block["id"] });
    let with = |more: Value| {
        let mut args = block.clone();
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        args
    };
    mcp.call("block_edit", with(json!({ "text": "ONE" })))
        .unwrap();
    mcp.call("block_move", block.clone()).unwrap();
    assert_eq!(mcp.call("block_read", block.clone()).unwrap(), "\nONE\n");
    mcp.call("block_remove", block.clone()).unwrap();
    let link = format!("[Copy](mind://page/{copy})");
    mcp.call("block_add", json!({ "page": page, "text": link }))
        .unwrap();
    let links = mcp.call("link_list", json!({ "page": page })).unwrap();
    assert!(links.contains(&copy), "{links}");
    let read = mcp.call("page_read", json!({ "page": page })).unwrap();
    assert!(
        read.ends_with(&format!("\n\n**2** \"b\"\n\n- [ ] three\n\n{link}\n")),
        "{read}"
    );
    let late = json!({ "page": page, "text": "x", "version": version });
    assert!(
        mcp.call("page_write", late)
            .unwrap_err()
            .contains("Read the page again")
    );

    for (tool, args) in [
        ("favourite_add", json!({ "pages": [page, copy] })),
        ("favourite_move", json!({ "page": copy, "before": page })),
        ("favourite_remove", json!({ "pages": page })),
        ("page_trash", json!({ "pages": [copy] })),
    ] {
        mcp.call(tool, args).unwrap();
    }
    assert!(mcp.call("trash_list", json!({})).unwrap().contains(&copy));
    mcp.call("trash_restore", json!({ "pages": [copy] }))
        .unwrap();
    assert!(
        mcp.call("favourite_list", json!({}))
            .unwrap()
            .contains(&copy)
    );

    // The text of the user becomes a version when the assistant changes it.
    let user = home.pages();
    let id = block_on(user.add("Mine", vec!["of the user".into()])).unwrap();
    let id = uuid::Uuid::from(id).to_string();
    let version = mcp.get("version", "page_read", json!({ "page": id }));
    let write = json!({ "page": id, "text": "x", "version": version });
    mcp.call("page_write", write).unwrap();
    let versions = mcp.call("history_list", json!({ "page": id })).unwrap();
    assert!(versions.contains("Claude Code"), "{versions}");
    let old: Value = serde_json::from_str(versions.lines().nth(3).unwrap()).unwrap();
    let old = json!({ "page": id, "version": old["id"] });
    let read = mcp.call("history_read", old.clone()).unwrap();
    assert!(read.ends_with("of the user\n"), "{read}");
    mcp.call("history_restore", old).unwrap();

    let db = mcp.get(
        "id",
        "database_new",
        json!({ "title": "Tasks", "inside": page }),
    );
    let new =
        json!({ "database": db, "name": "Status", "kind": "one choice", "choices": ["Open"] });
    mcp.call("field_new", new).unwrap();
    let new = json!({ "database": db, "name": "Price", "kind": "number" });
    mcp.call("field_new", new).unwrap();
    let values = json!({ "Status": "Done", "Price": 7.5 });
    let new = json!({ "database": db, "title": "Tent", "values": values });
    let row = mcp.get("id", "row_new", new);
    mcp.call("row_edit", json!({ "row": row, "values": { "Price": 8 } }))
        .unwrap();
    for (tool, args) in [
        (
            "field_edit",
            json!({ "database": db, "field": "Price", "name": "Cost" }),
        ),
        (
            "choice_edit",
            json!({ "database": db, "field": "Status", "choice": "Done", "name": "Bought" }),
        ),
        (
            "choice_remove",
            json!({ "database": db, "field": "Status", "choice": "Open" }),
        ),
        (
            "view_new",
            json!({ "database": db, "name": "All", "group": "Status" }),
        ),
        (
            "view_edit",
            json!({ "database": db, "view": "All", "filters": ["Cost is more than 7.9"] }),
        ),
    ] {
        mcp.call(tool, args).unwrap();
    }
    let rows = mcp
        .call("row_list", json!({ "database": db, "view": "All" }))
        .unwrap();
    assert!(
        rows.contains(r#""values":{"Status":"Bought","Cost":"8"}"#),
        "{rows}"
    );
    let facts = mcp
        .call("database_read", json!({ "database": db }))
        .unwrap();
    assert!(
        facts.contains("Cost is more than 7.9") && !facts.contains("Open"),
        "{facts}"
    );
    mcp.call("view_remove", json!({ "database": db, "view": "All" }))
        .unwrap();
    mcp.call("field_remove", json!({ "database": db, "field": "Cost" }))
        .unwrap();

    let picture = home.file("a.gif", b"GIF89a\x02\0\x03\0\0\0\0;");
    let address = mcp.get(
        "picture",
        "picture_add",
        json!({ "page": page, "file": picture }),
    );
    let saved = picture.replace("a.gif", "b.gif");
    mcp.call("picture_save", json!({ "picture": address, "file": saved }))
        .unwrap();
    mcp.call(
        "setting_set",
        json!({ "name": "user_name", "value": "Sam" }),
    )
    .unwrap();
    assert!(mcp.call("setting_list", json!({})).unwrap().contains("Sam"));
    let changes = mcp.call("change_list", json!({ "limit": 1 })).unwrap();
    let last: Value = serde_json::from_str(changes.lines().nth(2).unwrap()).unwrap();
    mcp.call("change_undo", json!({ "change": last["id"] }))
        .unwrap();
    assert!(!mcp.call("setting_list", json!({})).unwrap().contains("Sam"));
    assert_eq!(mcp.get("mode", "access", json!({})), "change freely");
    assert_eq!(mcp.called, names, "the test calls each tool");
    // The client can call a tool that only reads with no question to the user. "picture_save" writes a file.
    let tools = tools["tools"].as_array().unwrap().iter();
    let reads = tools.filter(|tool| tool["annotations"]["readOnlyHint"] == true);
    let reads: BTreeSet<&str> = reads.map(|tool| tool["name"].as_str().unwrap()).collect();
    assert!(reads.contains("page_read") && !reads.contains("picture_save"));

    let error = mcp.call("page_list", json!({ "limmit": 1 })).unwrap_err();
    assert!(error.contains("has no “limmit”"), "{error}");
    let error = mcp.call("page_read", json!({})).unwrap_err();
    assert!(error.contains("needs “page”"), "{error}");
    let error = mcp
        .call("page_list", json!({ "limit": "many" }))
        .unwrap_err();
    assert!(error.contains("must be a number"), "{error}");
    let none = mcp.ask(
        "tools/call",
        json!({ "name": "page_delete", "arguments": {} }),
    );
    assert!(none["error"]["message"].is_string(), "{none}");
    mcp.stop();
}

/// The user wants a question before each change.
fn ask_each_time(home: &Home) -> AssistantsService {
    let user = AssistantsService::new(&home.db);
    let access = Access {
        mode: AccessMode::Ask,
        pages: None,
    };
    block_on(user.set_access(access)).unwrap();
    user
}

/// Waits until the app has `count` questions for the user, and returns them.
fn wait_for_questions(user: &AssistantsService, count: usize) -> Vec<Request> {
    let start = Instant::now();
    loop {
        let waiting = block_on(user.waiting()).unwrap();
        if waiting.len() == count {
            return waiting;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{waiting:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The request number `id` to make a page with the title `title`.
fn new_page(id: u64, title: &str) -> Value {
    let call = json!({ "name": "page_new", "arguments": { "title": title } });
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": call })
}

/// The assistant goes away while the user sees its question: it closes stdin, or a signal stops the server
/// or a command. The question goes at once. The name is the one that the client told.
#[test]
fn a_stopped_assistant_leaves_no_question() {
    let home = Home::new();
    let user = ask_each_time(&home);
    let (mut mcp, _) = Client::new(&home, "My\n helper");
    mcp.send(new_page(9, "x"));
    assert_eq!(wait_for_questions(&user, 1)[0].author, "My helper");
    // A read does not wait for the answer.
    assert!(
        mcp.call("page_list", json!({}))
            .unwrap()
            .contains("total: 0")
    );
    let start = Instant::now();
    mcp.stop();
    assert!(start.elapsed() < Duration::from_secs(2));
    wait_for_questions(&user, 0);

    let signal = |signal: &str, mut child: Child| {
        wait_for_questions(&user, 1);
        let pid = child.id().to_string();
        let sent = Command::new("kill").args([signal, &pid]).status().unwrap();
        assert!(sent.success() && !child.wait().unwrap().success());
        wait_for_questions(&user, 0);
    };
    let (mut mcp, _) = Client::new(&home, "claude-code");
    mcp.send(new_page(9, "x"));
    signal("-TERM", mcp.server);
    signal("-INT", home.start(&["page", "new", "x"]));
    signal("-HUP", home.start(&["page", "new", "x"]));
}

/// The assistant sends three changes at once, and stops two of them: the one that the user sees, and one that
/// waits for it. The third one does its work after the yes.
#[test]
fn a_cancelled_call_changes_nothing() {
    let home = Home::new();
    let user = ask_each_time(&home);
    let (mut mcp, _) = Client::new(&home, "claude-code");
    mcp.send(new_page(11, "one"));
    assert_eq!(
        wait_for_questions(&user, 1)[0].summary,
        "Make the page “one”"
    );
    mcp.send(new_page(12, "two"));
    // The server takes the calls in the order in which they come. The answer to this read comes after it.
    mcp.call("page_list", json!({})).unwrap();
    for id in [12, 11] {
        let params = json!({ "requestId": id });
        let cancelled = "notifications/cancelled";
        mcp.send(json!({ "jsonrpc": "2.0", "method": cancelled, "params": params }));
    }
    mcp.call("page_list", json!({})).unwrap();
    wait_for_questions(&user, 0);
    mcp.send(new_page(13, "three"));
    let question = wait_for_questions(&user, 1).remove(0);
    assert_eq!(question.summary, "Make the page “three”");
    block_on(user.answer(question.id, true)).unwrap();
    let mut line = String::new();
    mcp.output.read_line(&mut line).unwrap();
    assert!(
        line.contains("\"id\":13") && line.contains("three"),
        "{line}"
    );
    let tree = block_on(home.pages().list()).unwrap();
    assert_eq!(
        tree.iter().map(|page| page.title()).collect::<Vec<_>>(),
        ["three"]
    );
    mcp.stop();
}

/// Another program keeps the file busy. A call that the assistant cancels then changes nothing later, and ⌃C ends a
/// command with an open question at once.
#[test]
fn a_busy_file_does_not_hold_a_stopped_assistant() {
    let home = Home::new();
    let busy = Connection::open(home.paths().database).unwrap();
    let (mut mcp, _) = Client::new(&home, "claude-code");
    busy.execute_batch("BEGIN IMMEDIATE").unwrap();
    mcp.send(new_page(11, "x"));
    // The call waits for the file.
    thread::sleep(Duration::from_millis(500));
    let params = json!({ "requestId": 11 });
    mcp.send(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": params }));
    thread::sleep(Duration::from_millis(500));
    busy.execute_batch("COMMIT").unwrap();
    // The calls that write wait for each other, thus this one comes after the cancelled one.
    mcp.call("page_new", json!({ "title": "y" })).unwrap();
    let pages = block_on(home.pages().list()).unwrap();
    let titles: Vec<_> = pages.iter().map(|page| page.title()).collect();
    assert_eq!(titles, ["y"]);
    mcp.stop();

    let user = ask_each_time(&home);
    let mut child = home.start(&["page", "new", "x"]);
    wait_for_questions(&user, 1);
    busy.execute_batch("BEGIN IMMEDIATE").unwrap();
    let start = Instant::now();
    let pid = child.id().to_string();
    let sent = Command::new("kill").args(["-INT", &pid]).status().unwrap();
    assert!(sent.success() && !child.wait().unwrap().success());
    assert!(start.elapsed() < Duration::from_secs(4));
}
