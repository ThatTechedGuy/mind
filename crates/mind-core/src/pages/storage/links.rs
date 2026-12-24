//! What: This file is responsible for the SQL of the links between pages. It gives the pages that
//! link to a page, and it gives the links their new text after a rename.
//! Why: the text of a link is the title of its page. A rename must change it in each note, also in
//! the notes that no app has open. An app renames at each key, and the links must not change so
//! often.
//! How: the triggers of the schema keep the `link` table, which has the blocks that link to each
//! page. `rename` keeps the old title in `page.links_title`. An app calls `update_links` when the
//! typing stops, and at its start. It finds each page with such a title, changes the text of its
//! links with the rules of `mind_editor::page_links`, and removes the old title, in one
//! transaction. A new text of a link is not an edit of its note, thus the note keeps its time.

use mind_editor::{Block, Document, Rename, page_links};
use rusqlite::Connection;

use super::{
    blocks,
    page_row::{self, COLUMNS},
    styles::encode,
};
use crate::{Error, Page, PageId, PagesService, Result};

impl PagesService {
    /// Returns the pages that link to page `id`, the last changed first. A page in the Trash and
    /// the page itself are not in the list.
    pub fn backlinks(&self, id: PageId) -> impl Future<Output = Result<Vec<Page>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let pages = db
                .prepare_cached(&format!(
                    "SELECT {COLUMNS} FROM page WHERE trashed_at IS NULL AND id <> ?1 AND id IN ( \
                         SELECT block.page_id FROM link JOIN block ON block.id = link.block_id \
                         WHERE link.page_id = ?1) \
                     ORDER BY edited_at DESC, id DESC"
                ))?
                .query_map([id.0], page_row::read)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(pages)
        })
    }

    /// Gives the links to each page that has a new title the text of that title, in one
    /// transaction. A link whose text the user changed stays. The text of an open note is also in
    /// the memory of the app, which does the same with `mind_editor::page_links::rename`. `done` has
    /// the renames that the app did there. After a job that failed, a save can have written the title
    /// of one of them, which is not the title that this job knows as the old one. An assistant has no open
    /// note, thus its `done` is empty.
    pub fn update_links(&self, done: Vec<Rename>) -> impl Future<Output = Result<()>> + use<> {
        let by_user = self.db.author().is_none();
        // It follows from the change of a title, which had the access of the user.
        self.db.unguarded().write(move |db: &Connection| {
            if !by_user && !done.is_empty() {
                return Err(Error::OnlyTheUser);
            }
            let mut renames = db
                .prepare_cached(
                    "SELECT id, links_title, title FROM page WHERE links_title IS NOT NULL",
                )?
                .query_map([], |row| {
                    Ok(Rename {
                        page: row.get(0)?,
                        from: row.get(1)?,
                        to: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            renames.extend(done);
            let mut links = db.prepare_cached(&format!(
                "SELECT {} FROM block \
                 WHERE id IN (SELECT block_id FROM link WHERE page_id = ?1)",
                blocks::COLUMNS
            ))?;
            let mut update =
                db.prepare_cached("UPDATE block SET text = ?2, styles = ?3 WHERE id = ?1")?;
            for rename in &renames {
                // The update changes the `link` table, thus the read ends before it.
                let found = links.query_map([rename.page], blocks::read)?;
                let found = found.collect::<rusqlite::Result<Vec<Block>>>()?;
                for block in found {
                    let mut document = Document::new(vec![block]);
                    let ops = page_links::rename(&document, rename);
                    for op in &ops {
                        document.apply(op);
                    }
                    if !ops.is_empty() {
                        let block = &document.blocks()[0];
                        let styles = encode(block.spans());
                        update.execute((block.id().uuid(), block.text(), styles))?;
                    }
                }
            }
            db.execute(
                "UPDATE page SET links_title = NULL WHERE links_title IS NOT NULL",
                [],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use mind_editor::{Document, page_links};
    use uuid::Uuid;

    use crate::{Database, Error, PageId, PagesService};

    /// Adds a page with one block for each of `lines`. The "@" of a line becomes a link to `target`
    /// with the text `shown`.
    fn page_with_links(
        pages: &PagesService,
        title: &str,
        lines: &[&str],
        (target, shown): (PageId, &str),
    ) -> PageId {
        let id = block_on(pages.add(title, lines.iter().map(|line| (*line).into()).collect()));
        let id = id.unwrap();
        let (_, mut document) = block_on(pages.open(id)).unwrap();
        for index in 0..lines.len() {
            while let Some(at) = document.blocks()[index].text().find('@') {
                let link = (at..at + 1, target.into(), shown);
                let ops = page_links::insert(&document, index, link.0, link.1, link.2);
                ops.iter().for_each(|op| _ = document.apply(op));
            }
        }
        save(pages, id, &document);
        id
    }

    fn save(pages: &PagesService, id: PageId, document: &Document) {
        let ids = document.blocks().iter().map(|block| block.id()).collect();
        block_on(pages.save_changes(id, document, ids)).unwrap();
    }

    /// The text of the blocks of page `id`.
    fn text(pages: &PagesService, id: PageId) -> Vec<String> {
        block_on(pages.preview(id, 10)).unwrap()
    }

    #[test]
    fn a_rename_reaches_the_links_and_the_backlinks_stay_correct() {
        let folder = env::temp_dir().join(format!("mind-links-{}", Uuid::now_v7()));
        let path = folder.join("mind.db");
        let pages = PagesService::new(&Database::open(&path).unwrap());
        let plan = block_on(pages.add("Plan", vec!["Tent".into()])).unwrap();
        let trip = page_with_links(&pages, "Trip", &["See @ and @.", "Plan"], (plan, "Plan"));
        let own = page_with_links(&pages, "Own", &["My words: @"], (plan, "the plan"));
        let gone = page_with_links(&pages, "Gone", &["@"], (plan, "Plan"));
        block_on(pages.trash(vec![gone])).unwrap();
        // A link of a page to itself is no backlink.
        let (_, mut document) = block_on(pages.open(plan)).unwrap();
        let ops = page_links::insert(&document, 0, 4..4, plan.into(), "Plan");
        ops.iter().for_each(|op| _ = document.apply(op));
        save(&pages, plan, &document);

        let backlinks = || -> Vec<String> {
            let found = block_on(pages.backlinks(plan)).unwrap();
            found.iter().map(|page| page.title().to_owned()).collect()
        };
        assert_eq!(backlinks(), ["Own", "Trip"]);

        // Three keys of the title, and Mind stops before the links change. The next start does
        // the rename with the title that the links have.
        let edited = block_on(pages.edited(trip)).unwrap();
        for title in ["Pla", "Pl", "Goals é"] {
            block_on(pages.rename(plan, title)).unwrap();
        }
        assert_eq!(text(&pages, trip)[0], "See Plan and Plan.");
        drop(pages);
        let pages = PagesService::new(&Database::open(&path).unwrap());
        block_on(pages.update_links(Vec::new())).unwrap();
        assert_eq!(text(&pages, trip), ["See Goals é and Goals é.", "Plan"]);
        assert_eq!(text(&pages, own), ["My words: the plan"]);
        assert_eq!(text(&pages, plan), ["TentGoals é"]);
        assert_eq!(text(&pages, gone), ["Goals é"]);
        assert_eq!(block_on(pages.edited(trip)).unwrap(), edited);

        // An assistant cannot write a text of its own as a new title.
        let rename = mind_editor::Rename {
            page: plan.into(),
            from: "Goals é".into(),
            to: "x".into(),
        };
        let claude = PagesService::new(&Database::open(&path).unwrap().by("Claude Code"));
        let refused = block_on(claude.update_links(vec![rename]));
        assert!(matches!(refused, Err(Error::OnlyTheUser)));

        // The link goes with its text.
        let (_, mut document) = block_on(pages.open(trip)).unwrap();
        let all = mind_editor::Selection {
            anchor: mind_editor::Caret::new(0, 0),
            head: mind_editor::Caret::new(0, document.blocks()[0].text().len()),
        };
        let ops = all.delete(&document).unwrap();
        ops.iter().for_each(|op| _ = document.apply(op));
        save(&pages, trip, &document);
        let left = block_on(pages.backlinks(plan)).unwrap();
        assert_eq!(left.iter().map(|page| page.id()).collect::<Vec<_>>(), [own]);
        fs::remove_dir_all(folder).unwrap();
    }
}
