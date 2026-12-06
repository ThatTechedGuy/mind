//! The file watch of the vault folder with `notify` (PRD S5).
//!
//! An editor that saves one file can cause many file system events: a create, some writes, and
//! a rename. This module collects the events until the folder is quiet for a short time. Then it
//! gives one event for each path. The state of the path on disk selects the event, because each
//! backend reports the same change with different event kinds.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use notify::{Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};

use crate::contract::file_watch::{VaultFileEvent, VaultFileWatcher};
use crate::contract::paths::VaultPath;

/// The time with no file system event after which the watcher gives its events.
///
/// A save of an editor is complete in a few milliseconds. A longer time makes external edits
/// show late. Two saves with a longer gap between them give two events. Under disk load, the
/// file system can stop one save for approximately 100 ms.
const QUIET_PERIOD: Duration = Duration::from_millis(100);

/// The maximum time that the watcher collects events before it gives them.
///
/// A long series of changes, for example from sync, then does not hold back all events.
const MAX_COLLECT_TIME: Duration = Duration::from_millis(500);

/// The folder of the Git history. Its files are not vault content, and each auto-commit changes
/// them.
const GIT_FOLDER_NAME: &str = ".git";

/// The receiver of the raw events of `notify`.
type RawEventReceiver = mpsc::Receiver<notify::Result<Event>>;

/// Watches the vault folder with the file system events of the operating system.
#[derive(Debug)]
pub struct NotifyVaultFileWatcher {
    /// The vault folder without symbolic links, because FSEvents reports such paths.
    vault_folder: PathBuf,
    raw_events: RawEventReceiver,
    ready_events: VecDeque<VaultFileEvent>,
}

/// Keeps the watch of the vault folder on. Drop it or call [`VaultWatchStop::stop`] to stop the
/// watch.
#[derive(Debug)]
pub struct VaultWatchStop {
    watcher: RecommendedWatcher,
}

impl VaultWatchStop {
    /// Stops the watch. Then [`VaultFileWatcher::wait_for_file_event`] returns `None`.
    pub fn stop(self) {
        drop(self.watcher);
    }
}

impl NotifyVaultFileWatcher {
    /// Starts the watch of `vault_folder` and all folders below it.
    ///
    /// Give the watcher to a background thread. Keep the stop value on the thread that stops the
    /// watch.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder is not on disk, or if the operating system refuses the
    /// watch.
    pub fn start(vault_folder: &Path) -> notify::Result<(Self, VaultWatchStop)> {
        let vault_folder = fs::canonicalize(vault_folder)?;
        let (sender, raw_events) = mpsc::channel();
        // Access events tell of reads, not of changes.
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        let mut watcher = RecommendedWatcher::new(sender, config)?;
        watcher.watch(&vault_folder, RecursiveMode::Recursive)?;
        let file_watcher = Self::new(vault_folder, raw_events);
        Ok((file_watcher, VaultWatchStop { watcher }))
    }

    /// Makes a watcher that reads the raw events of `vault_folder` from `raw_events`.
    fn new(vault_folder: PathBuf, raw_events: RawEventReceiver) -> Self {
        Self {
            vault_folder,
            raw_events,
            ready_events: VecDeque::new(),
        }
    }

    /// Collects the paths of the events until the folder is quiet, in the order of their first
    /// event.
    ///
    /// Returns `None` if the watch stops before the first event.
    fn collect_changed_paths(&self) -> Option<Vec<VaultPath>> {
        let mut changed_paths = ChangedPaths::default();
        let first_event = self.raw_events.recv().ok()?;
        changed_paths.add_event(&self.vault_folder, first_event);
        let collect_end = Instant::now() + MAX_COLLECT_TIME;
        loop {
            let wait_time = QUIET_PERIOD.min(collect_end.saturating_duration_since(Instant::now()));
            match self.raw_events.recv_timeout(wait_time) {
                Ok(event) => changed_paths.add_event(&self.vault_folder, event),
                // After a stop, give the events that the watcher has already received.
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => {
                    break;
                }
            }
        }
        Some(changed_paths.ordered_paths)
    }
}

