//! What: This file is responsible for the notes that the actions read and change. It opens the file of the
//! notes for one assistant, and asks the user before a change when the user wants that.
//! Why: each action must keep the access of the user in the same way. The core refuses a change with no
//! yes of the user, and this file gets that yes.
//! How: `change` tries the change first. In the mode "ask", the core does all its checks and then refuses,
//! thus the user sees a question only for a change that works. The open app shows the question, and this
//! file looks for the answer some times each second.

use std::{
    env,
    fmt::{self, Display},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use futures_executor::block_on;
use mind_core::{
    AssistantsService, Database, Error, Page, PageId, PageTree, PagesService, RequestState,
    full_message,
};

/// The time that an open app has to show a question. It looks for one each 250 ms.
const APP_TIME: Duration = Duration::from_secs(5);

/// The time between two looks for the answer of the user.
const LOOK: Duration = Duration::from_millis(100);

/// A result of an action.
pub type Result<T> = std::result::Result<T, Failure>;

/// Why an action failed, as a text for the assistant.
#[derive(Debug)]
pub struct Failure(String);

impl Failure {
    /// A failure with the text `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self(full_message(&error))
    }
}

/// The notes, for one assistant.
pub struct Mind<'a> {
    db: Database,
    /// Whether the assistant no longer waits for the answer.
    stopped: &'a dyn Fn() -> bool,
}

impl<'a> Mind<'a> {
    /// Opens the notes of the user for the assistant `author`.
    pub fn open(author: &str, stopped: &'a dyn Fn() -> bool) -> Result<Self> {
        let home = env::var_os("HOME").ok_or_else(|| Failure::new("HOME is not set"))?;
        let file = Database::file_of(&PathBuf::from(home));
        // `Database::open` would make an empty file, such as for a wrong HOME.
        if !file.exists() {
            let place = file.display();
            return Err(Failure::new(format!(
                "there are no notes at {place}. Open Mind one time first"
            )));
        }
        Ok(Self {
            db: Database::open(file)?.by(author),
            stopped,
        })
    }

    /// The database, for a service that only reads.
    pub fn db(&self) -> &Database {
        &self.db
    }

    /// The pages, to read them.
    pub fn pages(&self) -> PagesService {
        PagesService::new(&self.db)
    }

    /// The tree of the pages that are not in the Trash.
    pub fn tree(&self) -> Result<PageTree> {
        Ok(block_on(self.pages().tree())?)
    }

    /// Does the change `job`, which `summary` tells the user, such as "Move “Plan” to the Trash". `job` can
    /// run two times, but only one of them writes.
    pub fn change<T, F>(&self, summary: &str, job: impl Fn(&Database) -> F) -> Result<T>
    where
        F: Future<Output = mind_core::Result<T>>,
    {
        if (self.stopped)() {
            return Err(Error::Refused.into());
        }
        match block_on(job(&self.db)) {
            Err(Error::NotAllowedYet) => {}
            answer => return Ok(answer?),
        }
        let assistants = AssistantsService::new(&self.db);
        let request = block_on(assistants.ask(summary))?;
        let asked = Instant::now();
        loop {
            let problem = match block_on(assistants.request_state(request))? {
                RequestState::Allowed => {
                    return Ok(block_on(job(&self.db.with_request(request)))?);
                }
                RequestState::Refused => return Err(Error::Refused.into()),
                RequestState::Sent if asked.elapsed() > APP_TIME => Some(Error::MindIsClosed),
                _ if (self.stopped)() => Some(Error::Refused),
                RequestState::Sent | RequestState::Seen => None,
            };
            if let Some(problem) = problem {
                block_on(assistants.take_back(request))?;
                return Err(problem.into());
            }
            thread::sleep(LOOK);
        }
    }

    /// Gives the links to a renamed page its new title. It follows from a change, thus it needs no yes.
    pub fn update_links(&self) -> Result<()> {
        Ok(block_on(self.pages().update_links(Vec::new()))?)
    }
}

/// The page `id` of `tree`.
pub fn page_of(tree: &PageTree, id: PageId) -> Result<&Page> {
    tree.page(id)
        .ok_or_else(|| Failure::new("no page has this id, or the page is in the Trash"))
}

/// The title of `page` as the app shows it.
pub fn title(page: &Page) -> &str {
    match page.title() {
        "" => "Untitled",
        title => title,
    }
}
