//! What: This file is responsible for the MCP server. It gives each action of the table as a tool, on stdin
//! and stdout.
//! Why: Claude Code and Amp start `mind mcp` and find all the actions, with no shell and no help pages.
//! How: `rmcp` speaks the protocol. Each call opens the notes and runs the action on a thread that can wait,
//! because the user can need minutes to answer a question. Two changes never run at the same time, but a
//! read does not wait for them. When the assistant closes stdin, `Input` tells it to an open question, which
//! then goes away. The library alone would wait some seconds for the answer.

use std::{
    borrow::Cow,
    io,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt as _,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
        ToolAnnotations,
    },
    service::RequestContext,
    transport::stdio,
};
use serde_json::{Map, Value, json};
use tokio::{
    io::{AsyncRead, ReadBuf},
    runtime::Builder,
    task::spawn_blocking,
};

use crate::{
    actions::{ACTIONS, Action, Kind, Param, text},
    author,
    mind::{Failure, Mind},
};

/// What an assistant reads one time, before it uses the tools.
const INSTRUCTIONS: &str = "\
Mind has the notes of the user. The user can have Mind open and see each change at once, with your name.

A page has a text of blocks. The text is Mind Markdown: CommonMark with tables, to-dos (- [ ]), and \
~~strikethrough~~, and these tags, each alone on its line with blank lines around it: <callout \
colour=\"blue\">, <toggle>, <tabs>, <tab>, and <inside> for the children of a block. <u> and <span \
colour=\"red\"> are for a part of a line. Read a page that has a tag before you write one. A link to a page is \
[Title](mind://page/<id>), and a picture is ![](mind://file/<id>).

To change a text, use page_edit with the exact Markdown from page_read. page_write replaces all the text, and \
needs the version from page_read. The user can write in the same page at the same time: both changes stay.

A database is a page, and its rows are pages inside it. Fields, choices, and views have names, and the values \
of a row are texts.

You cannot delete for ever: page_trash moves to the Trash. change_undo takes one of your changes back.";

/// The time for the open calls to stop after the assistant went away.
const LAST_TIME: Duration = Duration::from_secs(1);

/// Runs the server until the assistant closes stdin.
pub fn serve() -> io::Result<()> {
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let served = runtime.block_on(async {
        let server = Server::default();
        let (stdin, stdout) = stdio();
        let input = Input {
            stdin,
            closed: server.closed.clone(),
        };
        let server = server.serve((input, stdout)).await;
        let server = server.map_err(io::Error::other)?;
        server.waiting().await.map_err(io::Error::other)
    });
    runtime.shutdown_timeout(LAST_TIME);
    served.map(|_| ())
}

/// Stdin. It notes in `closed` that the assistant closed it.
struct Input<T> {
    stdin: T,
    closed: Arc<AtomicBool>,
}

impl<T: AsyncRead + Unpin> AsyncRead for Input<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buffer.filled().len();
        let read = Pin::new(&mut self.stdin).poll_read(cx, buffer);
        if read.is_ready() && buffer.filled().len() == before {
            self.closed.store(true, Ordering::Relaxed);
        }
        read
    }
}

/// The server.
#[derive(Default)]
struct Server {
    /// The lock for the calls that change the notes.
    writes: Arc<Mutex<()>>,
    /// Whether the assistant closed stdin.
    closed: Arc<AtomicBool>,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mind", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            ACTIONS.iter().map(tool).collect(),
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let action = ACTIONS.iter().find(|action| action.tool() == request.name);
        let action = action.ok_or_else(|| {
            let message = format!("Mind has no tool “{}”", request.name);
            ErrorData::invalid_params(message, None)
        })?;
        let author = author::of_client(context.client_info());
        let args = request.arguments.unwrap_or_default();
        let (writes, closed) = (self.writes.clone(), self.closed.clone());
        let answer = spawn_blocking(move || {
            // The build stops at a panic, thus no thread can leave the lock broken.
            let _writes = (!action.reads).then(|| writes.lock());
            let stopped = || context.ct.is_cancelled() || closed.load(Ordering::Relaxed);
            let mind = Mind::open(&author, &stopped)?;
            // The assistant can stop a call that waits for the lock, or for another program at the open.
            if context.ct.is_cancelled() {
                return Err(Failure::new("the assistant stopped this call"));
            }
            action.run(&mind, args)
        });
        let answer = answer
            .await
            .map_err(|error| ErrorData::internal_error(error.to_string(), None))?;
        Ok(match answer {
            Ok(answer) => CallToolResult::success(vec![ContentBlock::text(text(&answer))]),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
        }
        .into())
    }
}

/// The tool of `action`.
pub fn tool(action: &Action) -> Tool {
    let params = action.params.iter();
    let properties: Map<String, Value> = params
        .clone()
        .map(|param| (param.name.to_owned(), schema(param)))
        .collect();
    let needed = params.filter(|param| param.needed).map(|param| param.name);
    let needed: Vec<&str> = needed.collect();
    let schema = json!({
        "type": "object",
        "properties": properties,
        "required": needed,
        "additionalProperties": false,
    });
    let Value::Object(schema) = schema else {
        unreachable!("the schema is an object");
    };
    // Each change can be taken back, thus no tool destroys something.
    let hints = ToolAnnotations::new()
        .read_only(action.reads)
        .destructive(false)
        .open_world(false);
    // The help names the commands. A tool has another name.
    let help = names(action.help);
    Tool::new(action.tool(), help, Arc::new(schema)).with_annotations(hints)
}

/// The JSON schema of the value of `param`.
fn schema(param: &Param) -> Value {
    let mut schema = match param.kind {
        Kind::Text | Kind::Markdown => json!({ "type": "string" }),
        Kind::OneOf(words) => json!({ "type": "string", "enum": words }),
        Kind::Count => json!({ "type": "integer", "minimum": 0 }),
        Kind::Flag => json!({ "type": "boolean" }),
        Kind::Texts => json!({ "type": "array", "items": { "type": "string" } }),
        Kind::Values => {
            json!({ "type": "object", "additionalProperties": { "type": "string" } })
        }
    };
    schema["description"] = names(param.help).into();
    schema
}

/// `help` with the names of the tools in the place of the names of the commands, such as `page_read`.
fn names(help: &'static str) -> Cow<'static, str> {
    let mut parts = help.split('`');
    let mut out = parts.next().unwrap_or_default().to_owned();
    if out.len() == help.len() {
        return help.into();
    }
    for (index, part) in parts.enumerate() {
        match index % 2 {
            0 => out += &part.replace(' ', "_"),
            _ => out += part,
        }
    }
    out.into()
}