impl VaultFileWatcher for NotifyVaultFileWatcher {
    fn wait_for_file_event(&mut self) -> Option<VaultFileEvent> {
        while self.ready_events.is_empty() {
            let changed_paths = self.collect_changed_paths()?;
            let events = changed_paths
                .into_iter()
                .map(|path| event_for_path(&self.vault_folder, path));
            self.ready_events.extend(events);
        }
        self.ready_events.pop_front()
    }
}

/// The paths that changed in one quiet period, each one time.
#[derive(Debug, Default)]
struct ChangedPaths {
    ordered_paths: Vec<VaultPath>,
    known_paths: HashSet<VaultPath>,
}

impl ChangedPaths {
    /// Adds the vault paths of one raw event.
    fn add_event(&mut self, vault_folder: &Path, event: notify::Result<Event>) {
        // The contract has no error event. A later change of the same file gives a new event.
        let Ok(event) = event else {
            return;
        };
        if !changes_files(event.kind) {
            return;
        }
        for path in &event.paths {
            let Some(vault_path) = vault_path_from_file_system_path(vault_folder, path) else {
                continue;
            };
            if self.known_paths.insert(vault_path.clone()) {
                self.ordered_paths.push(vault_path);
            }
        }
    }
}

/// Makes the event for a path from the state of the path on disk now.
fn event_for_path(vault_folder: &Path, path: VaultPath) -> VaultFileEvent {
    let file_system_path = path.to_file_system_path(vault_folder);
    match fs::symlink_metadata(file_system_path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => VaultFileEvent::FileRemoved(path),
        // For other errors, the file can be on disk. The caller reads it and finds the error.
        _ => VaultFileEvent::FileChanged(path),
    }
}

/// Returns `true` for an event kind that can change the content or the name of a file.
fn changes_files(kind: EventKind) -> bool {
    match kind {
        EventKind::Access(_) => false,
        // A change of the permissions or the times does not change the content.
        EventKind::Modify(notify::event::ModifyKind::Metadata(_)) => false,
        EventKind::Any
        | EventKind::Create(_)
        | EventKind::Modify(_)
        | EventKind::Remove(_)
        | EventKind::Other => true,
    }
}

/// Returns the vault path of a file in the vault folder.
///
/// Returns `None` for the vault folder, for a path in the `.git` folder, for a path out of the
/// vault folder, and for a name that is not UTF-8.
fn vault_path_from_file_system_path(vault_folder: &Path, path: &Path) -> Option<VaultPath> {
    let relative_path = path.strip_prefix(vault_folder).ok()?;
    let mut names = Vec::new();
    for component in relative_path.components() {
        let Component::Normal(name) = component else {
            return None;
        };
        names.push(name.to_str()?);
    }
    if names
        .first()
        .is_none_or(|first_name| *first_name == GIT_FOLDER_NAME)
    {
        return None;
    }
    VaultPath::new(&names.join("/")).ok()
}

#[cfg(test)]
mod tests {
    use std::thread;

    use notify::event::{CreateKind, DataChange, ModifyKind, RenameMode};

    use super::*;

    /// The time that a test waits for an event before it fails.
    const EVENT_TIMEOUT: Duration = Duration::from_secs(5);

    /// A vault folder in the system temp folder. The value deletes the folder when it drops.
    struct TestVault {
        folder: PathBuf,
    }

