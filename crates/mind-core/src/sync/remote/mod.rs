//! What: This file is responsible for the requests to the storage of the sync, such as a bucket of Amazon S3 or
//! Cloudflare R2. It also tells each refusal of the storage as an error that the user can repair.
//! Why: the sync needs only two requests: make an object that is not there, and get an object. All the
//! devices agree on the order of the changes, because the storage lets only one of them make an object.
//! How: `rusty-s3` signs a request, and `ureq` sends it and waits. The sync has its own threads, thus no async
//! runtime is necessary. `If-None-Match: *` makes the storage refuse a second write. Many threads can use one
//! `Remote` at the same time, and share its connections.
//!
//! The storage refuses a request that a wrong clock signed. Thus `Remote` takes the time from the answers of
//! the storage, and signs again.

mod storage;
#[cfg(test)]
mod tests;

use std::{
    io::Read as _,
    sync::atomic::{AtomicI64, Ordering},
    time::Duration,
};

use jiff::{SignedDuration, Timestamp, fmt::rfc2822};
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use ureq::{Agent, Body, http::Response};

use super::SyncError;
pub use storage::Storage;

/// The largest object of the sync, in bytes. An entry with more rows is split, and a picture goes in parts.
pub(super) const LARGEST: usize = 64 * 1024 * 1024;

/// The largest number of requests that the sync sends at the same time. The client keeps a connection open
/// for each of them.
pub(super) const PARALLEL: usize = 8;

/// The time in which a signed request must start.
const SIGNED_FOR: Duration = Duration::from_secs(15 * 60);

/// The wait for a connection, and the longest wait with no byte. A large file on a slow line has no limit for
/// the whole request.
const CONNECT: Duration = Duration::from_secs(10);
const SILENCE: Duration = Duration::from_secs(30);

/// An upload of more bytes than this first asks the storage, or else a refusal gets lost: the storage closes
/// the connection while the bytes are on their way.
const LARGE: usize = 64 * 1024;

/// `SILENCE` after a large upload. The system takes the last bytes long before a slow line sent them.
const SILENCE_AFTER_LARGE: Duration = Duration::from_secs(120);

/// The difference of the clocks, in seconds, that starts a second try. S3 allows more than this.
const CLOCKS_DIFFER: i64 = 60;

/// The answer to `Remote::make`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Made {
    /// The object is in the storage now.
    New,
    /// The storage has an object with this name, and it did not change.
    WasThere,
}

/// The client of the storage.
pub(super) struct Remote {
    agent: Agent,
    bucket: Bucket,
    credentials: Credentials,
    /// The time of the storage less the time of this device, in seconds.
    ahead: AtomicI64,
}

impl Remote {
    /// Makes a client. It sends nothing.
    pub(super) fn new(storage: &Storage) -> Result<Self, SyncError> {
        // S3 answers to an empty region as to a wrong key.
        if storage.region.is_empty() {
            return Err(SyncError::WrongRegion);
        }
        let address = storage.address.parse();
        let address = address.map_err(|_| SyncError::BadAddress)?;
        // The name of the bucket is in the path, thus a bucket with a dot in its name works with TLS.
        let (bucket, region) = (storage.bucket.clone(), storage.region.clone());
        let bucket = Bucket::new(address, UrlStyle::Path, bucket, region)
            .map_err(|_| SyncError::BadAddress)?;
        // A server on this device needs no TLS, such as the one of the tests.
        let url = bucket.base_url();
        let is_here = matches!(url.host_str(), Some("127.0.0.1" | "localhost"));
        if url.scheme() != "https" && !is_here {
            return Err(SyncError::BadAddress);
        }
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            // A bucket of another region answers with a redirect, which needs another signature.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(CONNECT))
            .timeout_per_read(Some(SILENCE))
            .timeout_per_write(Some(SILENCE))
            // `ureq` keeps 3 connections for each host, which is fewer than the requests of the sync.
            .max_idle_connections(PARALLEL)
            .max_idle_connections_per_host(PARALLEL)
            .build()
            .new_agent();
        Ok(Self {
            agent,
            bucket,
            credentials: Credentials::new(&storage.key_id, &storage.secret),
            ahead: AtomicI64::default(),
        })
    }

    /// The time of the storage. Before the first answer, it is the time of this device.
    pub(super) fn now(&self) -> Timestamp {
        Timestamp::now() + SignedDuration::from_secs(self.ahead.load(Ordering::Relaxed))
    }

    /// Makes the object `name`, and never changes one that is there. After an error that
    /// `passes`, the object can be there or not: get it to know.
    pub(super) fn make(&self, name: &str, bytes: &[u8]) -> Result<Made, SyncError> {
        if bytes.len() > LARGEST {
            return Err(SyncError::TooLarge);
        }
        let mut action = self.bucket.put_object(Some(&self.credentials), name);
        action.headers_mut().insert("if-none-match", "*");
        let mut answer = self.send(&action, |url| {
            let request = self.agent.put(url).header("if-none-match", "*");
            if bytes.len() <= LARGE {
                return request.send(bytes);
            }
            // The storage answers before the bytes go. A refusal then comes at once, whether the storage closes
            // the connection, as S3 does, or keeps it open.
            let request = request.header("expect", "100-continue").config();
            let request = request
                .timeout_await_100(Some(CONNECT))
                .timeout_per_read(Some(SILENCE_AFTER_LARGE));
            request.build().send(bytes)
        })?;
        if answer.status().is_success() {
            return Ok(Made::New);
        }
        match refusal(&mut answer) {
            SyncError::Refused { status: 412, .. } => Ok(Made::WasThere),
            error => Err(error),
        }
    }

