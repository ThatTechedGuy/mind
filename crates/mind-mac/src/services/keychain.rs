//! What: This file is responsible for the secrets of the app in the Keychain of macOS: the setup code of
//! sync. It also asks for Touch ID or the password of the Mac before the code shows.
//! Why: the setup code opens all the notes in the bucket. It must stay out of the database and the logs, and
//! another person at an open Mac must not read it in Settings.
//! How: `Secrets` is the API. The app uses the Keychain, and the tests use `MemorySecrets`, because a test
//! must not write to the Keychain of the user. Each call waits, thus the app calls it on a background
//! thread. The item is a generic password with the service "Mind sync" and the path of the database as its
//! account, thus two copies of Mind with their own folders keep their own codes. The Keychain lets each
//! build of Mind read the item with no question while the same certificate signs Mind.

use std::{io, sync::Mutex};

/// The store of the setup code, and the check of the owner of the Mac.
pub trait Secrets: Send + Sync {
    /// The setup code, or `None` when the store has none.
    fn code(&self) -> io::Result<Option<String>>;
    /// Keeps `code` in place of the code that is there.
    fn save_code(&self, code: &str) -> io::Result<()>;
    /// Removes the code. A store with no code is no error.
    fn remove_code(&self) -> io::Result<()>;
    /// Asks for Touch ID or the password of the Mac, with `reason`. Returns whether the owner confirmed.
    fn confirm_owner(&self, reason: &str) -> io::Result<bool>;
}

/// The secrets in memory, for the tests.
#[derive(Debug, Default)]
pub struct MemorySecrets {
    /// The setup code.
    pub code: Mutex<Option<String>>,
    /// Whether the owner says no to Touch ID.
    pub refuse_owner: Mutex<bool>,
}

impl Secrets for MemorySecrets {
    fn code(&self) -> io::Result<Option<String>> {
        Ok(self.code.lock().unwrap().clone())
    }

    fn save_code(&self, code: &str) -> io::Result<()> {
        *self.code.lock().unwrap() = Some(code.to_owned());
        Ok(())
    }

    fn remove_code(&self) -> io::Result<()> {
        *self.code.lock().unwrap() = None;
        Ok(())
    }

    fn confirm_owner(&self, _: &str) -> io::Result<bool> {
        Ok(!*self.refuse_owner.lock().unwrap())
    }
}

#[cfg(target_os = "macos")]
pub use mac::Keychain;

#[cfg(target_os = "macos")]
mod mac {
    use std::{io, path::PathBuf, sync::mpsc};

    use robius_authentication::{
        AndroidText, BiometricStrength, Context, Error as AuthError, PolicyBuilder, Text,
        WindowsText,
    };
    use security_framework::{
        os::macos::{keychain::SecKeychain, passwords::find_generic_password},
        passwords::{
            PasswordOptions, delete_generic_password, generic_password, set_generic_password,
        },
    };

    use super::Secrets;

    /// The service of the items of Mind.
    const SERVICE: &str = "Mind sync";

    /// `errSecItemNotFound`: the Keychain has no such item.
    const NOT_FOUND: i32 = -25300;

    /// The Keychain of the user, or the keychain file `file`.
    #[derive(Debug)]
    pub struct Keychain {
        /// The path of the database of the notes.
        account: String,
        /// A keychain file in place of the Keychain of the user, for a trial with temporary folders.
        file: Option<PathBuf>,
    }

    impl Keychain {
        /// The Keychain item of the database at `account`. With `file`, the item is in that unlocked
        /// keychain file in place of the Keychain of the user.
        pub fn new(account: String, file: Option<PathBuf>) -> Self {
            Self { account, file }
        }

        /// The keychain file, when there is one.
        fn file(&self) -> io::Result<Option<SecKeychain>> {
            let file = self.file.as_ref().map(SecKeychain::open).transpose();
            file.map_err(io::Error::other)
        }
    }

    impl Secrets for Keychain {
        fn code(&self) -> io::Result<Option<String>> {
            let found = match self.file()? {
                Some(file) => find_generic_password(Some(&[file]), SERVICE, &self.account)
                    .map(|(code, _)| code.to_owned()),
                None => generic_password(PasswordOptions::new_generic_password(
                    SERVICE,
                    &self.account,
                )),
            };
            match found {
                Ok(code) => String::from_utf8(code).map(Some).map_err(io::Error::other),
                Err(error) if error.code() == NOT_FOUND => Ok(None),
                Err(error) => Err(io::Error::other(error)),
            }
        }

        fn save_code(&self, code: &str) -> io::Result<()> {
            let saved = match self.file()? {
                Some(file) => file.set_generic_password(SERVICE, &self.account, code.as_bytes()),
                None => set_generic_password(SERVICE, &self.account, code.as_bytes()),
            };
            saved.map_err(io::Error::other)
        }

        fn remove_code(&self) -> io::Result<()> {
            let removed = match self.file()? {
                Some(file) => find_generic_password(Some(&[file]), SERVICE, &self.account)
                    .map(|(_, item)| item.delete()),
                None => delete_generic_password(SERVICE, &self.account),
            };
            match removed {
                Err(error) if error.code() == NOT_FOUND => Ok(()),
                removed => removed.map_err(io::Error::other),
            }
        }

        fn confirm_owner(&self, reason: &str) -> io::Result<bool> {
            let text = Text {
                android: AndroidText {
                    title: "",
                    subtitle: None,
                    description: None,
                },
                // macOS shows "Mind is trying to <reason>."
                apple: reason,
                windows: WindowsText::new("", "").expect("an empty text is short"),
            };
            // Touch ID, or the password of the Mac when it has no Touch ID.
            let policy = PolicyBuilder::new()
                .biometrics(Some(BiometricStrength::Strong))
                .password(true)
                .build()
                .expect("macOS has this policy");
            let (answer, answered) = mpsc::channel();
            Context::new(())
                .authenticate(text, &policy, move |result| _ = answer.send(result))
                .map_err(|error| io::Error::other(format!("{error:?}")))?;
            match answered.recv().map_err(io::Error::other)? {
                Ok(()) => Ok(true),
                Err(
                    AuthError::UserCanceled
                    | AuthError::AppCanceled
                    | AuthError::SystemCanceled
                    | AuthError::Authentication,
                ) => Ok(false),
                Err(error) => Err(io::Error::other(format!(
                    "macOS could not check that you own this Mac ({error:?})"
                ))),
            }
        }
    }
}
