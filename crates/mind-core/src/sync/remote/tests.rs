//! What: This file is responsible for testing the client of the storage.
//! Why: all the devices agree on the changes only when the storage takes one writer for each number. A
//! failure must not look like an empty storage, or a device would send all its notes again.
//! How: the tests use the server of the test program, and with `MIND_TEST_S3` a real storage also, as
//! `test_server::storages` tells.

use std::{
    thread,
    time::{Duration, Instant},
};

use jiff::{SignedDuration, Timestamp};
use uuid::Uuid;

use super::{LARGE, LARGEST, Made, Remote, Storage};
use crate::sync::{
    SyncError,
    test_server::{Fault, TestServer, storages},
};

/// A name that no other run of the tests used.
fn new_name() -> String {
    format!("{}/log/1", Uuid::now_v7())
}

/// Two devices make the same object many times. Each time, one of them wins, and the object is the one of
/// the winner. An object that is not there is `None`.
#[test]
fn only_one_device_makes_an_object() {
    for storage in storages() {
        let remote = Remote::new(&storage).unwrap();
        for _ in 0..20 {
            let name = new_name();
            assert_eq!(remote.get(&name).unwrap(), None);
            let made = thread::scope(|scope| {
                let writers: Vec<_> = (0..8_u8)
                    .map(|writer| {
                        let (remote, name) = (&remote, &name);
                        scope.spawn(move || {
                            loop {
                                match remote.make(name, &[writer; 1000]) {
                                    // S3 can ask for a second try when two writers meet, and R2 allows one
                                    // write of a name in each second.
                                    Err(SyncError::Busy(409 | 429)) => {
                                        thread::sleep(Duration::from_millis(200));
                                    }
                                    made => return made.unwrap(),
                                }
                            }
                        })
                    })
                    .collect();
                let made = writers.into_iter().map(|writer| writer.join().unwrap());
                made.collect::<Vec<_>>()
            });
            let winners: Vec<_> = (0..8).filter(|&w| made[w] == Made::New).collect();
            assert_eq!(winners.len(), 1, "{storage:?}: {made:?}");
            let object = remote.get(&name).unwrap().unwrap();
            assert_eq!(object, [winners[0] as u8; 1000], "{storage:?}");
        }
    }
}

/// The largest object, and an empty one, come back as they went.
#[test]
fn large_and_empty_objects_come_back() {
    for storage in storages() {
        let remote = Remote::new(&storage).unwrap();
        let large: Vec<u8> = (0..LARGEST).map(|n| (n % 251) as u8).collect();
        for bytes in [large, Vec::new()] {
            let name = new_name();
            assert_eq!(remote.make(&name, &bytes).unwrap(), Made::New);
            assert!(remote.get(&name).unwrap().unwrap() == bytes, "{storage:?}");
            // A send after a stop: the storage refuses at once, and the client gets the answer.
            let again = Instant::now();
            assert_eq!(remote.make(&name, &bytes).unwrap(), Made::WasThere);
            assert!(again.elapsed() < Duration::from_secs(10), "{storage:?}");
        }
        let too_large = remote.make(&new_name(), &vec![0; LARGEST + 1]);
        assert!(matches!(too_large, Err(SyncError::TooLarge)));
    }
}

/// The user learns what to repair: the keys, the bucket, or the address.
#[test]
fn a_wrong_setup_tells_what_is_wrong() {
    for storage in storages() {
        let first = |change: &dyn Fn(&mut Storage)| {
            let mut storage = storage.clone();
            change(&mut storage);
            Remote::new(&storage)?.make_first(&new_name(), b"x")
        };
        first(&|_| {}).unwrap();
        let answer = first(&|storage| storage.key_id = "other".into());
        assert!(matches!(answer, Err(SyncError::WrongKeys)), "{answer:?}");
        // SeaweedFS makes a missing bucket at the first upload, thus this is a download.
        let bucket = format!("other-{}", Uuid::now_v7());
        let other = Storage {
            bucket,
            ..storage.clone()
        };
        let answer = Remote::new(&other).unwrap().get(&new_name());
        assert!(matches!(answer, Err(SyncError::NoBucket)), "{answer:?}");
        let answer = first(&|storage| storage.region = String::new());
        assert!(matches!(answer, Err(SyncError::WrongRegion)), "{answer:?}");
        for address in ["", "mind", "ftp://127.0.0.1", "http://example.com"] {
            let answer = first(&|storage| storage.address = address.into());
            assert!(matches!(answer, Err(SyncError::BadAddress)), "{address}");
        }
        // Nothing listens there.
        let answer = first(&|storage| storage.address = "http://127.0.0.1:1".into());
        assert!(answer.unwrap_err().passes());
        assert!(!format!("{storage:?}").contains("secret"));
    }
}