    /// The bytes of the object `name`, or `None` when the storage does not have it.
    pub(super) fn get(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let action = self.bucket.get_object(Some(&self.credentials), name);
        let mut answer = self.send(&action, |url| self.agent.get(url).call())?;
        if answer.status().as_u16() != 200 {
            return match refusal(&mut answer) {
                // Another web server at a wrong address also answers 404, but not with this code.
                SyncError::Refused { code, .. } if code == "NoSuchKey" => Ok(None),
                error => Err(error),
            };
        }
        // The whole length at once: a vector that doubles as it fills keeps twice the bytes of a large object.
        let length = answer.body().content_length().unwrap_or(0) as usize;
        if length > LARGEST {
            return Err(SyncError::TooLarge);
        }
        let mut bytes = Vec::with_capacity(length);
        let body = answer.body_mut().with_config().limit(LARGEST as u64);
        match body
            .reader()
            .read_to_end(&mut bytes)
            .map_err(ureq::Error::from)
        {
            Ok(_) => Ok(Some(bytes)),
            Err(ureq::Error::BodyExceedsLimit(_)) => Err(SyncError::TooLarge),
            Err(error) => Err(SyncError::Offline(error.into())),
        }
    }

    /// Makes the object `name`, and checks that the storage refuses to make it a second time. Some storages
    /// take the second write and tell nothing.
    pub(super) fn make_first(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.make(name, bytes)?;
        match self.make(name, bytes)? {
            Made::WasThere => Ok(()),
            Made::New => Err(SyncError::NoCreateOnly),
        }
    }

    /// Signs and sends a request. When the storage refuses it and has another time, it signs one more time.
    fn send<'a>(
        &self,
        action: &impl S3Action<'a>,
        request: impl Fn(&str) -> Result<Response<Body>, ureq::Error>,
    ) -> Result<Response<Body>, SyncError> {
        let send = || -> Result<_, SyncError> {
            // The clock of this request. Another thread can correct it before the answer comes.
            let before = self.ahead.load(Ordering::Relaxed);
            let now = Timestamp::now() + SignedDuration::from_secs(before);
            let url = action.sign_with_time(SIGNED_FOR, &now);
            let answer = request(url.as_str()).map_err(|e| SyncError::Offline(e.into()))?;
            // An answer of a proxy can have no time.
            let Some(time) = time_of(&answer) else {
                return Ok((answer, false));
            };
            let ahead = time.duration_since(Timestamp::now()).as_secs();
            self.ahead.store(ahead, Ordering::Relaxed);
            Ok((answer, (ahead - before).abs() > CLOCKS_DIFFER))
        };
        match send()? {
            (answer, true) if answer.status().as_u16() == 403 => Ok(send()?.0),
            (answer, _) => Ok(answer),
        }
    }
}

/// The time at which the storage sent `answer`.
fn time_of(answer: &Response<Body>) -> Option<Timestamp> {
    let date = answer.headers().get("date")?.to_str().ok()?;
    rfc2822::DateTimeParser::new().parse_timestamp(date).ok()
}

/// The error of an answer that is no success. The body of S3 is a small XML text with a `Code`.
/// It reads the whole body, or else the next request needs a new connection.
fn refusal(answer: &mut Response<Body>) -> SyncError {
    let status = answer.status().as_u16();
    // An answer with no body still has its status. A cut in the body is a lost connection.
    let text = match answer.body_mut().read_to_string() {
        Ok(text) => text,
        Err(error) => return SyncError::Offline(error.into()),
    };
    let code = text
        .split_once("<Code>")
        .and_then(|(_, rest)| rest.split_once("</Code>"))
        .map_or("", |(code, _)| code);
    match (status, code) {
        (_, "NoSuchBucket") => SyncError::NoBucket,
        (_, "InvalidAccessKeyId" | "SignatureDoesNotMatch") => SyncError::WrongKeys,
        // Cloudflare R2 answers so to a key id that it does not know.
        (401, _) => SyncError::WrongKeys,
        // S3 signs for a region, and tells about a wrong one in different ways.
        (301 | 307, _) => SyncError::WrongRegion,
        // The same code comes for an id that is no id, such as the secret in its place. Only the error of the
        // region names the correct region.
        (400, "AuthorizationQueryParametersError") => match text.contains("<Region>") {
            true => SyncError::WrongRegion,
            false => SyncError::WrongKeys,
        },
        // R2 checks the length of the id first: "Credential access key has length 40, should be 32".
        (400, "InvalidArgument") if text.contains("Credential access key") => SyncError::WrongKeys,
        // The upload stopped for too long.
        (400, "RequestTimeout") => SyncError::Busy(status),
        (403, _) => SyncError::NotAllowed,
        // The storage does not know `If-None-Match`.
        (501, _) => SyncError::NoCreateOnly,
        // 409: another device writes the same object at this moment.
        (408 | 409 | 429 | 500.., _) => SyncError::Busy(status),
        _ => SyncError::Refused {
            status,
            code: code.to_owned(),
        },
    }
}
