//! What: This file is responsible for the databases service. The service gives the apps of Mind what
//! they can do with databases.
//! Why: the apps see fields, values, and views, not tables. The rules decide what changes, and the
//! service writes it, thus each app and each assistant leaves the same rows in the file.
//! How: each method sends one job to the database thread and returns a future at once, as the pages
//! service does. A job that writes uses one transaction, thus one action of the user is whole or not
//! there. The SQL is in `storage`. Trash, Restore, and the favourites of a row are in `PagesService`,
//! because a row is a page.

use rusqlite::Connection;
use uuid::Uuid;

use super::{
    Change, DatabaseContent, FieldId, Layout, Value,
    rules::{new_title_field, new_view},
    storage::{check, load, save_with_titles, values_fit, write},
};
use crate::{Database, Error, Page, PageId, Result, history, pages::service::insert_page};

/// The databases API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct DatabasesService {
    db: Database,
}

impl DatabasesService {
    /// Makes the service of the databases in `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Makes a new empty database with no title at the end of the pages inside `parent`, or at the end
    /// of the top level for `None`, and returns its page. It has the title field and one table.
    pub fn create(&self, parent: Option<PageId>) -> impl Future<Output = Result<Page>> + use<> {
        self.add("", parent)
    }

    /// As `create`, but with the title `title`.
    pub fn add(
        &self,
        title: &str,
        parent: Option<PageId>,
    ) -> impl Future<Output = Result<Page>> + use<> {
        let (title, author) = (title.to_owned(), self.db.author());
        self.db.write(move |db: &Connection| {
            let page = insert_page(
                db,
                PageId(Uuid::now_v7()),
                title,
                &[String::new()],
                parent,
                true,
            )?;
            let (title, table) = (new_title_field(), new_view(Layout::Table, ""));
            let changes = [
                Change::Field(title.id, Some(title)),
                Change::View(table.id, Some(table)),
            ];
            write(db, page.id, &changes)?;
            history::made(db, page.id, author.as_deref())?;
            Ok(page)
        })
    }

    /// Returns the fields, the choices, the views, and the values of the database `id`. The titles and
    /// the order of its rows are in the `PageTree`.
    pub fn load(&self, id: PageId) -> impl Future<Output = Result<DatabaseContent>> + use<> {
        self.db.call(move |db: &mut Connection| Ok(load(db, id)?))
    }

    /// Writes `changes` to the database `id`, and gives the rows of `titles` their new titles, in one
    /// transaction. The changes come from the methods of `DatabaseContent`, such as `add_field`.
    pub fn save(
        &self,
        id: PageId,
        changes: Vec<Change>,
        titles: Vec<(PageId, String)>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let author = self.db.author();
        self.db.write(move |db: &Connection| {
            save_with_titles(db, id, &changes, &titles, author.as_deref())
        })
    }

    /// As `save`, for the changes that `DatabaseContent::apply` did first. `back` is what it returned. When
    /// another program changed one of the same fields, choices, or views since, it writes nothing and fails
    /// with `Error::Changed`, because a change has the whole field or view. It does the same when a value does
    /// not fit the type that its field has now. Of two values of one cell, the last one stays.
    pub fn save_applied(
        &self,
        id: PageId,
        changes: Vec<Change>,
        back: Vec<Change>,
        titles: Vec<(PageId, String)>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let author = self.db.author();
        self.db.write(move |db: &Connection| {
            let is_whole = |change: &&Change| !matches!(change, Change::Value(..));
            if back.iter().any(|change| is_whole(&change)) {
                let now = load(db, id)?.apply(changes.clone());
                if !now.iter().filter(is_whole).eq(back.iter().filter(is_whole)) {
                    return Err(Error::Changed);
                }
            }
            save_with_titles(db, id, &changes, &titles, author.as_deref())?;
            // The transaction ends only with `Ok`.
            match values_fit(db, &changes)? {
                true => Ok(()),
                false => Err(Error::Changed),
            }
        })
    }

