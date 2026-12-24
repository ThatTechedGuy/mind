//! What: This file is responsible for a small S3 server in the test program. It keeps its objects in memory.
//! Why: CI has no Docker. The tests also need failures at an exact step, such as a connection that stops
//! after the upload, which a real server does not make on request.
//! How: a thread takes the connections, and each connection gets its own thread and one request. The server
//! knows PUT with `If-None-Match` and GET. It checks the id of the key and the time, but not the signature:
//! the same tests against SeaweedFS check that.

use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use jiff::{SignedDuration, Timestamp, tz::TimeZone};

use super::remote::Storage;

/// What goes wrong in the next request.
#[derive(Debug, Clone, Copy)]
pub(super) enum Fault {
    /// The server answers with this status and this error, and does nothing.
    Answer(u16, &'static str),
    /// The connection stops before the server does the request.
    CutBefore,
    /// The server does the request, and the connection stops in the answer.
    CutAfter,
    /// The server waits before it does the request.
    Wait(Duration),
}

#[derive(Default)]
struct State {
    objects: HashMap<String, Vec<u8>>,
    faults: VecDeque<Fault>,
    /// The time of the server less the time of this device.
    ahead: SignedDuration,
    /// Takes each second write and tells nothing, as some storages do.
    writes_over: bool,
}

/// A server with the bucket `mind`. It runs until the test program ends.
#[derive(Clone)]
pub(super) struct TestServer {
    port: u16,
    state: Arc<Mutex<State>>,
}

impl TestServer {
    pub(super) fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = Self {
            port,
            state: Arc::default(),
        };
        let state = server.state.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let state = state.clone();
                // A client that stops in a request is no failure of the server.
                thread::spawn(move || stream.and_then(|stream| serve(&stream, &state)));
            }
        });
        server
    }

    pub(super) fn storage(&self) -> Storage {
        Storage {
            address: format!("http://127.0.0.1:{}", self.port),
            region: "us-east-1".into(),
            bucket: "mind".into(),
            key_id: "mind".into(),
            secret: "mind-secret".into(),
        }
    }

    /// The next requests go wrong like this, one after the other.
    pub(super) fn fail(&self, faults: impl IntoIterator<Item = Fault>) {
        self.state.lock().unwrap().faults.extend(faults);
    }

    pub(super) fn set_ahead(&self, ahead: SignedDuration) {
        self.state.lock().unwrap().ahead = ahead;
    }

    pub(super) fn write_over(&self) {
        self.state.lock().unwrap().writes_over = true;
    }
}

/// Reads one request from `stream` and answers it.
fn serve(mut stream: &TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        lines.push(line.to_owned());
    }
    let Some(request) = lines.first() else {
        return Ok(());
    };
    let header = |name: &str| {
        let mut headers = lines[1..].iter().filter_map(|line| line.split_once(": "));
        headers.find_map(|(key, value)| key.eq_ignore_ascii_case(name).then_some(value))
    };
    let length = header("content-length").map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;

    let mut words = request.split(' ');
    let (method, target) = (words.next().unwrap(), words.next().unwrap());
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let parameter = |name: &str| {
        let mut all = query.split('&').filter_map(|pair| pair.split_once('='));
        all.find_map(|(key, value)| (key == name).then_some(value))
            .unwrap_or_default()
    };

    let fault = state.lock().unwrap().faults.pop_front();
    match fault {
        Some(Fault::CutBefore) => return Ok(()),
        Some(Fault::Wait(time)) => thread::sleep(time),
        _ => {}
    }
    let mut state = state.lock().unwrap();
    let now = Timestamp::now() + state.ahead;
    let signed = parameter("X-Amz-Date");
    let is_now = jiff::civil::DateTime::strptime("%Y%m%dT%H%M%SZ", signed)
        .and_then(|time| TimeZone::UTC.to_timestamp(time))
        .is_ok_and(|time| now.duration_since(time).abs().as_mins() < 15);
    let mut object = path.trim_start_matches('/').splitn(2, '/');
    let (bucket, name) = (object.next().unwrap(), object.next().unwrap_or_default());

    let (status, answer): (u16, Vec<u8>) = if let Some(Fault::Answer(status, code)) = fault {
        (status, error(code))
    } else if !parameter("X-Amz-Credential").starts_with("mind%2F") {
        (403, error("InvalidAccessKeyId"))
    } else if !is_now {
        (403, error("AccessDenied"))
    } else if bucket != "mind" {
        (404, error("NoSuchBucket"))
    } else if method == "PUT" {
        let is_there = state.objects.contains_key(name);
        match is_there && !state.writes_over && header("if-none-match") == Some("*") {
            true => (412, error("PreconditionFailed")),
            false => {
                state.objects.insert(name.to_owned(), body);
                (200, Vec::new())
            }
        }
    } else {
        match state.objects.get(name) {
            Some(bytes) => (200, bytes.clone()),
            None => (404, error("NoSuchKey")),
        }
    };
    drop(state);

    let date = now.strftime("%a, %d %b %Y %H:%M:%S GMT");
    let mut bytes = format!(
        "HTTP/1.1 {status} Answer\r\nDate: {date}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        answer.len()
    )
    .into_bytes();
    bytes.extend(answer);
    let end = match fault {
        // An upload has no body in its answer, thus the cut is in the headers.
        Some(Fault::CutAfter) if method == "PUT" => 10,
        Some(Fault::CutAfter) => bytes.len() - 1,
        _ => bytes.len(),
    };
    stream.write_all(&bytes[..end])
}

/// The body of an error of S3.
fn error(code: &str) -> Vec<u8> {
    format!("<Error><Code>{code}</Code></Error>").into_bytes()
}
