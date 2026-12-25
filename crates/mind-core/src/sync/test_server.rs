//! What: This file is responsible for a small S3 server in the test program. It keeps its objects in memory.
//! Why: CI has no Docker. The tests also need failures at an exact step, such as a connection that stops
//! after the upload, which a real server does not make on request.
//! The tests of the apps get it with the feature `test-server`.
//! How: a thread takes the connections, and each connection gets its own thread. The server knows PUT
//! with `If-None-Match` and GET. It refuses an object that it has before it reads the bytes, as S3 does, and
//! it counts the requests at one time. It checks the id of the key and the time, but not the signature: the
//! same tests against SeaweedFS check that.
//! `storages` adds a real storage to the tests when the environment names one.

use std::{
    collections::{HashMap, VecDeque},
    io::{self, BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use jiff::{SignedDuration, Timestamp, civil::DateTime, tz::TimeZone};

use super::remote::Storage;

/// The storages that the tests of the sync use: a new server of the test program, and a real storage when
/// `MIND_TEST_S3` has its address. `MIND_TEST_S3_REGION`, `MIND_TEST_S3_BUCKET`, `MIND_TEST_S3_KEY_ID`, and
/// `MIND_TEST_S3_SECRET` give the rest. Each one that is not there is the one of the test server. The keys stay
/// out of the messages of the tests, because the `Debug` of a storage does not show them.
#[cfg(test)]
pub(crate) fn storages() -> Vec<Storage> {
    let here = TestServer::start().storage();
    let var = |name: &str, here: &str| std::env::var(name).unwrap_or_else(|_| here.to_owned());
    let real = std::env::var("MIND_TEST_S3").ok().map(|address| Storage {
        address,
        region: var("MIND_TEST_S3_REGION", &here.region),
        bucket: var("MIND_TEST_S3_BUCKET", &here.bucket),
        key_id: var("MIND_TEST_S3_KEY_ID", &here.key_id),
        secret: var("MIND_TEST_S3_SECRET", &here.secret),
    });
    [here].into_iter().chain(real).collect()
}

/// What goes wrong in the next request.
#[derive(Debug, Clone, Copy)]
pub enum Fault {
    /// The server answers with this status and this error, and does nothing.
    Answer(u16, &'static str),
    /// As `Answer`, after this time.
    SlowAnswer(Duration, u16, &'static str),
    /// The connection stops before the server does the request.
    CutBefore,
    /// The server does the request, and the connection stops in the answer.
    CutAfter,
    /// The server waits before it does the request.
    Wait(Duration),
    /// The connection stops after this number of bytes of the upload, or of the answer.
    CutInside(usize),
}

#[derive(Default)]
struct State {
    objects: HashMap<String, Vec<u8>>,
    faults: VecDeque<Fault>,
    /// The time of the server less the time of this device.
    ahead: SignedDuration,
    /// Takes each second write and tells nothing, as some storages do.
    writes_over: bool,
    /// Answers 403 for an object that is not there, as S3 does for a key that cannot list the bucket.
    cannot_list: bool,
    /// Keeps the connection open after it refuses a large upload, as a proxy in front of a storage can do.
    keeps_open: bool,
    connections: usize,
    /// The names of the objects that the server made, in their order.
    made: Vec<String>,
    /// The requests at this moment, and the most at one time.
    open: usize,
    most_open: usize,
}

/// A server with the bucket `mind`. It runs until the test program ends.
pub struct TestServer {
    port: u16,
    state: Arc<Mutex<State>>,
}

impl TestServer {
    /// Starts a server on a free port of this device.
    pub fn start() -> Self {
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

    /// The storage of the bucket `mind`, with the test key.
    pub fn storage(&self) -> Storage {
        Storage {
            address: format!("http://127.0.0.1:{}", self.port),
            region: "us-east-1".into(),
            bucket: "mind".into(),
            key_id: "mind".into(),
            secret: "mind-secret".into(),
        }
    }

    /// The next requests go wrong like this, one after the other.
    pub fn fail(&self, faults: impl IntoIterator<Item = Fault>) {
        self.state.lock().unwrap().faults.extend(faults);
    }

    /// Gives the server a clock that is `ahead` of this device.
    pub fn set_ahead(&self, ahead: SignedDuration) {
        self.state.lock().unwrap().ahead = ahead;
    }

    /// Takes each second write and tells nothing, as some storages do.
    pub fn write_over(&self) {
        self.state.lock().unwrap().writes_over = true;
    }

    /// Removes the faults that no request took yet, and returns their number.
    pub fn take_faults(&self) -> usize {
        let mut state = self.state.lock().unwrap();
        std::mem::take(&mut state.faults).len()
    }

    /// Answers 403 for an object that is not there, as S3 does for a key that cannot list the bucket.
    pub fn forbid_listing(&self) {
        self.state.lock().unwrap().cannot_list = true;
    }

    /// Keeps the connection open after it refuses a large upload, and waits for the next request.
    pub fn keep_open(&self) {
        self.state.lock().unwrap().keeps_open = true;
    }

    /// The number of connections that the clients opened.
    pub fn connections(&self) -> usize {
        self.state.lock().unwrap().connections
    }

    /// The names of the objects that the server made, in their order.
    pub fn made(&self) -> Vec<String> {
        self.state.lock().unwrap().made.clone()
    }

    /// The most requests at one time since the last call.
    pub fn most_open(&self) -> usize {
        let mut state = self.state.lock().unwrap();
        let open = state.open;
        std::mem::replace(&mut state.most_open, open)
    }

    /// The bytes of each object, by name.
    pub fn objects(&self) -> HashMap<String, Vec<u8>> {
        self.state.lock().unwrap().objects.clone()
    }

    /// Puts `bytes` in the place of the object `name`, or removes it, as a storage that a person changed.
    pub fn set_object(&self, name: &str, bytes: Option<Vec<u8>>) {
        let objects = &mut self.state.lock().unwrap().objects;
        match bytes {
            Some(bytes) => objects.insert(name.to_owned(), bytes),
            None => objects.remove(name),
        };
    }
}

/// Answers the requests of one connection, one after the other, until the client or a fault closes it.
fn serve(stream: &TcpStream, state: &Mutex<State>) -> io::Result<()> {
    state.lock().unwrap().connections += 1;
    let mut reader = BufReader::new(stream);
    loop {
        // The request starts with its first byte, thus a connection that waits is no request.
        if reader.fill_buf()?.is_empty() {
            return Ok(());
        }
        {
            let mut state = state.lock().unwrap();
            state.open += 1;
            state.most_open = state.most_open.max(state.open);
        }
        let open = answer(&mut reader, stream, state);
        state.lock().unwrap().open -= 1;
        if !open? {
            return Ok(());
        }
    }
}

/// Reads one request and answers it. Returns whether the connection stays open.
fn answer(
    reader: &mut impl BufRead,
    mut stream: &TcpStream,
    state: &Mutex<State>,
) -> io::Result<bool> {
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
        return Ok(false);
    };
    let header = |name: &str| {
        let mut headers = lines[1..].iter().filter_map(|line| line.split_once(": "));
        headers.find_map(|(key, value)| key.eq_ignore_ascii_case(name).then_some(value))
    };
    let mut words = request.split(' ');
    let (method, target) = (words.next().unwrap(), words.next().unwrap());
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let parameter = |name: &str| {
        let mut all = query.split('&').filter_map(|pair| pair.split_once('='));
        all.find_map(|(key, value)| (key == name).then_some(value))
            .unwrap_or_default()
    };
    let mut object = path.trim_start_matches('/').splitn(2, '/');
    let (bucket, name) = (object.next().unwrap(), object.next().unwrap_or_default());

    let (fault, ahead) = {
        let mut state = state.lock().unwrap();
        (state.faults.pop_front(), state.ahead)
    };
    match fault {
        Some(Fault::CutBefore) => return Ok(false),
        Some(Fault::Wait(time) | Fault::SlowAnswer(time, ..)) => thread::sleep(time),
        _ => {}
    }
    let now = Timestamp::now() + ahead;
    let is_now = DateTime::strptime("%Y%m%dT%H%M%SZ", parameter("X-Amz-Date"))
        .and_then(|time| TimeZone::UTC.to_timestamp(time))
        .is_ok_and(|time| now.duration_since(time).abs().as_mins() < 15);
    let is_there = {
        let state = state.lock().unwrap();
        state.objects.contains_key(name) && !state.writes_over
    };
    let refusal =
        if let Some(Fault::Answer(status, code) | Fault::SlowAnswer(_, status, code)) = fault {
            Some((status, error(code)))
        } else if !parameter("X-Amz-Credential").starts_with("mind%2F") {
            Some((403, error("InvalidAccessKeyId")))
        } else if !is_now {
            Some((403, error("AccessDenied")))
        } else if bucket != "mind" {
            Some((404, error("NoSuchBucket")))
        } else if method == "PUT" && is_there && header("if-none-match") == Some("*") {
            // As S3, before the bytes come.
            Some((412, error("PreconditionFailed")))
        } else {
            None
        };

    let length = header("content-length").map_or(0, |length| length.parse().unwrap());
    // As S3, the server refuses a large upload before it reads it, and closes the connection.
    let unread = refusal.is_some() && length > 64 * 1024;
    let closes = unread && !state.lock().unwrap().keeps_open;
    let mut body = vec![0; if unread { 0 } else { length }];
    if !unread {
        if header("expect").is_some() {
            stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        if let Some(Fault::CutInside(bytes)) = fault
            && method == "PUT"
        {
            reader.read_exact(&mut body[..bytes.min(length)])?;
            return Ok(false);
        }
        reader.read_exact(&mut body)?;
    }

    let mut state = state.lock().unwrap();
    let (status, body): (u16, Vec<u8>) = if let Some(refusal) = refusal {
        refusal
    } else if method == "PUT" {
        // Another upload of the same name can end first.
        match state.objects.contains_key(name)
            && !state.writes_over
            && header("if-none-match") == Some("*")
        {
            true => (412, error("PreconditionFailed")),
            false => {
                state.objects.insert(name.to_owned(), body);
                state.made.push(name.to_owned());
                (200, Vec::new())
            }
        }
    } else {
        match state.objects.get(name) {
            Some(bytes) => (200, bytes.clone()),
            None if state.cannot_list => (403, error("AccessDenied")),
            None => (404, error("NoSuchKey")),
        }
    };
    drop(state);

    let date = now.strftime("%a, %d %b %Y %H:%M:%S GMT");
    // A proxy in front of the storage answers with no time.
    let date = match status {
        502 => String::new(),
        _ => format!("Date: {date}\r\n"),
    };
    let length = body.len();
    let head = format!("HTTP/1.1 {status} Answer\r\n{date}Content-Length: {length}\r\n\r\n");
    let bytes = [head.into_bytes(), body].concat();
    let end = match fault {
        // An upload has no body in its answer, thus the cut is in the headers.
        Some(Fault::CutAfter) if method == "PUT" => 10,
        Some(Fault::CutAfter) => bytes.len() - 1,
        Some(Fault::CutInside(cut)) => cut.min(bytes.len() - 1),
        _ => bytes.len(),
    };
    stream.write_all(&bytes[..end])?;
    Ok(end == bytes.len() && !closes)
}

/// The body of an error of S3.
fn error(code: &str) -> Vec<u8> {
    format!("<Error><Code>{code}</Code></Error>").into_bytes()
}
