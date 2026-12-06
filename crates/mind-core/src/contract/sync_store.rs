//! The signatures of the sync store module: the encrypted objects of the bucket, and the setup
//! code (PRD Y1, Y2).
//!
//! The key type of `age` is not in the contract. The owner decides it.

use std::error::Error;
use std::fmt;
use std::future::Future;

/// The setup code: one text with the key and the bucket credentials (tech plan section 4).
///
/// The code is a secret. Thus its `Debug` text does not show it.
#[derive(Clone, PartialEq, Eq)]
pub struct SetupCode(String);

impl SetupCode {
    /// Makes a setup code from the text that the user pasted, or from the Keychain.
    pub fn new(secret_text: &str) -> Self {
        Self(secret_text.to_owned())
    }

    /// Returns the secret text, for the clipboard and for the Keychain. Do not write it to a log.
    pub fn as_secret_text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SetupCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SetupCode(secret)")
    }
}

/// The S3 bucket of the user and its credentials.
///
/// The secret access key is a secret. Thus the `Debug` text does not show it.
#[derive(Clone, PartialEq, Eq)]
pub struct SyncBucket {
    bucket_name: String,
    region: String,
    endpoint_url: Option<String>,
    access_key_id: String,
    secret_access_key: String,
}

impl SyncBucket {
    /// Makes the values of a bucket. `endpoint_url` is `None` for Amazon S3.
    pub fn new(
        bucket_name: &str,
        region: &str,
        endpoint_url: Option<&str>,
        access_key_id: &str,
        secret_access_key: &str,
    ) -> Self {
        Self {
            bucket_name: bucket_name.to_owned(),
            region: region.to_owned(),
            endpoint_url: endpoint_url.map(str::to_owned),
            access_key_id: access_key_id.to_owned(),
            secret_access_key: secret_access_key.to_owned(),
        }
    }

    /// Returns the name of the bucket.
    pub fn bucket_name(&self) -> &str {
        &self.bucket_name
    }

    /// Returns the region of the bucket.
    pub fn region(&self) -> &str {
        &self.region
    }

    /// Returns the address of an S3 service that is not Amazon S3.
    pub fn endpoint_url(&self) -> Option<&str> {
        self.endpoint_url.as_deref()
    }

    /// Returns the access key ID.
    pub fn access_key_id(&self) -> &str {
        &self.access_key_id
    }

    /// Returns the secret access key. Do not write it to a log.
    pub fn secret_access_key(&self) -> &str {
        &self.secret_access_key
    }
}

impl fmt::Debug for SyncBucket {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SyncBucket")
            .field("bucket_name", &self.bucket_name)
            .field("region", &self.region)
            .field("endpoint_url", &self.endpoint_url)
            .field("access_key_id", &self.access_key_id)
            .finish_non_exhaustive()
    }
}

/// The name of one object in the bucket. The name shows no file name of the vault.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SyncObjectName(String);

impl SyncObjectName {
    /// Makes an object name.
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// Returns the name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The error for a sync operation that failed.
#[derive(Debug)]
pub enum SyncError {
    /// The device has no connection to the bucket. Sync does the operation again later.
    Offline,
    /// The setup code is not a setup code of Mind.
    InvalidSetupCode,
    /// The key of the setup code cannot decrypt the object.
    WrongKey,
    /// The bucket has no object with this name.
    ObjectNotFound(SyncObjectName),
    /// The bucket, the vault, or `state.db` gave an error.
    Failed(Box<dyn Error + Send + Sync>),
}

impl fmt::Display for SyncError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline => formatter.write_str("the device has no connection to the bucket"),
            Self::InvalidSetupCode => formatter.write_str("the setup code is not correct"),
            Self::WrongKey => formatter.write_str("the key cannot decrypt the object"),
            Self::ObjectNotFound(name) => {
                write!(formatter, "the bucket has no object `{}`", name.as_str())
            }
            Self::Failed(_) => formatter.write_str("the sync operation failed"),
        }
    }
}

impl Error for SyncError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed(cause) => Some(cause.as_ref()),
            _ => None,
        }
    }
}

