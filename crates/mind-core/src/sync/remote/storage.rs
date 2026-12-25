//! What: This file is responsible for the storage that the user picked: its address, region, bucket, and keys.
//! It makes the storage from the fields of a setup screen, for Amazon S3, Cloudflare R2, and other S3 storages.
//! Why: the Mac app and the iPhone app must make the same storage from the same fields. Each storage asks for
//! as few fields as possible, and the setup codes that exist must still open.
//! How: plain functions that trim the fields and fill in what the storage fixes. Amazon S3 has its address
//! from the region, and another storage must have an address. Cloudflare R2 has the region `auto`, and its address from the dashboard has the bucket at
//! its end. The `Debug` of a storage never shows a key.

use std::fmt;

/// The region of each bucket of Cloudflare R2.
const R2_REGION: &str = "auto";

/// The storage that the user picked.
#[derive(Clone)]
pub struct Storage {
    /// The web address, such as `https://s3.eu-west-1.amazonaws.com`.
    pub address: String,
    /// The region of the bucket, such as `eu-west-1`.
    pub region: String,
    /// The name of the bucket.
    pub bucket: String,
    /// The id of the access key.
    pub key_id: String,
    /// The secret of the access key.
    pub secret: String,
}

/// The keys never go into a log.
impl fmt::Debug for Storage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Storage")
            .field("address", &self.address)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .finish_non_exhaustive()
    }
}

impl Storage {
    /// Another S3 storage, from the fields of a setup screen, with no spaces at the ends. `None` when a field is
    /// empty.
    pub fn from_fields(
        address: &str,
        region: &str,
        bucket: &str,
        key_id: &str,
        secret: &str,
    ) -> Option<Self> {
        let [address, region, bucket, key_id, secret] =
            [address, region, bucket, key_id, secret].map(|field| field.trim().to_owned());
        if [&address, &region, &bucket, &key_id, &secret]
            .iter()
            .any(|field| field.is_empty())
        {
            return None;
        }
        Some(Self {
            address,
            region,
            bucket,
            key_id,
            secret,
        })
    }

    /// A bucket of Amazon S3 in `region`. `None` when a field is empty.
    pub fn amazon_s3(region: &str, bucket: &str, key_id: &str, secret: &str) -> Option<Self> {
        let address = format!("https://s3.{}.amazonaws.com", region.trim());
        Self::from_fields(&address, region, bucket, key_id, secret)
    }

    /// A bucket of Cloudflare R2, from the S3 API address that the settings of the bucket show, such as
    /// `https://<account id>.r2.cloudflarestorage.com/my-notes`. A bucket in a jurisdiction, such as the EU, has
    /// it in the host: `https://<account id>.eu.r2.cloudflarestorage.com/my-notes`. `None` when the address has
    /// no bucket at its end, or a key is empty.
    pub fn r2(address: &str, key_id: &str, secret: &str) -> Option<Self> {
        let address = address.trim().trim_end_matches('/');
        let (scheme, rest) = address.split_once("://")?;
        let (host, bucket) = rest.split_once('/')?;
        if host.is_empty() || bucket.contains(['/', '?', '#']) {
            return None;
        }
        Self::from_fields(
            &format!("{scheme}://{host}"),
            R2_REGION,
            bucket,
            key_id,
            secret,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Storage;

    #[test]
    fn the_fields_of_a_setup_give_a_storage_only_when_complete() {
        let storage = Storage::amazon_s3(" eu-west-1 ", "notes", "id", "secret").unwrap();
        assert_eq!(storage.address, "https://s3.eu-west-1.amazonaws.com");
        assert_eq!(storage.region, "eu-west-1");
        assert!(Storage::amazon_s3(" ", "notes", "id", "secret").is_none());
        let here = Storage::from_fields("http://127.0.0.1:8333", "r", "b", "k", "s").unwrap();
        assert_eq!(here.address, "http://127.0.0.1:8333");
        // An empty address is no storage: it is not Amazon S3, which the user did not pick.
        for empty in 0..5 {
            let mut fields = ["a", "r", "b", "k", "s"];
            fields[empty] = "  ";
            let [address, region, bucket, key_id, secret] = fields;
            assert!(Storage::from_fields(address, region, bucket, key_id, secret).is_none());
        }
    }

    /// The address from the dashboard of R2 gives the account, the jurisdiction, and the bucket. An address with no
    /// bucket, or with more than a bucket after the host, gives no storage, because the bucket would be wrong.
    #[test]
    fn an_r2_address_gives_its_bucket_and_the_region_auto() {
        let account = "0123456789abcdef0123456789abcdef";
        for (jurisdiction, end) in [("", ""), ("eu.", "/"), ("fedramp.", "")] {
            let host = format!("https://{account}.{jurisdiction}r2.cloudflarestorage.com");
            let address = format!(" {host}/my.notes{end} ");
            let storage = Storage::r2(&address, " id ", "secret").unwrap();
            assert_eq!(storage.address, host);
            assert_eq!(storage.bucket, "my.notes");
            assert_eq!(storage.region, "auto");
            assert_eq!(storage.key_id, "id");
        }
        let host = format!("https://{account}.r2.cloudflarestorage.com");
        for address in [
            host.clone(),
            format!("{host}/"),
            format!("{host}/notes/more"),
            format!("{host}/notes?x=1"),
            format!("{account}.r2.cloudflarestorage.com/notes"),
            "https:///notes".into(),
        ] {
            assert!(Storage::r2(&address, "id", "secret").is_none(), "{address}");
        }
        assert!(Storage::r2(&format!("{host}/notes"), "id", " ").is_none());
    }
}