/// The test server does not check a signature, thus only a real server can refuse a wrong secret.
#[test]
fn a_real_server_refuses_a_wrong_secret() {
    for mut storage in storages().into_iter().skip(1) {
        storage.secret = "other".into();
        let answer = Remote::new(&storage).unwrap().get(&new_name());
        assert!(matches!(answer, Err(SyncError::WrongKeys)), "{answer:?}");
    }
}

/// Each failure of the server is an error, and never an object that is not there.
#[test]
fn a_failure_is_no_empty_storage() {
    let server = TestServer::start();
    let remote = Remote::new(&server.storage()).unwrap();
    let name = new_name();
    remote.make(&name, b"notes").unwrap();
    let get = |fault| {
        server.fail([fault]);
        remote.get(&name)
    };
    for fault in [Fault::CutBefore, Fault::CutAfter] {
        assert!(
            matches!(get(fault), Err(SyncError::Offline(_))),
            "{fault:?}"
        );
    }
    for (status, code) in [
        (500, "InternalError"),
        (503, "SlowDown"),
        (429, ""),
        (409, "ConditionalRequestConflict"),
        (400, "RequestTimeout"),
    ] {
        let answer = get(Fault::Answer(status, code));
        assert!(matches!(answer, Err(SyncError::Busy(s)) if s == status));
    }
    let answer = get(Fault::Answer(403, "AccessDenied"));
    assert!(matches!(answer, Err(SyncError::NotAllowed)), "{answer:?}");
    let region = "AuthorizationQueryParametersError</Code><Region>eu-west-1</Region><Code>";
    for (status, code) in [(301, "PermanentRedirect"), (400, region)] {
        let answer = get(Fault::Answer(status, code));
        assert!(matches!(answer, Err(SyncError::WrongRegion)), "{answer:?}");
    }
    // Cloudflare R2 answers 401 to a key id that it does not know, and checks the length of the id first.
    let length = "InvalidArgument</Code><Message>Credential access key has length 5, should be 32</Message><Code>";
    for (status, code) in [
        (403, "SignatureDoesNotMatch"),
        (400, "AuthorizationQueryParametersError"),
        (401, "Unauthorized"),
        (400, length),
    ] {
        let answer = get(Fault::Answer(status, code));
        assert!(matches!(answer, Err(SyncError::WrongKeys)), "{answer:?}");
    }
    for code in ["InvalidRequest", "InvalidArgument"] {
        let answer = get(Fault::Answer(400, code));
        assert!(
            matches!(&answer, Err(SyncError::Refused { status: 400, code: c }) if c == code),
            "{answer:?}"
        );
    }
    let answer = get(Fault::Answer(404, "NotTheStorage"));
    assert!(
        matches!(answer, Err(SyncError::Refused { status: 404, .. })),
        "{answer:?}"
    );
    // A cut in the answer for an object that is not there is no answer.
    server.fail([Fault::CutAfter]);
    let answer = remote.get(&new_name());
    assert!(matches!(answer, Err(SyncError::Offline(_))), "{answer:?}");
    let slow = get(Fault::Wait(Duration::from_millis(200)));
    assert_eq!(slow.unwrap().unwrap(), b"notes");

    // The upload arrives, but its answer does not. The object tells who made it.
    let name = new_name();
    server.fail([Fault::CutAfter]);
    let answer = remote.make(&name, b"mine");
    assert!(matches!(answer, Err(SyncError::Offline(_))), "{answer:?}");
    assert_eq!(remote.make(&name, b"mine").unwrap(), Made::WasThere);
    assert_eq!(remote.get(&name).unwrap().unwrap(), b"mine");
}

