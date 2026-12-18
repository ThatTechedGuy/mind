//! What: This file is responsible for the assets feature. An asset is a file of a page, such as a
//! picture. The feature has the types, the rules of the bytes of a file, and the service that the
//! apps call.
//! Why: all the code of the files of the pages is in one folder, thus a change to them stays
//! here. The database keeps each file in the `asset` table (decision 4 of Slice 4).
//! How: `entity` holds the types, `header` reads the format and the size of a picture from its
//! first bytes, with no SQL, and `service` is the API, with the SQL of each call.

mod entity;
mod header;
mod service;

pub use entity::{Asset, AssetFormat, MAX_ASSET_BYTES};
pub use service::AssetsService;
