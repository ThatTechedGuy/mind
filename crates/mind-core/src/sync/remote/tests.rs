//! What: This file is responsible for testing the client of the storage.
//! Why: all the devices agree on the changes only when the storage takes one writer for each number. A
//! failure must not look like an empty storage, or a device would send all its notes again.
//! How: the tests use the server of the test program. With `MIND_TEST_S3`, the address of a real S3 server
//! with the bucket `mind`, the key `mind`, and the secret `mind-secret`, they use that server also.

use std::{env, thread, time::Duration};

use jiff::{SignedDuration, Timestamp};
use uuid::Uuid;

use super::{Made, Remote, Storage};
use crate::sync::{
    SyncError,
    error::LARGEST,
    test_server::{Fault, TestServer},
};

/// The storages to test, each with a name for the messages.
fn storages() -> Vec<Storage> {
    let here = TestServer::start().storage();
    let real = env::var("MIND_TEST_S3").ok().map(|address| Storage {
        address,
        ..here.clone()
    });
    [here].into_iter().chain(real).collect()
}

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
                        let (remote, name) = (remote.clone(), &name);
                        scope.spawn(move || {
                            loop {
                                match remote.make(name, &[writer; 1000]) {
                                    // S3 can ask for a second try when two writers meet.
                                    Err(SyncError::Busy(409)) => {}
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

/// The largest picture, and an empty object, come back as they went.
#[test]
fn large_and_empty_objects_come_back() {
    for storage in storages() {
        let remote = Remote::new(&storage).unwrap();
        let large: Vec<u8> = (0..20 * 1024 * 1024)
            .map(|n: u32| (n % 251) as u8)
            .collect();
        for bytes in [large, Vec::new()] {
            let name = new_name();
            assert_eq!(remote.make(&name, &bytes).unwrap(), Made::New);
            assert!(remote.get(&name).unwrap().unwrap() == bytes, "{storage:?}");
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
    for (status, code) in [(500, "InternalError"), (503, "SlowDown"), (429, "")] {
        let answer = get(Fault::Answer(status, code));
        assert!(matches!(answer, Err(SyncError::Busy(s)) if s == status));
    }
    let answer = get(Fault::Answer(403, "AccessDenied"));
    assert!(matches!(answer, Err(SyncError::NotAllowed)), "{answer:?}");
    let answer = get(Fault::Answer(301, "PermanentRedirect"));
    assert!(matches!(answer, Err(SyncError::WrongRegion)), "{answer:?}");
    let answer = get(Fault::Answer(400, "InvalidRequest"));
    assert!(
        matches!(&answer, Err(SyncError::Refused { status: 400, code }) if code == "InvalidRequest"),
        "{answer:?}"
    );
    let answer = get(Fault::Answer(404, "NotTheStorage"));
    assert!(
        matches!(answer, Err(SyncError::Refused { status: 404, .. })),
        "{answer:?}"
    );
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
        // All the first requests are on their way before an answer comes.
        server.fail([Fault::Wait(Duration::from_millis(200)); 8]);
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| assert_eq!(remote.make(&new_name(), b"x").unwrap(), Made::New));
            }
        });
        let off = remote.now().duration_since(Timestamp::now() + ahead);
        assert!(off.abs() < SignedDuration::from_secs(5), "{off:?}");
    }
}
