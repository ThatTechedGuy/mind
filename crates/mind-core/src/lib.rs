//! What: This file is responsible for the pages of Mind and their storage.
//! Why: the Mac app, and later the iPhone app and the command line, use the same pages code. It
//! has no UI code, thus each app can use it, and the compiler stops UI code from coming in.
//! How: `Database` owns the database file on its own thread. Each feature folder, `pages`,
//! `people`, `databases`, `assets`, `history`, `settings`, `assistants`, and `sync`, has a service that the
//! apps call, with the SQL of each call. Each call returns a future at once, thus a UI thread never waits
//! for the disk. `markdown` has the Markdown of a note, with no storage.

mod assets;
mod assistants;
mod database;
mod databases;
mod error;
mod history;
pub mod markdown;
mod pages;
mod people;
mod reading;
mod settings;
mod sync;

pub use assets::{Asset, AssetFormat, AssetsService, MAX_ASSET_BYTES};
pub use assistants::{
    Access, AccessMode, AssistantChange, AssistantsService, ChangeId, REQUEST_TIME, Request,
    RequestId, RequestState,
};
pub use database::Database;
pub use databases::{
    Cell, Change, Choice, ChoiceId, DatabaseContent, DatabaseHistory, DatabaseStep,
    DatabasesService, Field, FieldEdit, FieldId, FieldKind, Filter, FilterTest, Layout, Paste,
    PickOption, RowGroup, Sort, Value, View, ViewId, ViewSettings,
};
pub use error::{Error, Result, full_message};
pub use history::{HistoryService, OTHER_DEVICE, PageVersion, VersionId};
pub use pages::{
    DateChoice, DateField, DateRange, Direction, DropSpot, Favourite, FavouritePlace,
    FavouriteRows, FoundLine, HistoryStep, KnownBlock, Page, PageBatch, PageCopy, PageCursor,
    PageId, PageOrder, PagePlace, PageQuery, PageRow, PageStats, PageTree, PagesService, Recency,
    TRASH_DAYS, TabHistory, TrashedPage, TreeRow, Visit, date_time, is_just_now, time_ago,
};
pub use people::{PeopleService, Person, PersonId};
pub use settings::{Setting, SettingsService};
#[cfg(feature = "test-server")]
pub use sync::test_server;
pub use sync::{
    Conflict, Key, Met, Round, SetupCode, Storage, SyncError, SyncLoop, SyncService, SyncState,
    Syncer,
};
