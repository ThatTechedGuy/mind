//! What: This file is responsible for the check of the storage and of the setup code, before sync starts on a
//! device. On the first device, it also starts the log.
//! Why: a wrong code, wrong keys, no bucket, or a key with too few rights must give a clear message at once.
//! The notes and the marks of sync on the device must stay as they are until all of this is correct.
//! How: it gets an object that is never there. Real S3 answers 403, not 404, for such an object when the key
//! cannot list the bucket, and each round needs that answer to find the end of the log. Then it starts the log
//! or checks that the code opens it, with the same functions as `Syncer`. It reads only the storage, and
//! waits for the network, thus the service calls it on a thread of its own.

use super::{
    SetupCode, SyncError,
    log::{check as check_log, entry_name, start as start_log},
    remote::Remote,
};

/// Checks the storage and the log of `code`. With `first`, it starts the log when it is not there.
pub(super) fn check(code: &SetupCode, first: bool) -> Result<(), SyncError> {
    let remote = Remote::new(code.storage())?;
    // The log starts at entry 1, thus entry 0 is never there.
    remote.get(&entry_name(&code.folder, 0))?;
    match first {
        true => start_log(&remote, &code.key, &code.folder),
        false => check_log(&remote, &code.key, &code.folder),
    }
}

#[cfg(test)]
mod tests {
    use super::check;
    use crate::sync::{SetupCode, SyncError, test_server::TestServer};

    /// The first device starts the log, and a second device with the code finds it. Each wrong part of a setup
    /// gives its own error: another key, another folder, wrong keys, no bucket, a key that cannot list the
    /// bucket, and a storage that writes over an object.
    #[test]
    fn each_wrong_setup_tells_what_is_wrong() {
        let server = TestServer::start();
        let code = SetupCode::new(server.storage());
        let fails = |code: &SetupCode, first, wanted: fn(&SyncError) -> bool| {
            let error = check(code, first).unwrap_err();
            assert!(wanted(&error), "{error:?}");
        };
        fails(&code, false, |error| matches!(error, SyncError::NotStarted));
        check(&code, true).unwrap();
        check(&code, false).unwrap();
        // The log is there, thus the first device only checks it.
        check(&code, true).unwrap();

        let other_key = SetupCode {
            folder: code.folder.clone(),
            ..SetupCode::new(server.storage())
        };
        fails(&other_key, false, |error| {
            matches!(error, SyncError::Damaged)
        });
        fails(&other_key, true, |error| {
            matches!(error, SyncError::Damaged)
        });
        let mut wrong = code.clone();
        wrong.storage.key_id = "other".into();
        fails(&wrong, false, |error| matches!(error, SyncError::WrongKeys));
        let mut wrong = code.clone();
        wrong.storage.bucket = "other".into();
        fails(&wrong, true, |error| matches!(error, SyncError::NoBucket));
        let mut wrong = code.clone();
        wrong.storage.address = "http://example.com".into();
        fails(&wrong, true, |error| matches!(error, SyncError::BadAddress));

        server.forbid_listing();
        fails(&code, false, |error| matches!(error, SyncError::NotAllowed));
        let new = SetupCode::new(server.storage());
        fails(&new, true, |error| matches!(error, SyncError::NotAllowed));

        let server = TestServer::start();
        server.write_over();
        let new = SetupCode::new(server.storage());
        fails(&new, true, |error| matches!(error, SyncError::NoCreateOnly));
    }
}