    /// As `save`, but only when the database is still as in `known`, from which the caller made the changes.
    /// Else it writes nothing and fails with `Error::Changed`. A change has a whole field or view, thus it
    /// would take back a newer change of another program.
    pub fn save_known(
        &self,
        known: DatabaseContent,
        changes: Vec<Change>,
        titles: Vec<(PageId, String)>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let author = self.db.author();
        self.db.write(move |db: &Connection| {
            let id = known.id;
            check(db, Some(known))?;
            save_with_titles(db, id, &changes, &titles, author.as_deref())
        })
    }

    /// Makes a new row at the end of the database `id`, with the title `title` and the values `values`,
    /// in one transaction, and returns its page. `DatabaseContent::new_row_values` gives the values of a
    /// new row of a view.
    ///
    /// The id comes at once, thus an app can take the row back before the database makes it.
    pub fn add_row(
        &self,
        id: PageId,
        title: &str,
        values: Vec<(FieldId, Value)>,
    ) -> (PageId, impl Future<Output = Result<Page>> + use<>) {
        self.add_row_when(None, id, title, values, Vec::new())
    }

    /// As `add_row`, but first does `changes`, such as the new choices of `values`, and only when the
    /// database is still as in `known`: see `save_known`.
    pub fn add_row_known(
        &self,
        known: DatabaseContent,
        title: &str,
        values: Vec<(FieldId, Value)>,
        changes: Vec<Change>,
    ) -> impl Future<Output = Result<Page>> + use<> {
        let id = known.id;
        self.add_row_when(Some(known), id, title, values, changes).1
    }

    fn add_row_when(
        &self,
        known: Option<DatabaseContent>,
        id: PageId,
        title: &str,
        values: Vec<(FieldId, Value)>,
        mut changes: Vec<Change>,
    ) -> (PageId, impl Future<Output = Result<Page>> + use<>) {
        let (title, row) = (title.to_owned(), PageId(Uuid::now_v7()));
        let author = self.db.author();
        let added = self.db.write(move |db: &Connection| {
            check(db, known)?;
            let page = insert_page(db, row, title, &[String::new()], Some(id), false)?;
            let values = values.into_iter();
            changes.extend(values.map(|(field, value)| Change::Value(row, field, Some(value))));
            write(db, id, &changes)?;
            history::made(db, row, author.as_deref())?;
            Ok(page)
        });
        (row, added)
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, env, fs, path::PathBuf, time::UNIX_EPOCH};

    use futures_executor::block_on;
    use uuid::Uuid;

    use super::DatabasesService;
    use crate::{
        Change, Database, DatabaseContent, Direction, Error, FieldKind, Filter, FilterTest, Layout,
        PageId, PagesService, Sort, Value,
        databases::fixtures::{Sample, in_order},
    };

    fn open() -> (PathBuf, PagesService, DatabasesService) {
        let folder = env::temp_dir().join(format!("mind-databases-{}", Uuid::now_v7()));
        let db = Database::open(folder.join("mind.db")).unwrap();
        (folder, PagesService::new(&db), DatabasesService::new(&db))
    }

    /// A new database with the fields, the choices, and the values of `sample`, whose rows go into the
    /// file as new pages. Returns the content in the memory.
    fn write(
        sample: &Sample,
        pages: &PagesService,
        databases: &DatabasesService,
    ) -> DatabaseContent {
        let id = block_on(databases.create(None)).unwrap().id();
        let mut rows = HashMap::new();
        for row in sample.rows() {
            let title = sample.tree.page(row).unwrap().title();
            let page = block_on(databases.add_row(id, title, Vec::new()).1).unwrap();
            assert_eq!(page.title(), title);
            rows.insert(row, page.id());
        }
        let mut content = block_on(databases.load(id)).unwrap();
        // The new database has a title field and a table already.
        let first = [
            Change::Field(content.fields[0].id, None),
            Change::View(content.views[0].id, None),
        ];
        let changes: Vec<Change> = first
            .into_iter()
            .chain(sample.content.copied(id, &rows))
            .collect();
        content.apply(changes.clone());
        block_on(databases.save(id, changes, Vec::new())).unwrap();
        assert_eq!(
            block_on(pages.tree()).unwrap().children(Some(id)).len(),
            rows.len()
        );
        content
    }

