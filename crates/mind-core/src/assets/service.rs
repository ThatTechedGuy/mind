//! What: This file is responsible for the assets service. The service adds a file, reads the bytes
//! of a file, and removes the files that no block uses. It holds the SQL of each call.
//! Why: a picture is in the database (decision 4 of Slice 4), thus a backup or a sync moves one
//! file. A file can stay with no block, such as after the user removes its block, and it must
//! not fill the disk.
//! How: as in the pages service, each method sends one job to the database thread and returns a
//! future at once. `add` checks the size and the format before it sends the bytes, thus a file
//! that Mind refuses costs no write. `remove_unused` runs when the app starts, before any edit,
//! thus the undo history of a page cannot need a file that it removes.

use mind_editor::{AssetId, Block, BlockId, BlockKind, Document, Picture};
use rusqlite::{Connection, OptionalExtension as _};

use super::{Asset, AssetFormat, MAX_ASSET_BYTES, header};
use crate::{
    Database, Error, PageId, Result, history,
    pages::{service::now, storage::blocks},
};

/// The assets API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct AssetsService {
    db: Database,
}

impl AssetsService {
    /// Makes the service of the files in `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Saves the picture in `bytes` as a new file, and returns its id, format, and size. It
    /// refuses a file larger than `MAX_ASSET_BYTES`, and a file that is not a PNG, a JPEG, a
    /// GIF, or a WebP.
    pub fn add(&self, bytes: Vec<u8>) -> impl Future<Output = Result<Asset>> + use<> {
        let id = AssetId::new();
        let saved = checked(&bytes).map(|(format, size)| {
            let saved = self
                .db
                .write(move |db: &Connection| Ok(insert(db, id, format, &bytes)?));
            (saved, Asset { id, format, size })
        });
        async move {
            let (saved, asset) = saved?;
            saved.await?;
            Ok(asset)
        }
    }

    /// Adds the picture in `bytes` at the end of page `page`, in one transaction. It refuses the files that
    /// `add` refuses.
    pub fn add_to_page(
        &self,
        page: PageId,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<Asset>> + use<> {
        let (id, author) = (AssetId::new(), self.db.author());
        self.db.write(move |db: &Connection| {
            let (format, size) = checked(&bytes)?;
            insert(db, id, format, &bytes)?;
            let now = now();
            if history::before_change(db, page, author.as_deref(), now)? {
                let mut text = blocks::load(db, page)?;
                let picture = BlockKind::Image(Picture::new(id, size));
                text.push(Block::new(BlockId::new(), String::new()).with_kind(picture, 0));
                blocks::replace(db, page, &Document::new(text), now)?;
            }
            Ok(Asset { id, format, size })
        })
    }

    /// Gives each new picture of `document` its size in pixels, which its Markdown does not have. The id
    /// of a file that Mind does not have is an error.
    pub fn fill_sizes(&self, document: Document) -> impl Future<Output = Result<Document>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let mut read = db.prepare_cached("SELECT bytes FROM asset WHERE id = ?1")?;
            let mut blocks = document.blocks().to_vec();
            for block in &mut blocks {
                let BlockKind::Image(Picture {
                    asset: Some(id),
                    size: (0, 0),
                    ..
                }) = block.kind()
                else {
                    continue;
                };
                let bytes: Option<Vec<u8>> =
                    read.query_row([id.uuid()], |row| row.get(0)).optional()?;
                let (_, size) = checked(&bytes.ok_or(Error::NoSuchFile)?)?;
                let kind = BlockKind::Image(Picture::new(id, size));
                *block = block.clone().with_kind(kind, block.depth());
            }
            Ok(Document::new(blocks))
        })
    }

    /// Reads the format and the bytes of file `id`.
    pub fn bytes(
        &self,
        id: AssetId,
    ) -> impl Future<Output = Result<(AssetFormat, Vec<u8>)>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let (code, bytes): (u8, Vec<u8>) = db
                .prepare_cached("SELECT format, bytes FROM asset WHERE id = ?1")?
                .query_row([id.uuid()], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?
                .ok_or(Error::NoSuchFile)?;
            // Mind refuses a file of a newer schema, thus each code is known.
            let format = AssetFormat::from_code(code).ok_or(Error::NotAPicture)?;
            Ok((format, bytes))
        })
    }

    /// Removes each file that no block uses, and returns the number of files that went. A block
    /// of a page in the Trash and a block of an old version still use their files, and Undo of a change of
    /// an assistant can need one.
    pub fn remove_unused(&self) -> impl Future<Output = Result<usize>> + use<> {
        self.db.write(|db: &Connection| {
            // The indexes on `asset` answer each `EXISTS` with one look-up.
            let removed = db
                .prepare_cached(
                    "DELETE FROM asset WHERE NOT EXISTS \
                     (SELECT 1 FROM block WHERE block.asset = asset.id) \
                     AND NOT EXISTS \
                     (SELECT 1 FROM version_block WHERE version_block.asset = asset.id) \
                     AND NOT EXISTS \
                     (SELECT 1 FROM assistant_cell WHERE kind = 'block' AND name = 'asset' \
                      AND before = asset.id)",
                )?
                .execute([])?;
            Ok(removed)
        })
    }
}

/// The format and the size of the picture in `bytes`, when Mind can keep it.
fn checked(bytes: &[u8]) -> Result<(AssetFormat, (u32, u32))> {
    if bytes.len() > MAX_ASSET_BYTES {
        return Err(Error::TooLarge {
            size: bytes.len(),
            limit: MAX_ASSET_BYTES,
        });
    }
    header::read(bytes).ok_or(Error::NotAPicture)
}

/// Writes a new file.
fn insert(db: &Connection, id: AssetId, format: AssetFormat, bytes: &[u8]) -> rusqlite::Result<()> {
    db.prepare_cached("INSERT INTO asset (id, format, bytes) VALUES (?1, ?2, ?3)")?
        .execute((id.uuid(), format.code(), bytes))?;
    Ok(())
}