    impl TestVault {
        fn new(test_name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!(
                "mind-core-watch-{test_name}-{}",
                std::process::id()
            ));
            if folder.exists() {
                fs::remove_dir_all(&folder).unwrap();
            }
            fs::create_dir_all(&folder).unwrap();
            Self { folder }
        }
    }

    impl Drop for TestVault {
        fn drop(&mut self) {
            // A folder that stays in the temp folder causes no problem.
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    /// Starts a watch and moves the events of the watcher to a channel.
    ///
    /// Thus a test can wait for an event with a time limit.
    fn start_watch(vault: &TestVault) -> (mpsc::Receiver<VaultFileEvent>, VaultWatchStop) {
        let (mut watcher, stop) = NotifyVaultFileWatcher::start(&vault.folder).unwrap();
        let (sender, events) = mpsc::channel();
        thread::spawn(move || {
            while let Some(event) = watcher.wait_for_file_event() {
                if sender.send(event).is_err() {
                    return;
                }
            }
        });
        (events, stop)
    }

    /// Returns each event until the watcher is quiet for two quiet periods and a margin.
    fn receive_events(events: &mpsc::Receiver<VaultFileEvent>) -> Vec<VaultFileEvent> {
        let mut received = vec![events.recv_timeout(EVENT_TIMEOUT).unwrap()];
        while let Ok(event) = events.recv_timeout(MAX_COLLECT_TIME + QUIET_PERIOD * 2) {
            received.push(event);
        }
        received
    }

    fn changed(path: &str) -> VaultFileEvent {
        VaultFileEvent::FileChanged(VaultPath::new(path).unwrap())
    }

    fn removed(path: &str) -> VaultFileEvent {
        VaultFileEvent::FileRemoved(VaultPath::new(path).unwrap())
    }

    /// The sender of the raw events that a test gives to a watcher.
    type RawEventSender = mpsc::Sender<notify::Result<Event>>;

    /// Makes a watcher that reads the raw events of the test, not of `notify`.
    ///
    /// The test sends all raw events before it waits. Thus the speed of the disk has no effect.
    fn watcher_with_test_events(vault: &TestVault) -> (NotifyVaultFileWatcher, RawEventSender) {
        let (sender, raw_events) = mpsc::channel();
        let watcher = NotifyVaultFileWatcher::new(vault.folder.clone(), raw_events);
        (watcher, sender)
    }

    fn send_raw_event(sender: &RawEventSender, kind: EventKind, vault: &TestVault, path: &str) {
        let event = Event::new(kind).add_path(vault.folder.join(path));
        sender.send(Ok(event)).unwrap();
    }

    const DATA_CHANGE: EventKind = EventKind::Modify(ModifyKind::Data(DataChange::Any));

    #[test]
    fn many_reports_of_one_file_in_the_quiet_period_give_one_event() {
        let vault = TestVault::new("many-reports");
        fs::write(vault.folder.join("Plan.md"), "# Plan\n").unwrap();
        let (mut watcher, sender) = watcher_with_test_events(&vault);
        send_raw_event(
            &sender,
            EventKind::Create(CreateKind::File),
            &vault,
            "Plan.md",
        );
        for _ in 0..40 {
            send_raw_event(&sender, DATA_CHANGE, &vault, "Plan.md");
        }
        assert_eq!(watcher.wait_for_file_event(), Some(changed("Plan.md")));
        drop(sender);
        assert_eq!(watcher.wait_for_file_event(), None);
    }

    #[test]
    fn save_through_a_temporary_file_gives_one_event_for_the_page() {
        let vault = TestVault::new("temporary-file-save");
        fs::write(vault.folder.join("Plan.md"), "# Plan\n\nNew text.\n").unwrap();
        let (mut watcher, sender) = watcher_with_test_events(&vault);
        // These are the reports of inotify when an editor writes a temporary file and renames
        // it over the old file.
        let renamed_from = EventKind::Modify(ModifyKind::Name(RenameMode::From));
        let renamed_to = EventKind::Modify(ModifyKind::Name(RenameMode::To));
        send_raw_event(
            &sender,
            EventKind::Create(CreateKind::File),
            &vault,
            ".Plan.md.tmp",
        );
        send_raw_event(&sender, DATA_CHANGE, &vault, ".Plan.md.tmp");
        send_raw_event(&sender, DATA_CHANGE, &vault, ".Plan.md.tmp");
        send_raw_event(&sender, renamed_from, &vault, ".Plan.md.tmp");
        send_raw_event(&sender, renamed_to, &vault, "Plan.md");
        assert_eq!(watcher.wait_for_file_event(), Some(removed(".Plan.md.tmp")));
        assert_eq!(watcher.wait_for_file_event(), Some(changed("Plan.md")));
        drop(sender);
        assert_eq!(watcher.wait_for_file_event(), None);
    }

    #[test]
    fn report_after_the_quiet_period_gives_a_new_event() {
        let vault = TestVault::new("two-quiet-periods");
        fs::write(vault.folder.join("Plan.md"), "# Plan\n").unwrap();
        let (mut watcher, sender) = watcher_with_test_events(&vault);
        send_raw_event(&sender, DATA_CHANGE, &vault, "Plan.md");
        assert_eq!(watcher.wait_for_file_event(), Some(changed("Plan.md")));
        send_raw_event(&sender, DATA_CHANGE, &vault, "Plan.md");
        assert_eq!(watcher.wait_for_file_event(), Some(changed("Plan.md")));
    }

    #[test]
    fn one_save_gives_one_event() {
        let vault = TestVault::new("one-save");
        let (events, _stop) = start_watch(&vault);
        // inotify reports a create and one or more data changes for this write.
        fs::write(vault.folder.join("Plan.md"), "# Plan\n\nNew text.\n").unwrap();
        assert_eq!(receive_events(&events), [changed("Plan.md")]);
    }

    #[test]
    fn rename_of_a_temporary_file_over_a_page_gives_one_event_for_each_path() {
        let vault = TestVault::new("rename-over");
        let page = vault.folder.join("Plan.md");
        fs::write(&page, "# Plan\n").unwrap();
        let temporary_file = vault.folder.join(".Plan.md.tmp");
        fs::write(&temporary_file, "# Plan\n\nNew text.\n").unwrap();
        let (events, _stop) = start_watch(&vault);
        // The rename is one operation. The disk can stop an editor between its write and its
        // rename, thus a test of the two steps cannot expect one batch.
        fs::rename(&temporary_file, &page).unwrap();
        assert_eq!(
            receive_events(&events),
            [removed(".Plan.md.tmp"), changed("Plan.md")]
        );
    }

    #[test]
    fn rename_gives_the_old_path_as_removed_and_the_new_path_as_changed() {
        let vault = TestVault::new("rename");
        fs::create_dir(vault.folder.join("Projects")).unwrap();
        fs::write(vault.folder.join("Projects/Old.md"), "text\n").unwrap();
        let (events, _stop) = start_watch(&vault);
        fs::rename(
            vault.folder.join("Projects/Old.md"),
            vault.folder.join("Projects/New.md"),
        )
        .unwrap();
        let mut received = receive_events(&events);
        received.sort_by_key(|event| format!("{event:?}"));
        assert_eq!(
            received,
            [changed("Projects/New.md"), removed("Projects/Old.md")]
        );
    }

    #[test]
    fn delete_gives_one_removed_event() {
        let vault = TestVault::new("delete");
        fs::write(vault.folder.join("Old.md"), "text\n").unwrap();
        let (events, _stop) = start_watch(&vault);
        fs::remove_file(vault.folder.join("Old.md")).unwrap();
        assert_eq!(receive_events(&events), [removed("Old.md")]);
    }

    #[test]
    fn changes_in_the_git_folder_give_no_event() {
        let vault = TestVault::new("git-folder");
        fs::create_dir(vault.folder.join(GIT_FOLDER_NAME)).unwrap();
        let (events, _stop) = start_watch(&vault);
        fs::write(vault.folder.join(".git/index"), "index").unwrap();
        fs::write(vault.folder.join("Page.md"), "text\n").unwrap();
        assert_eq!(receive_events(&events), [changed("Page.md")]);
    }

    #[test]
    fn stop_ends_the_wait() {
        let vault = TestVault::new("stop");
        let (events, stop) = start_watch(&vault);
        stop.stop();
        assert_eq!(
            events.recv_timeout(EVENT_TIMEOUT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn path_out_of_the_vault_or_in_the_git_folder_has_no_vault_path() {
        let vault_folder = Path::new("/vault");
        let page = vault_path_from_file_system_path(vault_folder, Path::new("/vault/A/B.md"));
        assert_eq!(page, Some(VaultPath::new("A/B.md").unwrap()));
        for path in ["/vault", "/vault/.git/HEAD", "/other/B.md"] {
            assert_eq!(
                vault_path_from_file_system_path(vault_folder, Path::new(path)),
                None,
                "{path}"
            );
        }
    }
}