    /// 400 random changes of all kinds. After each one the file has the content of the memory, and
    /// at the end Undo of all of them gives the first content, in the memory and in the file.
    #[test]
    fn the_file_follows_the_memory_through_changes_and_undo() {
        let (folder, pages, databases) = open();
        let mut sample = Sample::new(12, 11);
        sample.fill();
        let mut content = write(&sample, &pages, &databases);
        let id = content.id();
        let first = content.clone();
        let mut undo = Vec::new();
        for step in 0..400 {
            let tree = block_on(pages.tree()).unwrap();
            let rows = tree.children(Some(id));
            let field = content.fields()[sample.below(content.fields().len())].clone();
            let view = content.views()[sample.below(content.views().len())].clone();
            let kinds = FieldKind::SIMPLE;
            let changes = match sample.below(12) {
                0 => content.add_field(kinds[sample.below(7)]).1,
                1 => content.rename_field(field.id, &format!("Field {step}")),
                2 if content.fields().len() > 4 => content.remove_field(field.id),
                3 => {
                    let before = content.fields()[sample.below(content.fields().len())].id;
                    content.move_field(field.id, Some(before))
                }
                4 => {
                    content
                        .change_kind(&tree, field.id, kinds[sample.below(7)])
                        .changes
                }
                5 if field.kind.has_choices() => content.add_choice(field.id, "New").1,
                6 => match content.choices(field.id).first() {
                    Some(choice) if step % 2 == 0 => content.remove_choice(choice.id),
                    Some(choice) => content.edit_choice(choice.id, "Changed", choice.colour),
                    None => Vec::new(),
                },
                7 => content.add_view(Layout::ALL[sample.below(2)]).1,
                8 => content.edit_view(view.id, |view| {
                    view.name = format!("View {step}");
                    view.settings.sort_by(field.id, Some(Direction::Descending));
                    view.settings.toggle_hidden(field.id);
                    view.settings.set_width(field.id, 120.5);
                    view.settings.group = Some(field.id);
                    let filter = Filter {
                        field: field.id,
                        test: FilterTest::Is,
                        value: Some(Value::Number(0.1)),
                    };
                    view.settings.filters.push(filter);
                }),
                9 => content.remove_view(view.id),
                _ if field.kind == FieldKind::Title => Vec::new(),
                _ => {
                    let ids = content.choices(field.id);
                    let value = match ids.first() {
                        Some(choice) if field.kind.has_choices() => {
                            Some(Value::Choices(vec![choice.id]))
                        }
                        _ => sample.value(&field),
                    };
                    vec![Change::Value(
                        rows[sample.below(rows.len())],
                        field.id,
                        value,
                    )]
                }
            };
            undo.push(content.apply(changes.clone()));
            block_on(databases.save(id, changes, Vec::new())).unwrap();
            let saved = block_on(databases.load(id)).unwrap();
            assert!(in_order(saved) == in_order(content.clone()), "step {step}");
        }
        for changes in undo.into_iter().rev() {
            content.apply(changes.clone());
            block_on(databases.save(id, changes, Vec::new())).unwrap();
        }
        assert_eq!(in_order(content), in_order(first.clone()));
        let saved = block_on(databases.load(id)).unwrap();
        assert_eq!(in_order(saved), in_order(first));
        fs::remove_dir_all(folder).unwrap();
    }

