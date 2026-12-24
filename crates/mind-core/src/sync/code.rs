//! What: This file is responsible for the setup code of sync. It makes a new code, and turns a code into
//! text and back.
//! Why: the code is all that a second device needs to start. It has the storage, its keys, the folder of the
//! log, and the key of the notes. Nobody can read the notes in the bucket without it.
//! How: the parts are JSON, with a check of 4 bytes from SHA-256 after them, in URL-safe Base64 after a
//! prefix with the version. A changed or cut code fails the check, thus the user sees "copy it again", not
//! a wrong key. The code never goes into a log: its `Debug` shows only the address and the bucket.

use std::fmt;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{Key, Storage, SyncError};

/// The start of each code, before its version.
const PREFIX: &str = "mind-sync-";

/// The version of the code that this Mind makes.
const VERSION: u32 = 1;

/// The bytes of the check at the end.
const CHECK: usize = 4;

/// The setup code of sync.
#[derive(Clone)]
pub struct SetupCode {
    pub(super) storage: Storage,
    /// The folder of the log in the bucket.
    pub(super) folder: String,
    /// The key of the notes.
    pub(super) key: Key,
}

/// The parts of a code, as JSON.
#[derive(Serialize, Deserialize)]
struct Parts {
    address: String,
    region: String,
    bucket: String,
    key_id: String,
    secret: String,
    folder: String,
    /// The key of the notes, in Base64.
    key: String,
}

impl SetupCode {
    /// A new code for `storage`, with a new key and a new folder. Two codes never share a log.
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            folder: Uuid::now_v7().simple().to_string(),
            key: Key::new(),
        }
    }

    /// The code in the text `text`. Spaces and line breaks in it do not count, because a password manager
    /// or an email can add them.
    pub fn parse(text: &str) -> Result<Self, SyncError> {
        let text: String = text.split_whitespace().collect();
        let rest = text.strip_prefix(PREFIX).ok_or(SyncError::BadCode)?;
        let (version, rest) = rest.split_once(':').ok_or(SyncError::BadCode)?;
        match version.parse::<u32>() {
            Ok(VERSION) => {}
            Ok(newer) if newer > VERSION => return Err(SyncError::NewerFormat),
            _ => return Err(SyncError::BadCode),
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(rest)
            .map_err(|_| SyncError::BadCode)?;
        let (json, check) = bytes
            .split_last_chunk::<CHECK>()
            .ok_or(SyncError::BadCode)?;
        if Sha256::digest(json)[..CHECK] != check[..] {
            return Err(SyncError::BadCode);
        }
        let parts: Parts = serde_json::from_slice(json).map_err(|_| SyncError::BadCode)?;
        let key = URL_SAFE_NO_PAD.decode(&parts.key).ok();
        let key = key.and_then(|key| key.try_into().ok());
        Ok(Self {
            storage: Storage {
                address: parts.address,
                region: parts.region,
                bucket: parts.bucket,
                key_id: parts.key_id,
                secret: parts.secret,
            },
            folder: parts.folder,
            key: Key::from_bytes(key.ok_or(SyncError::BadCode)?),
        })
    }

    /// The text of the code, on one line.
    pub fn text(&self) -> String {
        let storage = self.storage.clone();
        let parts = Parts {
            address: storage.address,
            region: storage.region,
            bucket: storage.bucket,
            key_id: storage.key_id,
            secret: storage.secret,
            folder: self.folder.clone(),
            key: URL_SAFE_NO_PAD.encode(self.key.bytes()),
        };
        let json = serde_json::to_vec(&parts).expect("the parts are strings");
        let check = &Sha256::digest(&json)[..CHECK];
        let bytes = [&json[..], check].concat();
        format!("{PREFIX}{VERSION}:{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    /// The storage of the log.
    pub fn storage(&self) -> &Storage {
        &self.storage
    }
}

/// The keys never go into a log.
impl fmt::Debug for SetupCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetupCode")
            .field("storage", &self.storage)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::SetupCode;
    use crate::sync::{Storage, SyncError};

    fn storage() -> Storage {
        Storage {
            address: "https://s3.eu-west-1.amazonaws.com".into(),
            region: "eu-west-1".into(),
            bucket: "my.notes".into(),
            key_id: "AKIAEXAMPLE".into(),
            secret: "secret/with+signs".into(),
        }
    }

    /// A code comes back with all its parts, also with spaces and line breaks in it. Each changed
    /// character and each cut is refused as a bad code, not taken as another key. The `Debug` of the code
    /// shows no key.
    #[test]
    fn a_code_comes_back_only_as_it_was_made() {
        let code = SetupCode::new(storage());
        let text = code.text();
        let back = SetupCode::parse(&text).unwrap();
        assert_eq!(back.storage.secret, "secret/with+signs");
        assert_eq!(back.storage.bucket, "my.notes");
        assert_eq!(back.folder, code.folder);
        assert_eq!(back.key.bytes(), code.key.bytes());
        let broken = format!("  {}\n{} ", &text[..40], &text[40..]);
        assert_eq!(SetupCode::parse(&broken).unwrap().text(), text);

        assert_ne!(SetupCode::new(storage()).folder, code.folder);
        assert_ne!(SetupCode::new(storage()).key.bytes(), code.key.bytes());
        let shown = format!("{code:?}");
        assert!(shown.contains("my.notes") && !shown.contains("AKIA") && !shown.contains("with"));

        let bad = |text: &str| matches!(SetupCode::parse(text), Err(SyncError::BadCode));
        for at in 0..text.len() {
            let mut changed = text.clone().into_bytes();
            changed[at] = if changed[at] == b'A' { b'B' } else { b'A' };
            assert!(bad(&String::from_utf8(changed).unwrap()), "character {at}");
        }
        for end in 0..text.len() {
            assert!(bad(&text[..end]), "end {end}");
        }
        assert!(bad(""));
        let newer = text.replacen("mind-sync-1:", "mind-sync-2:", 1);
        assert!(matches!(
            SetupCode::parse(&newer),
            Err(SyncError::NewerFormat)
        ));
    }
}
