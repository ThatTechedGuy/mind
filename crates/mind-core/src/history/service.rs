//! What: This file is responsible for the history service. The service gives the versions of a page,
//! reads one, and restores one.
//! Why: each app and each assistant must restore a page in the same way, and must not lose the text
//! that the page has now.
//! How: as in the pages service, each method sends one job to the database thread and returns a
//! future at once. A restore is one transaction: the text of now becomes a version, and then the
//! page gets the old blocks through the save of the blocks. The old blocks have their old ids, thus
//! only the blocks that differ get new text.

use mind_editor::Document;
use rusqlite::{Connection, OptionalExtension as _};

use super::{PageVersion, VersionId, storage};
use crate::{
    Database, PageId, Result,
    pages::{
        model::time,
        service::{now, write_title},
        storage::blocks,
    },
};

/// The history API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct HistoryService {
    db: Database,
}

impl HistoryService {
    /// Makes the service of the history of the pages in `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Returns the versions of the page, the newest first. The first one is always the page as it is
    /// now.
    pub fn list(&self, page: PageId) -> impl Future<Output = Result<Vec<PageVersion>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let mut versions = db
                .prepare_cached(
                    "SELECT id, edited_at, author, title IS NULL FROM page_version \
                     WHERE page_id = ?1 ORDER BY title IS NULL DESC, edited_at DESC, id DESC",
                )?
                .query_map([page.0], |row| {
                    let is_now: bool = row.get(3)?;
                    Ok(PageVersion {
                        id: (!is_now).then_some(VersionId(row.get(0)?)),
                        edited: time(row.get(1)?),
                        author: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            // A page with no change since it was made has no version of its text of now.
            if versions.first().is_none_or(|first| first.id.is_some()) {
                let edited = db
                    .prepare_cached("SELECT edited_at FROM page WHERE id = ?1")?
                    .query_row([page.0], |row| row.get(0))?;
                let now = PageVersion {
                    id: None,
                    edited: time(edited),
                    author: None,
                };
                versions.insert(0, now);
            }
            Ok(versions)
        })
    }

    /// Returns the title and the text of a version of the page, for a preview. `None` is the page as
    /// it is now. A link to a renamed page shows the title of now.
    pub fn open(
        &self,
        page: PageId,
        version: Option<VersionId>,
    ) -> impl Future<Output = Result<(String, Document)>> + use<> {
        self.db.call(move |db: &mut Connection| {
            if let Some(version) = version {
                return Ok(storage::read(db, version)?);
            }
            let title = db
                .prepare_cached("SELECT title FROM page WHERE id = ?1")?
                .query_row([page.0], |row| row.get(0))?;
            Ok((title, Document::new(blocks::load(db, page)?)))
        })
    }

    /// Gives the page the title and the text of its old version `version`, and returns them. The text
    /// of now first becomes a version, thus a second restore takes this one back. After a new title,
    /// the app calls `PagesService::update_links`, as after a rename.
    pub fn restore(
        &self,
        page: PageId,
        version: VersionId,
    ) -> impl Future<Output = Result<(String, Document)>> + use<> {
        let (now, author) = (now(), self.db.author());
        self.db.write(move |db: &Connection| {
            // The version must be one of this page.
            let of_page: Option<bool> = db
                .prepare_cached("SELECT page_id = ?2 FROM page_version WHERE id = ?1")?
                .query_row((version.0, page.0), |row| row.get(0))
                .optional()?;
            if of_page != Some(true) {
                return Err(rusqlite::Error::QueryReturnedNoRows.into());
            }
            storage::end(db, page)?;
            storage::start(db, page, author.as_deref(), now)?;
            let old_title: String = db
                .prepare_cached("SELECT title FROM page WHERE id = ?1")?
                .query_row([page.0], |row| row.get(0))?;
            let (title, _) = storage::read(db, version)?;
            if title != old_title {
                write_title(db, page, &title, author.as_deref())?;
            }
            // The text comes after the title, because the page can link to itself.
            let (_, document) = storage::read(db, version)?;
            blocks::replace(db, page, &document, now)?;
            // The user chose this version, thus the changes of sync that met in it are done. So are the changes
            // of a merge that came after this version, because the merged text is gone now. The merge keeps
            // the version of this device, then the other version, then starts the merged text, all at one
            // time, thus the time and the id together give their order. Another device that merged keeps the
            // versions in its own history, thus its items of this page go when the merge came after this
            // version. shortcut: that test compares the clock of the storage with the clock of this device;
            // keep the merge in the version if users see a wrong removal. The removal syncs, thus the items go
            // from the other devices also. The list is not in the guard, thus Undo of a restore by an assistant
            // does not bring the items back.
            db.prepare_cached(
                "DELETE FROM sync_conflict WHERE version_id IN (SELECT other.id \
                 FROM page_version AS other, page_version AS chosen WHERE chosen.id = ?1 \
                 AND other.page_id = chosen.page_id \
                 AND (other.started_at, other.id) >= (chosen.edited_at, chosen.id)) \
                 OR (version_id NOT IN (SELECT id FROM page_version) AND page_id = ?2 \
                 AND made_at >= (SELECT edited_at FROM page_version WHERE id = ?1))",
            )?
            .execute([version.0, page.0])?;
            // The last step, because it can remove the version of this restore.
            storage::thin(db, page, now)?;
            Ok((title, document))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, slice};

    use futures_executor::block_on;
    use mind_editor::{Block, BlockId, BlockKind, Document, Mark, Op, Spans, page_links};
    use rusqlite::Connection;
    use uuid::Uuid;

    use super::HistoryService;
    use crate::{AssetsService, Database, DatabasesService, PageId, PagesService};

    fn open() -> (PathBuf, Database, Connection) {
        let folder = env::temp_dir().join(format!("mind-history-{}", Uuid::now_v7()));
        let db = Database::open(folder.join("mind.db")).unwrap();
        let file = Connection::open(folder.join("mind.db")).unwrap();
        file.pragma_update(None, "foreign_keys", true).unwrap();
        (folder, db, file)
    }

    /// Lets the version of now be old, thus the next change starts a new version.
    fn wait(file: &Connection) {
        file.execute(
            "UPDATE page_version SET started_at = started_at - 600000 WHERE title IS NULL",
            [],
        )
        .unwrap();
    }

    fn save_all(pages: &PagesService, id: PageId, old: &Document, new: &Document) {
        let blocks = old.blocks().iter().chain(new.blocks());
        let ids = blocks.map(|block| block.id()).collect();
        block_on(pages.save_changes(id, new, ids)).unwrap();
    }

    /// 60 changes of a page at random: new text, styles, kinds, depths, moved blocks, removed blocks,
    /// and new titles, some of them after a pause, and restores of random versions. Each version always
    /// has the title and the blocks that the page had, and a restore gives exactly them back.
    #[test]
    fn each_version_keeps_the_page_as_it_was_through_changes_and_restores() {
        let mut seed = 5_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        let (folder, db, file) = open();
        let (pages, history) = (PagesService::new(&db), HistoryService::new(&db));
        let id = block_on(pages.add("First", vec!["one".into(), "two".into()])).unwrap();
        let (_, mut document) = block_on(pages.open(id)).unwrap();
        let mut title = "First".to_owned();
        // The versions that must be there, the oldest first.
        let mut expected = Vec::new();
        for step in 0..60 {
            let versions = block_on(history.list(id)).unwrap();
            if step > 5 && below(5) == 0 {
                let index = 1 + below(versions.len() - 1);
                let version = versions[index].id().unwrap();
                expected.push((title, document));
                let restored = block_on(history.restore(id, version)).unwrap();
                assert_eq!(restored, expected[expected.len() - 1 - index]);
                (title, document) = restored;
            } else {
                // The page has no version before its first change.
                if step == 0 || below(2) == 0 {
                    wait(&file);
                    expected.push((title.clone(), document.clone()));
                }
                if below(4) == 0 {
                    title = format!("Title {step}");
                    block_on(pages.rename(id, &title)).unwrap();
                } else {
                    let mut blocks = document.blocks().to_vec();
                    for _ in 0..1 + below(4) {
                        let at = below(blocks.len());
                        match below(4) {
                            0 if blocks.len() > 1 => drop(blocks.remove(at)),
                            1 => {
                                let block = blocks.remove(at);
                                blocks.insert(below(blocks.len() + 1), block);
                            }
                            2 => {
                                let block = Block::new(BlockId::new(), format!("text {step}"));
                                blocks.insert(at, block);
                            }
                            _ => {
                                let style = mind_editor::InlineStyle {
                                    marks: mind_editor::Marks::default().with(Mark::Bold),
                                    ..Default::default()
                                };
                                blocks[at] = Block::new(blocks[at].id(), format!("bold {step}"))
                                    .with_spans(Spans::whole(4, style))
                                    .with_kind(BlockKind::BulletItem, below(3) as u8);
                            }
                        }
                    }
                    let new = Document::new(blocks);
                    save_all(&pages, id, &document, &new);
                    document = new;
                }
            }
            let versions = block_on(history.list(id)).unwrap();
            assert_eq!(versions.len(), expected.len() + 1, "step {step}");
            let now = [(title.clone(), document.clone())];
            for (version, old) in versions.iter().zip(now.iter().chain(expected.iter().rev())) {
                let found = block_on(history.open(id, version.id())).unwrap();
                assert_eq!(&found, old, "step {step}");
            }
            assert!(versions.is_sorted_by(|a, b| a.edited() >= b.edited()));
        }
        fs::remove_dir_all(folder).unwrap();
    }

    /// The user makes a page and writes, "Claude Code" writes, and the user writes. Each of them has a
    /// version, with no pause. A new page has no version of its empty text.
    #[test]
    fn a_new_author_starts_a_version_and_the_versions_keep_the_authors() {
        let (folder, db, _) = open();
        let (pages, history) = (PagesService::new(&db), HistoryService::new(&db));
        let claude = db.by("Claude Code");
        let authors = |id| -> Vec<Option<String>> {
            let versions = block_on(history.list(id)).unwrap();
            versions
                .iter()
                .map(|v| v.author().map(str::to_owned))
                .collect()
        };
        let (me, by) = (None, Some("Claude Code".to_owned()));
        let id = block_on(pages.create(None)).unwrap().id();
        assert_eq!(authors(id), slice::from_ref(&me));
        for title in ["P", "Pl", "Plan"] {
            block_on(pages.rename(id, title)).unwrap();
        }
        assert_eq!(authors(id), slice::from_ref(&me));
        block_on(PagesService::new(&claude).rename(id, "Goals")).unwrap();
        assert_eq!(authors(id), [by.clone(), me.clone()]);
        block_on(pages.rename(id, "Aims")).unwrap();
        assert_eq!(authors(id), [me.clone(), by.clone(), me.clone()]);
        // A restore is a change of its author, and the pages that an assistant makes are also.
        let first = block_on(history.list(id)).unwrap()[2].id().unwrap();
        block_on(HistoryService::new(&claude).restore(id, first)).unwrap();
        assert_eq!(
            authors(id),
            [by.clone(), me.clone(), by.clone(), me.clone()]
        );
        let page = block_on(PagesService::new(&claude).create(None)).unwrap();
        let databases = DatabasesService::new(&claude);
        let database = block_on(databases.create(None)).unwrap();
        let row = block_on(databases.add_row(database.id(), "Row", Vec::new()).1).unwrap();
        let copy = PagesService::new(&claude).duplicate(database.id());
        let copied = block_on(copy).unwrap().rows[0].id();
        for page in [page.id(), database.id(), row.id(), copied] {
            assert_eq!(authors(page), slice::from_ref(&by));
        }
        // The title of a row in a table is a title of its page.
        let titles = vec![(row.id(), "Mine".to_owned())];
        let save = DatabasesService::new(&db).save(database.id(), Vec::new(), titles);
        block_on(save).unwrap();
        assert_eq!(authors(row.id()), [me, by]);
        // A version of another page is refused.
        assert!(block_on(history.restore(page.id(), first)).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    /// A rename of a page changes the text of the links to it and makes no version of the other pages. An
    /// old version shows the title of now, and a link with its own text keeps it.
    #[test]
    fn a_rename_makes_no_version_of_the_pages_that_link_to_the_page() {
        let (folder, db, file) = open();
        let (pages, history) = (PagesService::new(&db), HistoryService::new(&db));
        let plan = block_on(pages.add("Plan", Vec::new())).unwrap();
        let trip = block_on(pages.add("Trip", vec!["@ @".into()])).unwrap();
        let (_, empty) = block_on(pages.open(trip)).unwrap();
        let mut document = empty.clone();
        for (at, shown) in [(2, "my plan"), (0, "Plan")] {
            let ops = page_links::insert(&document, 0, at..at + 1, plan.into(), shown);
            ops.iter().for_each(|op| _ = document.apply(op));
        }
        save_all(&pages, trip, &empty, &document);
        let count = || block_on(history.list(trip)).unwrap().len();
        assert_eq!(count(), 2);
        wait(&file);
        block_on(pages.rename(plan, "Goals")).unwrap();
        block_on(pages.update_links(Vec::new())).unwrap();
        assert_eq!(count(), 2);

        // The next change of the user ends the version. Then the page gets another title.
        let (_, linked) = block_on(pages.open(trip)).unwrap();
        save_all(&pages, trip, &linked, &empty);
        block_on(pages.rename(plan, "Aims")).unwrap();
        block_on(pages.update_links(Vec::new())).unwrap();
        let version = block_on(history.list(trip)).unwrap()[1].id();
        let (_, old) = block_on(history.open(trip, version)).unwrap();
        assert_eq!(old.blocks()[0].text(), "Aims my plan");
        block_on(history.restore(trip, version.unwrap())).unwrap();
        assert_eq!(block_on(pages.preview(trip, 1)).unwrap(), ["Aims my plan"]);
        assert_eq!(block_on(pages.backlinks(plan)).unwrap().len(), 1);
        fs::remove_dir_all(folder).unwrap();
    }

    /// The user removes a picture from a page. Its file stays while a version has it, also after the
    /// next start, and a restore shows it again. It goes when the page is deleted for ever.
    #[test]
    fn the_file_of_a_version_stays_until_the_version_goes() {
        let (folder, db, _) = open();
        let (pages, history) = (PagesService::new(&db), HistoryService::new(&db));
        let assets = AssetsService::new(&db);
        // The header of a GIF of 1 × 1 pixels.
        let file = block_on(assets.add(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;".to_vec())).unwrap();
        let id = block_on(pages.add("Trip", vec!["text".into()])).unwrap();
        let (_, text) = block_on(pages.open(id)).unwrap();
        let mut picture = text.clone();
        picture.apply(&Op::SetKinds {
            block: text.blocks()[0].id(),
            from: vec![BlockKind::Paragraph],
            to: vec![BlockKind::Image(mind_editor::Picture {
                asset: Some(file.id),
                ..mind_editor::Picture::EMPTY
            })],
        });
        save_all(&pages, id, &text, &picture);
        block_on(PagesService::new(&db.by("Amp")).save_changes(
            id,
            &text,
            vec![text.blocks()[0].id()],
        ))
        .unwrap();
        assert_eq!(block_on(assets.remove_unused()).unwrap(), 0);
        let version = block_on(history.list(id)).unwrap()[1].id().unwrap();
        assert_eq!(block_on(history.restore(id, version)).unwrap().1, picture);
        assert_eq!(block_on(pages.open(id)).unwrap().1, picture);
        block_on(pages.trash(vec![id])).unwrap();
        assert_eq!(block_on(pages.delete(id)).unwrap(), [id]);
        assert_eq!(block_on(assets.remove_unused()).unwrap(), 1);
        // The last text of the page has no place now, and that is no error.
        save_all(&pages, id, &text, &picture);
        fs::remove_dir_all(folder).unwrap();
    }
}