    /// A value of a row edits the row, also when it comes with a new choice. A new type of a field edits
    /// only the database, or all its rows fill the lists of recent pages.
    #[test]
    fn a_value_edits_its_row_and_a_new_type_edits_only_the_database() {
        let (folder, pages, databases) = open();
        let id = block_on(databases.create(None)).unwrap().id();
        let row = block_on(databases.add_row(id, "Row", Vec::new()).1).unwrap();
        let mut content = block_on(databases.load(id)).unwrap();
        let file = rusqlite::Connection::open(folder.join("mind.db")).unwrap();
        // Saves the changes, and tells whether the row and the database have a new time.
        let edits = |content: &mut DatabaseContent, changes: Vec<Change>| {
            file.execute("UPDATE page SET edited_at = 0", ()).unwrap();
            content.apply(changes.clone());
            block_on(databases.save(id, changes, Vec::new())).unwrap();
            [row.id(), id].map(|page| block_on(pages.edited(page)).unwrap() > UNIX_EPOCH)
        };
        let (field, changes) = content.add_field(FieldKind::Choice);
        assert_eq!(edits(&mut content, changes), [false, true]);
        let (choice, mut changes) = content.add_choice(field, "New");
        let value = Value::Choices(vec![choice]);
        changes.push(Change::Value(row.id(), field, Some(value)));
        assert_eq!(edits(&mut content, changes), [true, true]);
        let tree = block_on(pages.tree()).unwrap();
        let changes = content.change_kind(&tree, field, FieldKind::Text).changes;
        assert_eq!(edits(&mut content, changes), [false, true]);
        fs::remove_dir_all(folder).unwrap();
    }

    /// A copy of a database shows the same texts, with no id of the first one in it, also in a filter and
    /// in a link to its own rows. A row in the Trash has no copy. A copy of a row keeps its values.
    #[test]
    fn a_copy_works_alone_and_a_copy_of_a_row_keeps_its_values() {
        let (folder, pages, databases) = open();
        let mut sample = Sample::new(8, 5);
        sample.fill();
        let mut content = write(&sample, &pages, &databases);
        let id = content.id();
        let rows = block_on(pages.tree()).unwrap().children(Some(id)).to_vec();
        let (own, mut changes) = content.add_field(FieldKind::Relation(id));
        changes.push(Change::Value(
            rows[0],
            own,
            Some(Value::Pages(vec![rows[1], rows[7]])),
        ));
        let view = content.views()[0].id;
        changes.extend(content.edit_view(view, |view| {
            let sort = |field| Sort {
                field,
                direction: Direction::Ascending,
            };
            view.settings.sorts = vec![sort(own)];
            view.settings.filters = vec![Filter {
                field: own,
                test: FilterTest::Is,
                value: Some(Value::Pages(vec![rows[1]])),
            }];
        }));
        content.apply(changes.clone());
        block_on(databases.save(id, changes, Vec::new())).unwrap();
        block_on(pages.trash(vec![rows[6]])).unwrap();

        let copied = block_on(pages.duplicate(id)).unwrap();
        let (copy, copies) = (copied.page, copied.rows);
        assert!(copy.is_database());
        assert_eq!(copies.len(), 7);
        let tree = block_on(pages.tree()).unwrap();
        let new = block_on(databases.load(copy.id())).unwrap();
        let table = |content: &DatabaseContent| {
            let rows = tree.children(Some(content.id()));
            content.copy(&tree, rows, content.fields())
        };
        assert_eq!(table(&new), table(&content));
        let shown = new.rows(&tree, &new.views()[0]);
        assert_eq!(shown[0].rows, [tree.children(Some(copy.id()))[0]]);
        let ids = |content: &DatabaseContent| -> Vec<Uuid> {
            let fields = content.fields.iter().map(|field| field.id.0);
            fields
                .chain(content.choices.keys().map(|id| id.0))
                .collect()
        };
        assert!(ids(&new).iter().all(|id| !ids(&content).contains(id)));
        assert_eq!(
            new.fields().last().unwrap().kind,
            FieldKind::Relation(copy.id())
        );

        let copied = block_on(pages.duplicate(rows[0])).unwrap();
        let row = copied.page;
        assert_eq!(copied.rows, []);
        // The changes give the content in the memory the values of the copy in the file.
        let saved = block_on(databases.load(id)).unwrap();
        content.apply(copied.values);
        let content = in_order(content);
        assert_eq!(
            content.values.get(&row.id()),
            in_order(saved).values.get(&row.id())
        );
        assert_eq!(content.values.get(&row.id()), content.values.get(&rows[0]));
        assert!(content.value(row.id(), own).is_some());
        fs::remove_dir_all(folder).unwrap();
    }