/// Makes and reads setup codes.
pub trait SetupCodes {
    /// Makes a new key and returns the setup code for the first device. Call it one time for
    /// each bucket.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot make a key.
    fn make_setup_code(&self, bucket: &SyncBucket) -> Result<SetupCode, SyncError>;

    /// Returns the bucket of a setup code.
    ///
    /// # Errors
    ///
    /// Returns [`SyncError::InvalidSetupCode`] if the text is not a setup code of Mind.
    fn read_bucket_of_setup_code(&self, setup_code: &SetupCode) -> Result<SyncBucket, SyncError>;
}

/// The result of a write operation that makes an object only if its name is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectNameClaim {
    /// The name was free. The bucket has the new object.
    Created,
    /// The bucket already had an object with this name. The bucket has no change.
    NameInUse,
}

/// Reads and writes the objects of the bucket. Only the sync log module calls it.
///
/// Each implementation must keep this behaviour:
/// - It encrypts each content with `age` on the device, before the upload. It decrypts each
///   content after the download.
/// - The bucket gets no file name and no plain text.
pub trait EncryptedObjectStore {
    /// Encrypts the content and writes it to a new object with a random name.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is offline or the bucket fails.
    fn put_object_with_random_name(
        &self,
        content: Vec<u8>,
    ) -> impl Future<Output = Result<SyncObjectName, SyncError>> + Send;

    /// Encrypts the content and writes it to `name`, only if the bucket has no such object.
    ///
    /// The sync log uses it for a log entry: two devices cannot make the same entry number.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is offline or the bucket fails.
    fn put_object_if_name_is_free(
        &self,
        name: &SyncObjectName,
        content: Vec<u8>,
    ) -> impl Future<Output = Result<ObjectNameClaim, SyncError>> + Send;

    /// Reads one object and decrypts its content.
    ///
    /// # Errors
    ///
    /// Returns an error if the bucket has no such object, if the key is wrong, if the device
    /// is offline, or if the bucket fails.
    fn get_object(
        &self,
        name: &SyncObjectName,
    ) -> impl Future<Output = Result<Vec<u8>, SyncError>> + Send;

    /// Returns the names that start with `name_prefix` and sort after `after_name`, in A–Z
    /// order.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is offline or the bucket fails.
    fn list_object_names(
        &self,
        name_prefix: &str,
        after_name: Option<&SyncObjectName>,
    ) -> impl Future<Output = Result<Vec<SyncObjectName>, SyncError>> + Send;

    /// Deletes one object, 30 days or more after its deletion entry in the log.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is offline or the bucket fails.
    fn delete_object(
        &self,
        name: &SyncObjectName,
    ) -> impl Future<Output = Result<(), SyncError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_text_shows_no_secret() {
        let setup_code = SetupCode::new("MIND-SECRET-KEY-123");
        assert_eq!(format!("{setup_code:?}"), "SetupCode(secret)");
        assert_eq!(setup_code.as_secret_text(), "MIND-SECRET-KEY-123");

        let bucket = SyncBucket::new("notes", "eu-west-1", None, "AKIA123", "SECRET-ACCESS-KEY");
        let debug_text = format!("{bucket:?}");
        assert!(debug_text.contains("notes"));
        assert!(!debug_text.contains("SECRET-ACCESS-KEY"));
        assert_eq!(bucket.secret_access_key(), "SECRET-ACCESS-KEY");
    }

    #[test]
    fn bucket_keeps_its_values() {
        let bucket = SyncBucket::new(
            "notes",
            "auto",
            Some("https://s3.example.com"),
            "key-id",
            "secret",
        );
        assert_eq!(bucket.bucket_name(), "notes");
        assert_eq!(bucket.region(), "auto");
        assert_eq!(bucket.endpoint_url(), Some("https://s3.example.com"));
        assert_eq!(bucket.access_key_id(), "key-id");
    }

    #[test]
    fn error_message_names_the_object() {
        let error = SyncError::ObjectNotFound(SyncObjectName::new("log/000042"));
        assert_eq!(error.to_string(), "the bucket has no object `log/000042`");
        assert!(error.source().is_none());
    }
}
