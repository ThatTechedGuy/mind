//! What: This file is responsible for the encryption of the objects that the sync puts in the storage.
//! Why: only the devices of the user can read the notes. The storage must also not be able to change an
//! object, to swap two of them, or to take one out of the list unseen. It can hide the newest ones, because
//! nothing after them shows the gap. Thus a device must remember the last object that it saw.
//! How: XChaCha20-Poly1305 with one random key of 256 bits, which only the setup code has. Its nonce has 192
//! bits, thus a random one for each object is safe. A sealed object is a byte for the format, the nonce, and
//! the text with its tag. The tag also covers the name of the object and the fingerprint of the object before
//! it, which are not in the object. Thus an object opens only at its own place and after its own neighbour.

use std::fmt;

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Generate, Payload},
};
use sha2::{Digest, Sha256};

use super::SyncError;

/// The format of the sealed objects. A device stops at a format that it does not know.
const FORMAT: u8 = 1;

/// The bytes of a nonce.
const NONCE: usize = 24;

/// The key of the notes in the storage. Only the setup code has it.
#[derive(Clone)]
pub struct Key([u8; 32]);

/// The SHA-256 of a sealed object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fingerprint(pub(super) [u8; 32]);

impl Fingerprint {
    /// The fingerprint of the sealed object `sealed`.
    pub(super) fn of(sealed: &[u8]) -> Self {
        Self(Sha256::digest(sealed).into())
    }
}

impl Key {
    /// A new random key.
    #[expect(
        clippy::new_without_default,
        reason = "a key is random, thus no value is the default"
    )]
    pub fn new() -> Self {
        Self(chacha20poly1305::Key::generate().into())
    }

    /// The key with the bytes `bytes`, from a setup code.
    pub(super) fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The bytes of the key, for a setup code.
    pub(super) fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Seals `text` for the object `name`. `before` is the object before it in a list.
    pub(super) fn seal(&self, name: &str, before: Option<Fingerprint>, text: &[u8]) -> Vec<u8> {
        let nonce = XNonce::generate();
        let payload = Payload {
            msg: text,
            aad: &place(name, before),
        };
        let sealed = XChaCha20Poly1305::new(&self.0.into())
            .encrypt(&nonce, payload)
            .expect("the text is shorter than 256 GB");
        [&[FORMAT][..], &nonce, &sealed].concat()
    }

    /// The text of the object `sealed`, which must be exactly what `seal` made for this `name` and `before`.
    pub(super) fn open(
        &self,
        name: &str,
        before: Option<Fingerprint>,
        sealed: &[u8],
    ) -> Result<Vec<u8>, SyncError> {
        let (&format, rest) = sealed.split_first().ok_or(SyncError::Damaged)?;
        // The tag does not cover this byte, thus each other value is an error.
        match format {
            FORMAT => {}
            0 => return Err(SyncError::Damaged),
            _ => return Err(SyncError::NewerFormat),
        }
        let (nonce, text) = rest
            .split_first_chunk::<NONCE>()
            .ok_or(SyncError::Damaged)?;
        let payload = Payload {
            msg: text,
            aad: &place(name, before),
        };
        XChaCha20Poly1305::new(&self.0.into())
            .decrypt(&XNonce::from(*nonce), payload)
            .map_err(|_| SyncError::Damaged)
    }
}

/// The key never goes into a log.
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

/// The place of an object, for its tag. A name has no zero byte, thus two places never give the same bytes.
fn place(name: &str, before: Option<Fingerprint>) -> Vec<u8> {
    let before = before.as_ref().map_or(&[][..], |before| &before.0);
    [name.as_bytes(), &[0], before].concat()
}

#[cfg(test)]
mod tests {
    use super::{Fingerprint, Key};
    use crate::sync::SyncError;

    /// An object opens only as it was made: each changed byte, each cut, another place, another neighbour,
    /// and another key are refused. The text is not in the object.
    #[test]
    fn an_object_opens_only_as_it_was_made() {
        let key = Key::new();
        let text = b"Tea at 4";
        let first = Fingerprint::of(b"first");
        let sealed = key.seal("log/2", Some(first), text);
        assert_eq!(key.open("log/2", Some(first), &sealed).unwrap(), text);
        assert!(!sealed.windows(text.len()).any(|part| part == text));
        assert_ne!(sealed, key.seal("log/2", Some(first), text));

        let damaged = |name, before, sealed: &[u8]| {
            matches!(key.open(name, before, sealed), Err(SyncError::Damaged))
        };
        for at in 0..sealed.len() {
            let mut changed = sealed.clone();
            // It makes the format 0. A higher one is a newer Mind.
            changed[at] ^= 1;
            assert!(damaged("log/2", Some(first), &changed), "byte {at}");
        }
        for end in 0..sealed.len() {
            assert!(damaged("log/2", Some(first), &sealed[..end]), "end {end}");
        }
        assert!(damaged("log/3", Some(first), &sealed));
        assert!(damaged("log/2", Some(Fingerprint::of(b"other")), &sealed));
        assert!(damaged("log/2", None, &sealed));
        assert!(matches!(
            Key::new().open("log/2", Some(first), &sealed),
            Err(SyncError::Damaged)
        ));

        let mut newer = sealed;
        newer[0] += 1;
        assert!(matches!(
            key.open("log/2", Some(first), &newer),
            Err(SyncError::NewerFormat)
        ));
        assert_eq!(format!("{key:?}"), "Key(..)");
    }
}