    /// A save writes the values and the titles together, or nothing. A damaged value and damaged
    /// settings do not stop the load.
    #[test]
    fn a_save_is_whole_and_damage_does_not_stop_a_load() {
        let (folder, pages, databases) = open();
        let id = block_on(databases.create(None)).unwrap().id();
        let row: PageId = block_on(databases.add_row(id, "Old", Vec::new()).1)
            .unwrap()
            .id();
        let mut content = block_on(databases.load(id)).unwrap();
        let (number, changes) = content.add_field(FieldKind::Number);
        content.apply(changes.clone());
        block_on(databases.save(id, changes, Vec::new())).unwrap();
        let gone = content.add_field(FieldKind::Text).0;
        let changes = vec![
            Change::Value(row, number, Some(Value::Number(5.0))),
            Change::Value(row, gone, Some(Value::Text("no field".into()))),
        ];
        let titles = vec![(row, "New".to_owned())];
        assert!(block_on(databases.save(id, changes, titles)).is_err());
        assert_eq!(block_on(databases.load(id)).unwrap(), content);
        assert_eq!(
            block_on(pages.tree()).unwrap().page(row).unwrap().title(),
            "Old"
        );

        // A change that comes from an old copy of the database would take a newer one back.
        let old = content.clone();
        let changes = content.rename_field(number, "Price");
        content.apply(changes.clone());
        block_on(databases.save_known(old.clone(), changes, Vec::new())).unwrap();
        let late = old.move_field(number, Some(old.fields()[0].id));
        let saved = block_on(databases.save_known(old.clone(), late, Vec::new()));
        assert!(matches!(saved, Err(Error::Changed)));
        // The app does its changes first. Another program changed the name of the field at the same time.
        let mut app = old.clone();
        let changes = app.rename_field(number, "Mine");
        let value = Change::Value(row, number, None);
        for (changes, fits) in [(changes, false), (vec![value], true)] {
            let back = app.apply(changes.clone());
            let saved = block_on(databases.save_applied(id, changes, back, Vec::new()));
            assert_eq!(saved.is_ok(), fits);
        }
        // The value does not fit the type that the field has in the file, thus no view would show it.
        let words = Some(Value::Text("words".into()));
        let changes = vec![Change::Value(row, number, words)];
        let back = app.apply(changes.clone());
        let saved = block_on(databases.save_applied(id, changes, back, Vec::new()));
        assert!(matches!(saved, Err(Error::Changed)));
        let added = block_on(databases.add_row_known(old, "x", Vec::new(), Vec::new()));
        assert!(matches!(added, Err(Error::Changed)));
        assert_eq!(block_on(databases.load(id)).unwrap(), content);

        let changes = vec![Change::Value(row, number, Some(Value::Number(5.0)))];
        block_on(databases.save(id, changes, Vec::new())).unwrap();
        let file = rusqlite::Connection::open(folder.join("mind.db")).unwrap();
        file.execute_batch(
            "UPDATE field_value SET value = 'five'; UPDATE database_view SET settings = '{';",
        )
        .unwrap();
        assert_eq!(block_on(databases.load(id)).unwrap(), content);

        // With no view in the file, a table shows the rows, and its first change puts it in the file.
        file.execute_batch("DELETE FROM database_view").unwrap();
        let mut content = block_on(databases.load(id)).unwrap();
        assert_eq!(content.views().len(), 1);
        // A long number is the same after the load, or the next change of the view would fail.
        let filter = Filter {
            field: number,
            test: FilterTest::Is,
            value: Some(Value::Number(123_456_789.123_456_79)),
        };
        let changes = content.edit_view(content.views()[0].id, |view| {
            view.settings.filters.push(filter.clone());
        });
        content.apply(changes.clone());
        block_on(databases.save(id, changes, Vec::new())).unwrap();
        assert_eq!(block_on(databases.load(id)).unwrap(), content);
        fs::remove_dir_all(folder).unwrap();
    }
}
