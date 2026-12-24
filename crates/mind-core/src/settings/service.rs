//! What: This file is responsible for the settings service. The app publishes its settings with it, and an
//! assistant reads and changes them.
//! Why: the settings of the app are in a file that only the app writes. With Mind open, a change must show
//! at once. With Mind closed, the change must wait for the next start.
//! How: `set` keeps the new value with a mark in the column `asked`. The app gets these values with
//! `asked`, applies them, and calls `publish`, which removes the mark.

use rusqlite::{Connection, OptionalExtension as _};

use super::Setting;
use crate::{Database, Error, Result};

/// The settings API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct SettingsService {
    db: Database,
}

impl SettingsService {
    /// Makes the service of the settings in `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Returns the settings, in the order of their names. The list is empty before the first start of the
    /// app.
    pub fn list(&self) -> impl Future<Output = Result<Vec<Setting>>> + use<> {
        self.read("SELECT name, value, choices FROM setting ORDER BY name")
    }

    /// Returns the settings that an assistant changed and that the app did not apply yet.
    pub fn asked(&self) -> impl Future<Output = Result<Vec<Setting>>> + use<> {
        self.read("SELECT name, value, choices FROM setting WHERE asked = 1 ORDER BY name")
    }

    fn read(&self, sql: &'static str) -> impl Future<Output = Result<Vec<Setting>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let settings = db
                .prepare_cached(sql)?
                .query_map([], |row| {
                    let choices: String = row.get(2)?;
                    Ok(Setting {
                        name: row.get(0)?,
                        value: row.get(1)?,
                        choices: choices.lines().map(str::to_owned).collect(),
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(settings)
        })
    }

    /// Replaces the settings with `settings`, those of the app now. A value that an assistant set and that
    /// the app does not have yet stays. Only the app calls it.
    pub fn publish(&self, settings: Vec<Setting>) -> impl Future<Output = Result<()>> + use<> {
        let by_user = self.db.author().is_none();
        self.db.write(move |db: &Connection| {
            if !by_user {
                return Err(Error::OnlyTheUser);
            }
            db.prepare_cached("DELETE FROM setting WHERE asked = 0")?
                .execute([])?;
            let mut add = db.prepare_cached(
                "INSERT INTO setting (name, value, choices) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (name) DO UPDATE SET choices = excluded.choices, \
                 asked = value IS NOT excluded.value",
            )?;
            for setting in settings {
                add.execute((setting.name, setting.value, setting.choices.join("\n")))?;
            }
            Ok(())
        })
    }

    /// Gives the setting `name` the value `value`, for the app to apply.
    pub fn set(&self, name: &str, value: &str) -> impl Future<Output = Result<()>> + use<> {
        let (name, value) = (name.to_owned(), value.to_owned());
        self.db.write(move |db: &Connection| {
            let choices: Option<String> = db
                .prepare_cached("SELECT choices FROM setting WHERE name = ?1")?
                .query_row([&name], |row| row.get(0))
                .optional()?;
            let choices = choices.ok_or(Error::NoSuchSetting)?;
            if !choices.lines().any(|choice| choice == value) {
                return Err(Error::NotAChoice { choices });
            }
            db.prepare_cached("UPDATE setting SET value = ?2, asked = 1 WHERE name = ?1")?
                .execute((name, value))?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, env, fs};

    use futures_executor::block_on;
    use uuid::Uuid;

    use crate::{
        Access, AccessMode, AssistantsService, Database, Error, PeopleService, Setting,
        SettingsService,
    };

    /// An assistant changes only a published setting, to an allowed value, with the access of the user.
    /// The app gets the change one time, and Undo gives the old value to the app in the same way.
    #[test]
    fn an_assistant_changes_a_setting_and_undo_takes_it_back() {
        let folder = env::temp_dir().join(format!("mind-settings-{}", Uuid::now_v7()));
        let db = Database::open(folder.join("mind.db")).unwrap();
        let claude = db.by("Claude Code");
        let (app, theirs) = (SettingsService::new(&db), SettingsService::new(&claude));
        let assistants = AssistantsService::new(&db);
        let mode = |value: &str| Setting {
            name: "theme_mode".into(),
            value: value.into(),
            choices: vec!["light".into(), "dark".into()],
        };
        assert!(matches!(
            block_on(theirs.set("theme_mode", "dark")),
            Err(Error::NoSuchSetting)
        ));
        block_on(app.publish(vec![mode("light")])).unwrap();
        assert!(matches!(
            block_on(theirs.publish(Vec::new())),
            Err(Error::OnlyTheUser)
        ));
        assert!(matches!(
            block_on(theirs.set("theme_mode", "blue")),
            Err(Error::NotAChoice { .. })
        ));
        assert_eq!(block_on(app.asked()).unwrap(), []);

        block_on(theirs.set("theme_mode", "dark")).unwrap();
        // The app did not see the new value yet.
        block_on(app.publish(vec![mode("light")])).unwrap();
        assert_eq!(block_on(app.asked()).unwrap(), [mode("dark")]);
        block_on(app.publish(vec![mode("dark")])).unwrap();
        assert_eq!(block_on(app.asked()).unwrap(), []);
        let change = block_on(assistants.last_change()).unwrap().unwrap();
        block_on(assistants.undo(change)).unwrap();
        assert_eq!(block_on(app.asked()).unwrap(), [mode("light")]);

        // The user changed the setting since, thus Undo does not touch it.
        block_on(theirs.set("theme_mode", "dark")).unwrap();
        let change = block_on(assistants.last_change()).unwrap().unwrap();
        block_on(app.publish(vec![mode("dark")])).unwrap();
        block_on(app.publish(vec![mode("light")])).unwrap();
        block_on(assistants.undo(change)).unwrap();
        assert_eq!(block_on(app.asked()).unwrap(), []);

        let people = PeopleService::new(&claude);
        block_on(people.set_my_name("Ada")).unwrap();
        let change = block_on(assistants.last_change()).unwrap().unwrap();
        block_on(assistants.undo(change)).unwrap();
        assert_eq!(block_on(people.me()).unwrap().name(), "");

        // The settings are in no page.
        let access = Access {
            mode: AccessMode::Free,
            pages: Some(BTreeSet::new()),
        };
        block_on(assistants.set_access(access)).unwrap();
        let answers = [
            block_on(theirs.set("theme_mode", "dark")),
            block_on(people.set_my_name("Ada")),
        ];
        for answer in answers {
            assert!(matches!(answer, Err(Error::OutsideAllowedPages)));
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