/// Mind does not use a storage that writes over an object, or that does not know the condition.
#[test]
fn a_storage_must_refuse_a_second_write() {
    let server = TestServer::start();
    let remote = Remote::new(&server.storage()).unwrap();
    server.fail([Fault::Answer(501, "NotImplemented")]);
    let answer = remote.make_first(&new_name(), b"x");
    assert!(matches!(answer, Err(SyncError::NoCreateOnly)), "{answer:?}");
    server.write_over();
    let answer = remote.make_first(&new_name(), b"x");
    assert!(matches!(answer, Err(SyncError::NoCreateOnly)), "{answer:?}");
}

/// The clock of the device is a day late, or a day early. The first request of each thread already works, and
/// `now` is the time of the storage.
#[test]
fn a_wrong_clock_does_not_stop_the_sync() {
    for hours in [24, -24] {
        let server = TestServer::start();
        let ahead = SignedDuration::from_hours(hours);
        server.set_ahead(ahead);
        let remote = Remote::new(&server.storage()).unwrap();
        // All the first requests are on their way before an answer comes. The large ones are refused before the
        // storage reads them.
        server.fail([Fault::Wait(Duration::from_millis(200)); 8]);
        thread::scope(|scope| {
            for size in [1, 100 * LARGE].repeat(4) {
                let remote = &remote;
                scope.spawn(move || {
                    let made = remote.make(&new_name(), &vec![0; size]);
                    assert_eq!(made.unwrap(), Made::New);
                });
            }
        });
        let off = remote.now().duration_since(Timestamp::now() + ahead);
        assert!(off.abs() < SignedDuration::from_secs(5), "{off:?}");
    }
}

/// One thread corrects the clock while the answer to another one is on its way. That answer comes from a proxy and
/// has no time. The clock stays correct.
#[test]
fn an_answer_with_no_time_keeps_the_clock() {
    let server = TestServer::start();
    let ahead = SignedDuration::from_hours(24);
    server.set_ahead(ahead);
    let remote = Remote::new(&server.storage()).unwrap();
    server.fail([Fault::Answer(502, "")]);
    let action = remote.bucket.get_object(Some(&remote.credentials), "x");
    let answer = remote.send(&action, |url| {
        let answer = remote.agent.get(url).call();
        assert_eq!(remote.get(&new_name()).unwrap(), None);
        answer
    });
    assert_eq!(answer.unwrap().status().as_u16(), 502);
    let off = remote.now().duration_since(Timestamp::now() + ahead);
    assert!(off.abs() < SignedDuration::from_secs(5), "{off:?}");
}

/// The user took a right away from the key. A large upload tells it, and does not look like a lost connection.
/// The storage closes the connection after the refusal, as S3 does, or keeps it open, as a proxy can do. A large
/// upload of an object that is there ends at once also.
#[test]
fn a_refused_large_upload_tells_why() {
    for keeps_open in [false, true] {
        let server = TestServer::start();
        if keeps_open {
            server.keep_open();
        }
        // A new client each time, thus each upload has a new connection.
        let remote = || Remote::new(&server.storage()).unwrap();
        // On a slow line, the refusal takes more than a second.
        server.fail([Fault::SlowAnswer(
            Duration::from_millis(1500),
            403,
            "AccessDenied",
        )]);
        let start = Instant::now();
        let answer = remote().make(&new_name(), &vec![0; 20 * 1024 * 1024]);
        assert!(matches!(answer, Err(SyncError::NotAllowed)), "{answer:?}");
        assert!(start.elapsed() < Duration::from_secs(5), "{keeps_open}");

        let (name, bytes) = (new_name(), vec![0; 4 * 1024 * 1024]);
        assert_eq!(remote().make(&name, &bytes).unwrap(), Made::New);
        let start = Instant::now();
        assert_eq!(remote().make(&name, &bytes).unwrap(), Made::WasThere);
        assert!(start.elapsed() < Duration::from_secs(5), "{keeps_open}");
    }
}

/// A new connection to S3 takes some round trips. Requests one after the other use the same one, also after an
/// object that is there and after one that is not.
#[test]
fn requests_share_a_connection() {
    let server = TestServer::start();
    let remote = Remote::new(&server.storage()).unwrap();
    let name = new_name();
    for _ in 0..5 {
        remote.make(&name, b"x").unwrap();
        remote.get(&name).unwrap().unwrap();
        assert_eq!(remote.get(&new_name()).unwrap(), None);
    }
    assert_eq!(server.connections(), 1);
}
