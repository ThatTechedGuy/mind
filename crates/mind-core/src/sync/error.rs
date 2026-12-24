//! What: This file is responsible for the errors of the sync.
//! Why: the user can repair some failures, such as a wrong key, and others pass, such as a lost connection.
//! The app must tell which one it is.
//! How: one variant for each failure with its own answer. `passes` tells whether a later try can work with no
//! change of the user.

/// A failure of the sync. The notes on the device stay as they are.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// There is no connection to the storage.
    #[error("Mind cannot reach the storage")]
    Offline(#[source] Box<dyn std::error::Error + Send + Sync>),

    /// The storage has a problem, or it asks for fewer requests.
    #[error("the storage is busy (answer {0})")]
    Busy(u16),

    /// The address is no web address, or it has no encryption.
    #[error("the address of the storage must start with https://")]
    BadAddress,

    /// The storage does not know the key, or the secret is not the one of the key.
    #[error("the storage does not accept the access key or its secret")]
    WrongKeys,

    /// The key is correct, but the user did not give it the rights.
    #[error("the access key must be able to list the bucket, and to read and write its objects")]
    NotAllowed,

    /// The storage has no bucket with this name.
    #[error("the storage has no bucket with this name")]
    NoBucket,

    /// The bucket is in another region.
    #[error("the bucket is in another region")]
    WrongRegion,

    /// The storage writes over an object that is there. Two devices could then lose a change.
    #[error("this storage cannot protect an object from a second write, so Mind cannot use it")]
    NoCreateOnly,

    /// The storage gave an answer that Mind does not know.
    #[error("the storage refused the request (answer {status} {code})")]
    Refused {
        /// The status of the HTTP answer.
        status: u16,
        /// The name of the error, such as "InvalidRequest". It can be empty.
        code: String,
    },

    /// An object has more bytes than the sync uses.
    #[error("an object of the sync is larger than {} MB", super::remote::LARGEST / (1024 * 1024))]
    TooLarge,

    /// An object is damaged, is at a wrong place, or was made with another setup code.
    #[error("the storage has data that this setup code cannot open")]
    Damaged,

    /// The text is not a setup code of Mind, or a part of it is missing or changed.
    #[error("this is not a complete setup code of Mind. Copy all of the code again")]
    BadCode,

    /// The storage has no notes of Mind at the place of the setup code.
    #[error("the storage has no notes of Mind at this place. Check the setup code")]
    NotStarted,

    /// Sync is off on this device, thus it does not know which notes changed.
    #[error("sync is off on this device")]
    Off,

    /// After the merge, a row of another device refers to a row that is not there. Mind writes nothing of the
    /// entry, keeps the changes of this device, and stops.
    #[error(
        "Mind cannot merge a change of another device with the changes on this device. It keeps both, and stops sync"
    )]
    Conflict,

    /// A newer version of Mind made the object.
    #[error("another device has a newer version of Mind. Update Mind on this device")]
    NewerFormat,

    /// The storage does not have the last entry that this device took, or has another one in its place: it
    /// was emptied, or put back to an older state. A send would then split the log in two.
    #[error(
        "the storage lost changes that this device got before: it was emptied or put back to an older state. Mind changed no notes. To go on, turn sync off and start it again on this Mac with a new code"
    )]
    Lost,

    /// The loop of the sync stopped, such as when the user turned sync off.
    #[error("sync stopped")]
    Stopped,
}

impl SyncError {
    /// Whether the same request can work later, with no change of the user.
    pub fn passes(&self) -> bool {
        matches!(self, Self::Offline(_) | Self::Busy(_) | Self::Stopped)
    }
}
