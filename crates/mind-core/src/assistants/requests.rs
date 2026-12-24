//! What: This file is responsible for the questions of the mode "ask". An assistant asks, an open app
//! shows the question, and the user says yes or no.
//! Why: the assistant and the app are two programs, and only the database is common to both.
//! How: `ask` adds a request. An open app gets it with `waiting`, which also notes that the user can see
//! it. When that does not happen soon, Mind is closed. `answer` keeps the answer, and the assistant reads
//! it with `request_state`. The guard then lets one change with this request through. A request that is
//! older than `REQUEST_TIME` goes, such as after the user stopped the assistant.

use std::time::Duration;

use rusqlite::{Connection, OptionalExtension as _};
use uuid::Uuid;

use super::{AssistantsService, Request, RequestId, RequestState};
use crate::{Error, Result, pages::service::now};

/// The time that the user has for the answer.
pub const REQUEST_TIME: Duration = Duration::from_secs(5 * 60);

/// The time of the oldest request that still waits at `now`.
pub(super) fn oldest(now: i64) -> i64 {
    now - REQUEST_TIME.as_millis() as i64
}

impl AssistantsService {
    /// Asks the user for the change that `summary` tells. Only an assistant asks.
    pub fn ask(&self, summary: &str) -> impl Future<Output = Result<RequestId>> + use<> {
        let (summary, author) = (summary.to_owned(), self.db.author());
        // The guard is for the changes of the notes. A request must work before the user allows one.
        self.db.unguarded().write(move |db: &Connection| {
            let author = author.ok_or(Error::NotAllowedYet)?;
            let id = Uuid::now_v7();
            db.prepare_cached(
                "INSERT INTO assistant_request (id, author, summary, made_at) \
                 VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute((id, &*author, summary, now()))?;
            Ok(RequestId(id))
        })
    }

    /// Returns the state of the request `id`.
    pub fn request_state(
        &self,
        id: RequestId,
    ) -> impl Future<Output = Result<RequestState>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let state: Option<(bool, Option<bool>)> = db
                .prepare_cached(
                    "SELECT seen, answer FROM assistant_request WHERE id = ?1 AND made_at >= ?2",
                )?
                .query_row((id.0, oldest(now())), |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            Ok(match state {
                Some((_, Some(true))) => RequestState::Allowed,
                Some((true, None)) => RequestState::Seen,
                Some((false, None)) => RequestState::Sent,
                Some((_, Some(false))) | None => RequestState::Refused,
            })
        })
    }

    /// Takes the request `id` of this assistant back, such as when Mind is closed.
    pub fn take_back(&self, id: RequestId) -> impl Future<Output = Result<()>> + use<> {
        let author = self.db.author();
        self.db.unguarded().write(move |db: &Connection| {
            db.prepare_cached("DELETE FROM assistant_request WHERE id = ?1 AND author = ?2")?
                .execute((id.0, author.as_deref()))?;
            Ok(())
        })
    }

    /// Returns the requests that wait for an answer, the oldest first, and notes that the user sees them.
    /// Only an open app calls it.
    pub fn waiting(&self) -> impl Future<Output = Result<Vec<Request>>> + use<> {
        let by_user = self.db.author().is_none();
        self.db.unguarded().write(move |db: &Connection| {
            if !by_user {
                return Err(Error::OnlyTheUser);
            }
            db.prepare_cached("DELETE FROM assistant_request WHERE made_at < ?1")?
                .execute([oldest(now())])?;
            db.prepare_cached("UPDATE assistant_request SET seen = 1 WHERE seen = 0")?
                .execute([])?;
            let requests = db
                .prepare_cached(
                    "SELECT id, author, summary FROM assistant_request \
                     WHERE answer IS NULL ORDER BY id",
                )?
                .query_map([], |row| {
                    Ok(Request {
                        id: RequestId(row.get(0)?),
                        author: row.get(1)?,
                        summary: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(requests)
        })
    }

    /// Keeps the answer of the user to the request `id`. Only the user answers.
    pub fn answer(&self, id: RequestId, yes: bool) -> impl Future<Output = Result<()>> + use<> {
        let by_user = self.db.author().is_none();
        self.db.unguarded().write(move |db: &Connection| {
            if !by_user {
                return Err(Error::OnlyTheUser);
            }
            db.prepare_cached("UPDATE assistant_request SET answer = ?2 WHERE id = ?1")?
                .execute((id.0, yes))?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use mind_editor::{Block, Document};
    use uuid::Uuid;

    use crate::{
        Access, AccessMode, AssistantsService, Database, Error, PagesService, RequestState,
    };

    /// The app and the `mind` command each open the file. In the mode "ask", the command asks, and the app
    /// sees the question, the answer lets one change through, and the app gets the news and the marks. An
    /// assistant cannot answer its own question.
    #[test]
    fn an_app_and_a_command_talk_through_the_file() {
        let folder = env::temp_dir().join(format!("mind-requests-{}", Uuid::now_v7()));
        let app = Database::open(folder.join("mind.db")).unwrap();
        let command = Database::open(folder.join("mind.db")).unwrap().by("Amp");
        let (user, theirs) = (
            AssistantsService::new(&app),
            AssistantsService::new(&command),
        );
        let pages = PagesService::new(&app);
        let id = block_on(pages.add("Plan", vec!["one".into(), "two".into()])).unwrap();
        let ask = Access {
            mode: AccessMode::Ask,
            pages: None,
        };
        block_on(user.set_access(ask)).unwrap();
        let version = || block_on(app.outside_changes()).unwrap();
        let first = version();
        block_on(pages.rename(id, "Plans")).unwrap();
        assert_eq!(version(), first, "a change of the app is not from outside");

        let state = |id| block_on(theirs.request_state(id)).unwrap();
        let [no, yes, old] = ["a", "b", "c"].map(|text| block_on(theirs.ask(text)).unwrap());
        assert_ne!(version(), first);
        assert_eq!(state(no), RequestState::Sent);
        assert!(matches!(
            block_on(theirs.answer(no, true)),
            Err(Error::OnlyTheUser)
        ));
        assert!(matches!(
            block_on(theirs.waiting()),
            Err(Error::OnlyTheUser)
        ));
        let file = rusqlite::Connection::open(folder.join("mind.db")).unwrap();
        file.execute(
            "UPDATE assistant_request SET made_at = made_at - 300001 WHERE id = ?1",
            [old.0],
        )
        .unwrap();
        assert_eq!(state(old), RequestState::Refused);
        // An assistant cannot take the question of another one back.
        let other = AssistantsService::new(&app.by("Claude Code"));
        block_on(other.take_back(yes)).unwrap();
        assert_eq!(state(yes), RequestState::Sent);
        let waiting = block_on(user.waiting()).unwrap();
        let shown: Vec<_> = waiting
            .iter()
            .map(|r| (r.id, &*r.author, &*r.summary))
            .collect();
        assert_eq!(shown, [(no, "Amp", "a"), (yes, "Amp", "b")]);
        assert_eq!(state(yes), RequestState::Seen);
        block_on(user.answer(no, false)).unwrap();
        block_on(user.answer(yes, true)).unwrap();
        assert_eq!(
            [no, yes].map(state),
            [RequestState::Refused, RequestState::Allowed]
        );
        assert_eq!(block_on(user.waiting()).unwrap(), []);

        let last = block_on(user.last_change()).unwrap();
        assert_eq!(last, None);
        let (_, text) = block_on(pages.open(id)).unwrap();
        let mut blocks = text.blocks().to_vec();
        blocks[1] = Block::new(blocks[1].id(), "2".into());
        let changed = blocks[1].id();
        let save = |request| {
            let pages = PagesService::new(&command.with_request(request));
            block_on(pages.save_changes(id, &Document::new(blocks.clone()), vec![changed]))
        };
        assert!(matches!(save(no), Err(Error::NotAllowedYet)));
        save(yes).unwrap();
        let news = block_on(user.changes_after(last)).unwrap();
        assert_eq!(
            (news.len(), &*news[0].author, &news[0].pages),
            (1, "Amp", &vec![id])
        );
        assert_eq!(block_on(user.changes_after(Some(news[0].id))).unwrap(), []);
        let marks = || block_on(user.marks(id)).unwrap();
        assert_eq!(
            marks().into_iter().collect::<Vec<_>>(),
            [(changed, "Amp".to_owned())]
        );
        assert!(matches!(
            block_on(theirs.seen(vec![changed])),
            Err(Error::OnlyTheUser)
        ));
        assert_eq!(marks().len(), 1);
        block_on(user.seen(vec![changed])).unwrap();
        assert!(marks().is_empty());
        fs::remove_dir_all(folder).unwrap();
    }
}
