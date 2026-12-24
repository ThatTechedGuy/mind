//! What: This file is responsible for the notes that the actions read and change. It opens the file of the
//! notes for one assistant, and asks the user before a change when the user wants that.
//! Why: each action must keep the access of the user in the same way. The core refuses a change with no
//! yes of the user, and this file gets that yes.
//! How: `change` tries the change first. In the mode "ask", the core does all its checks and then refuses,
//! thus the user sees a question only for a change that works. `ask` has the question. After a yes, the
//! action starts again from the notes of now. The yes counts only when its question is still the same, and
//! also the text or the values that the change takes away: a question shows only the start of a long text.

use std::{
    cell::RefCell,
    env,
    fmt::{self, Display},
    hash::{DefaultHasher, Hash, Hasher as _},
    path::PathBuf,
};

use futures_executor::block_on;
use mind_core::{Database, Error, Page, PageId, PageTree, PagesService, full_message};

use crate::ask::Question;

/// A result of an action.
pub type Result<T> = std::result::Result<T, Failure>;

/// Why an action failed, as a text for the assistant.
#[derive(Debug)]
pub struct Failure {
    message: String,
    /// Whether the same action can work now: the notes changed during it, or the user said yes.
    pub again: bool,
}

impl Failure {
    /// A failure with the text `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            again: false,
        }
    }
}

impl Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self {
            message: full_message(&error),
            again: matches!(error, Error::Changed),
        }
    }
}

/// The notes, for one assistant.
pub struct Mind<'a> {
    db: Database,
    /// Whether the assistant no longer waits for the answer.
    stopped: &'a dyn Fn() -> bool,
    /// The question to which the user said yes, and the hash of its text and of what its change takes away.
    question: RefCell<Option<(Question, u64)>>,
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
            question: RefCell::default(),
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

    /// Does the change `job`, which `summary` tells the user, such as "Move “Plan” to the Trash". An action
    /// makes one change. `lost` is all that the change takes away and that `summary` can cut, such as the old
    /// text. After the yes of the user, this fails with `again`, and the action calls it one more time.
    pub fn change<T, F>(
        &self,
        summary: &str,
        lost: impl Hash,
        job: impl FnOnce(&Database) -> F,
    ) -> Result<T>
    where
        F: Future<Output = mind_core::Result<T>>,
    {
        let db = self.db.with_summary(summary);
        let mut hasher = DefaultHasher::new();
        (summary, lost).hash(&mut hasher);
        let asked = hasher.finish();
        if let Some((question, was_asked)) = &*self.question.borrow() {
            // The user changed something that goes. The assistant must look at it and ask again.
            if *was_asked != asked {
                return Err(Failure::new(full_message(&Error::Changed)));
            }
            return Ok(block_on(job(&db.with_request(question.id)))?);
        }
        match block_on(job(&db)) {
            Err(Error::NotAllowedYet) => {}
            answer => return Ok(answer?),
        }
        let question = Question::ask(&db, summary, self.stopped)?;
        self.question.replace(Some((question, asked)));
        Err(Failure {
            again: true,
            ..Error::NotAllowedYet.into()
        })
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
