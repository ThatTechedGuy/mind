//! Tests of the write path: one writer, two writers, four processes, and a process that stops.

use std::cell::Cell;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use mind_core::contract::agent_changes::AgentChangeLog;
use mind_core::contract::authors::{AgentName, Author, AuthorTag};
use mind_core::contract::page_merge::{PageMergeResult, PageTextMerger};
use mind_core::contract::paths::{PagePath, VaultPath};
use mind_core::contract::timestamp::Timestamp;
use mind_core::contract::vault_file_error::VaultFileProblem;
use mind_core::contract::vault_writes::{PageWriteResult, VaultWriter};
use mind_core::state::{self, AgentChangeTable};
use mind_core::write::{TEMPORARY_FILE_NAME_START, VaultFolderWriter};

/// The environment variable that gives the test folder to a child process.
const TEST_FOLDER_VARIABLE: &str = "MIND_WRITE_TEST_FOLDER";

/// The environment variable that gives the name of its writer to a child process.
const WRITER_NAME_VARIABLE: &str = "MIND_WRITE_TEST_WRITER";

/// The number of lines that each child process adds to the shared page.
const LINES_OF_EACH_PROCESS: usize = 100;

/// The writers of the test with four processes. A name that starts with `Agent` is an agent.
const PROCESS_WRITER_NAMES: [&str; 4] = ["Agent A", "Agent B", "User C", "User D"];

/// The start of the output line that gives the number of merged write operations of a child.
const MERGED_WRITES_LINE_START: &str = "merged_writes=";

/// A merge for tests. It can merge only two sides that added lines at the end of the base.
///
/// The merged text has the added lines of the local side first.
struct AppendedLinesMerger;

impl PageTextMerger for AppendedLinesMerger {
    fn merge_page_texts(
        &self,
        base_text: &str,
        local_text: &str,
        remote_text: &str,
    ) -> PageMergeResult {
        let local_lines = local_text.strip_prefix(base_text);
        let remote_lines = remote_text.strip_prefix(base_text);
        match (local_lines, remote_lines) {
            (Some(_), Some(remote_lines)) => {
                PageMergeResult::Merged(format!("{local_text}{remote_lines}"))
            }
            _ => PageMergeResult::Conflict,
        }
    }
}

/// A merge for tests that also is an external editor: during each merge, it writes one more
/// line to the page file, without the write path. It stops after `edit_limit` edits.
struct ExternalEditorMerger {
    page_file: PathBuf,
    edit_limit: usize,
    edit_count: Cell<usize>,
}

impl PageTextMerger for ExternalEditorMerger {
    fn merge_page_texts(
        &self,
        base_text: &str,
        local_text: &str,
        remote_text: &str,
    ) -> PageMergeResult {
        if self.edit_count.get() < self.edit_limit {
            self.edit_count.set(self.edit_count.get() + 1);
            let edited_text = format!("{local_text}external edit {}\n", self.edit_count.get());
            fs::write(&self.page_file, edited_text).unwrap();
        }
        AppendedLinesMerger.merge_page_texts(base_text, local_text, remote_text)
    }
}

/// A test folder with a vault folder and a `state.db` file.
///
/// The value deletes the folder when it drops.
struct TestVault {
    test_folder: PathBuf,
}

impl TestVault {
    /// Makes an empty vault. Give each test a different `name`.
    fn new(name: &str) -> Self {
        let test_folder = env::temp_dir().join(format!("mind-core-write-{name}-{}", process::id()));
        if test_folder.exists() {
            fs::remove_dir_all(&test_folder).unwrap();
        }
        fs::create_dir_all(test_folder.join("vault")).unwrap();
        Self { test_folder }
    }

    fn vault_folder(&self) -> PathBuf {
        self.test_folder.join("vault")
    }

    fn file(&self, vault_path: &str) -> PathBuf {
        VaultPath::new(vault_path)
            .unwrap()
            .to_file_system_path(&self.vault_folder())
    }

    fn read_text(&self, vault_path: &str) -> String {
        fs::read_to_string(self.file(vault_path)).unwrap()
    }

    fn writer(&self) -> VaultFolderWriter<AppendedLinesMerger> {
        open_writer(&self.test_folder, AppendedLinesMerger)
    }

    fn agent_change_table(&self) -> AgentChangeTable {
        AgentChangeTable::new(open_test_state_database(&self.test_folder))
    }

    /// Returns the name of each file in the vault folder, sorted. It does not read child
    /// folders.
    fn top_level_file_names(&self) -> Vec<String> {
        let mut file_names: Vec<String> = fs::read_dir(self.vault_folder())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        file_names.sort();
        file_names
    }
}

impl Drop for TestVault {
    fn drop(&mut self) {
        // A folder that stays in the temp folder causes no problem. Thus the error has no use.
        let _ = fs::remove_dir_all(&self.test_folder);
    }
}

fn open_test_state_database(test_folder: &Path) -> rusqlite::Connection {
    state::open_state_database(&test_folder.join("state.db")).unwrap()
}

fn open_writer<Merger: PageTextMerger>(
    test_folder: &Path,
    page_text_merger: Merger,
) -> VaultFolderWriter<Merger> {
    VaultFolderWriter::new(
        test_folder.join("vault"),
        open_test_state_database(test_folder),
        page_text_merger,
    )
}

fn page(path: &str) -> PagePath {
    PagePath::new(path).unwrap()
}

fn user_tag() -> AuthorTag {
    AuthorTag::new(Author::User, Timestamp::from_unix_milliseconds(1_000))
}

fn agent_tag(agent_name: &str) -> AuthorTag {
    AuthorTag::new(
        Author::Agent(AgentName::new(agent_name)),
        Timestamp::from_unix_milliseconds(2_000),
    )
}

#[test]
fn new_page_gets_the_text_and_an_agent_gets_a_row() {
    let vault = TestVault::new("new-page");
    let mut writer = vault.writer();

    let write_result = writer
        .write_page_text(
            &page("Projects/Plan.md"),
            None,
            "# Plan\n",
            &agent_tag("Amp"),
        )
        .unwrap();

    assert_eq!(write_result, PageWriteResult::Written);
    assert_eq!(vault.read_text("Projects/Plan.md"), "# Plan\n");
    let agent_changes = vault
        .agent_change_table()
        .list_agent_changes(&page("Projects/Plan.md"))
        .unwrap();
    assert_eq!(agent_changes.len(), 1);
    assert_eq!(agent_changes[0].text_before(), None);
    assert_eq!(agent_changes[0].text_after(), "# Plan\n");
    assert_eq!(agent_changes[0].author_tag(), &agent_tag("Amp"));
}

#[test]
fn new_page_fails_when_the_vault_has_the_page() {
    let vault = TestVault::new("name-in-use");
    fs::write(vault.file("Plan.md"), "the text of the user\n").unwrap();
    let mut writer = vault.writer();

    let error = writer
        .write_page_text(&page("Plan.md"), None, "new\n", &agent_tag("Amp"))
        .unwrap_err();

    assert_eq!(error.problem(), VaultFileProblem::NameInUse);
    assert_eq!(vault.read_text("Plan.md"), "the text of the user\n");
    assert_eq!(vault.top_level_file_names(), ["Plan.md"]);
    let agent_changes = vault.agent_change_table();
    assert!(
        agent_changes
            .list_agent_changes(&page("Plan.md"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn changed_page_fails_when_the_vault_does_not_have_the_page() {
    let vault = TestVault::new("not-found");
    let mut writer = vault.writer();

    let error = writer
        .write_page_text(&page("Plan.md"), Some("old\n"), "new\n", &user_tag())
        .unwrap_err();

    assert_eq!(error.problem(), VaultFileProblem::NotFound);
    assert!(vault.top_level_file_names().is_empty());
}

#[test]
fn page_with_the_text_that_the_writer_read_gets_the_new_text() {
    let vault = TestVault::new("written");
    fs::write(vault.file("Plan.md"), "one\n").unwrap();
    let mut writer = vault.writer();

    let write_result = writer
        .write_page_text(&page("Plan.md"), Some("one\n"), "one\ntwo\n", &user_tag())
        .unwrap();

    assert_eq!(write_result, PageWriteResult::Written);
    assert_eq!(vault.read_text("Plan.md"), "one\ntwo\n");
    assert_eq!(vault.top_level_file_names(), ["Plan.md"]);
    // The user is not an agent. Thus the write operation adds no row.
    let agent_changes = vault.agent_change_table();
    assert!(
        agent_changes
            .list_agent_changes(&page("Plan.md"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn change_of_a_different_writer_stays_in_the_merged_page() {
    let vault = TestVault::new("merged");
    fs::write(vault.file("Plan.md"), "one\n").unwrap();
    let mut app_writer = vault.writer();
    let mut agent_writer = vault.writer();

    // The app and the agent read the same text. The app writes first.
    app_writer
        .write_page_text(
            &page("Plan.md"),
            Some("one\n"),
            "one\nfrom the app\n",
            &user_tag(),
        )
        .unwrap();
    let write_result = agent_writer
        .write_page_text(
            &page("Plan.md"),
            Some("one\n"),
            "one\nfrom the agent\n",
            &agent_tag("Amp"),
        )
        .unwrap();

    let merged_text = "one\nfrom the app\nfrom the agent\n";
    assert_eq!(
        write_result,
        PageWriteResult::Merged {
            merged_text: merged_text.to_owned()
        }
    );
    assert_eq!(vault.read_text("Plan.md"), merged_text);
    // The row has the text that was on the disk, not the text that the agent read. Thus an
    // undo of the agent change keeps the line of the app.
    let agent_changes = vault
        .agent_change_table()
        .list_agent_changes(&page("Plan.md"))
        .unwrap();
    assert_eq!(agent_changes.len(), 1);
    assert_eq!(agent_changes[0].text_before(), Some("one\nfrom the app\n"));
    assert_eq!(agent_changes[0].text_after(), merged_text);
}

#[test]
fn change_of_an_external_editor_stays_in_the_merged_page() {
    let vault = TestVault::new("external-editor");
    let mut writer = vault.writer();
    writer
        .write_page_text(&page("Plan.md"), None, "one\n", &user_tag())
        .unwrap();
    // An external editor does not use the write path.
    fs::write(vault.file("Plan.md"), "one\nfrom the editor\n").unwrap();

    let write_result = writer
        .write_page_text(
            &page("Plan.md"),
            Some("one\n"),
            "one\nfrom the app\n",
            &user_tag(),
        )
        .unwrap();

    let merged_text = "one\nfrom the editor\nfrom the app\n";
    assert_eq!(
        write_result,
        PageWriteResult::Merged {
            merged_text: merged_text.to_owned()
        }
    );
    assert_eq!(vault.read_text("Plan.md"), merged_text);
}

#[test]
fn page_that_already_has_the_new_text_gets_no_write_and_no_row() {
    let vault = TestVault::new("same-text");
    fs::write(vault.file("Plan.md"), "one\ntwo\n").unwrap();
    let mut writer = vault.writer();

    let write_result = writer
        .write_page_text(
            &page("Plan.md"),
            Some("one\n"),
            "one\ntwo\n",
            &agent_tag("Amp"),
        )
        .unwrap();

    assert_eq!(write_result, PageWriteResult::Written);
    assert_eq!(vault.read_text("Plan.md"), "one\ntwo\n");
    let agent_changes = vault.agent_change_table();
    assert!(
        agent_changes
            .list_agent_changes(&page("Plan.md"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn failed_merge_keeps_the_page_file_and_writes_a_second_file() {
    let vault = TestVault::new("conflict");
    fs::create_dir_all(vault.file("Projects")).unwrap();
    fs::write(vault.file("Projects/Plan.md"), "the line of the editor\n").unwrap();
    let mut writer = vault.writer();
    let plan = page("Projects/Plan.md");

    // The two sides changed the same line. The test merge cannot merge that.
    let write_result = writer
        .write_page_text(
            &plan,
            Some("one\n"),
            "the line of the agent\n",
            &agent_tag("Amp"),
        )
        .unwrap();

    let first_copy = page("Projects/Plan (conflict).md");
    assert_eq!(
        write_result,
        PageWriteResult::ConflictCopyWritten {
            conflict_copy: first_copy.clone()
        }
    );
    assert_eq!(
        vault.read_text("Projects/Plan.md"),
        "the line of the editor\n"
    );
    assert_eq!(
        vault.read_text("Projects/Plan (conflict).md"),
        "the line of the agent\n"
    );
    // The agent made the second file. Thus the row is on the second file, with no text before.
    let agent_change_table = vault.agent_change_table();
    assert!(
        agent_change_table
            .list_agent_changes(&plan)
            .unwrap()
            .is_empty()
    );
    let copy_changes = agent_change_table.list_agent_changes(&first_copy).unwrap();
    assert_eq!(copy_changes.len(), 1);
    assert_eq!(copy_changes[0].text_before(), None);

    // The same text again gives the same second file, and no new row.
    let same_text_result = writer
        .write_page_text(
            &plan,
            Some("one\n"),
            "the line of the agent\n",
            &agent_tag("Amp"),
        )
        .unwrap();
    assert_eq!(
        same_text_result,
        PageWriteResult::ConflictCopyWritten {
            conflict_copy: first_copy.clone()
        }
    );
    assert_eq!(
        agent_change_table
            .list_agent_changes(&first_copy)
            .unwrap()
            .len(),
        1
    );

    // A different text gets a third file. No file loses its text.
    let other_text_result = writer
        .write_page_text(
            &plan,
            Some("one\n"),
            "a newer line of the agent\n",
            &user_tag(),
        )
        .unwrap();
    assert_eq!(
        other_text_result,
        PageWriteResult::ConflictCopyWritten {
            conflict_copy: page("Projects/Plan (conflict 2).md")
        }
    );
    assert_eq!(
        vault.read_text("Projects/Plan.md"),
        "the line of the editor\n"
    );
    assert_eq!(
        vault.read_text("Projects/Plan (conflict).md"),
        "the line of the agent\n"
    );
    assert_eq!(
        vault.read_text("Projects/Plan (conflict 2).md"),
        "a newer line of the agent\n"
    );
}

#[test]
fn page_file_that_is_not_text_stays_and_the_writer_gets_a_second_file() {
    let vault = TestVault::new("not-text");
    let bytes_that_are_not_text = [0xff, 0xfe, 0x00, 0x41];
    fs::write(vault.file("Plan.md"), bytes_that_are_not_text).unwrap();
    let mut writer = vault.writer();

    let write_result = writer
        .write_page_text(&page("Plan.md"), Some("one\n"), "two\n", &user_tag())
        .unwrap();

    assert_eq!(
        write_result,
        PageWriteResult::ConflictCopyWritten {
            conflict_copy: page("Plan (conflict).md")
        }
    );
    assert_eq!(
        fs::read(vault.file("Plan.md")).unwrap(),
        bytes_that_are_not_text
    );
    assert_eq!(vault.read_text("Plan (conflict).md"), "two\n");
}

#[test]
fn external_edit_during_the_write_operation_stays_in_the_page() {
    let vault = TestVault::new("edit-during-write");
    fs::write(vault.file("Plan.md"), "one\nfrom the editor\n").unwrap();
    let external_editor = ExternalEditorMerger {
        page_file: vault.file("Plan.md"),
        edit_limit: 1,
        edit_count: Cell::new(0),
    };
    let mut writer = open_writer(&vault.test_folder, external_editor);

    let write_result = writer
        .write_page_text(
            &page("Plan.md"),
            Some("one\n"),
            "one\nfrom the agent\n",
            &agent_tag("Amp"),
        )
        .unwrap();

    let merged_text = "one\nfrom the editor\nexternal edit 1\nfrom the agent\n";
    assert_eq!(
        write_result,
        PageWriteResult::Merged {
            merged_text: merged_text.to_owned()
        }
    );
    assert_eq!(vault.read_text("Plan.md"), merged_text);
    assert_eq!(vault.top_level_file_names(), ["Plan.md"]);
    // The first attempt did not change the page. Thus only the second attempt has a row.
    let agent_changes = vault
        .agent_change_table()
        .list_agent_changes(&page("Plan.md"))
        .unwrap();
    assert_eq!(agent_changes.len(), 1);
    assert_eq!(
        agent_changes[0].text_before(),
        Some("one\nfrom the editor\nexternal edit 1\n")
    );
}

#[test]
fn external_edit_during_each_attempt_gives_an_error_and_stays_in_the_page() {
    let vault = TestVault::new("edit-during-each-attempt");
    fs::write(vault.file("Plan.md"), "one\nfrom the editor\n").unwrap();
    let external_editor = ExternalEditorMerger {
        page_file: vault.file("Plan.md"),
        edit_limit: usize::MAX,
        edit_count: Cell::new(0),
    };
    let mut writer = open_writer(&vault.test_folder, external_editor);

    let error = writer
        .write_page_text(
            &page("Plan.md"),
            Some("one\n"),
            "one\nfrom the agent\n",
            &agent_tag("Amp"),
        )
        .unwrap_err();

    assert_eq!(error.problem(), VaultFileProblem::ChangedByOtherWriter);
    assert_eq!(
        vault.read_text("Plan.md"),
        "one\nfrom the editor\nexternal edit 1\nexternal edit 2\nexternal edit 3\n"
    );
    assert_eq!(vault.top_level_file_names(), ["Plan.md"]);
    let agent_changes = vault.agent_change_table();
    assert!(
        agent_changes
            .list_agent_changes(&page("Plan.md"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn failure_of_the_state_database_leaves_the_vault_without_a_change() {
    let vault = TestVault::new("state-database-fails");
    fs::write(vault.file("Plan.md"), "one\n").unwrap();
    let mut writer = vault.writer();
    open_test_state_database(&vault.test_folder)
        .execute_batch("DROP TABLE agent_changes")
        .unwrap();

    let changed_page_error = writer
        .write_page_text(&page("Plan.md"), Some("one\n"), "two\n", &agent_tag("Amp"))
        .unwrap_err();
    let new_page_error = writer
        .write_page_text(&page("New.md"), None, "new\n", &agent_tag("Amp"))
        .unwrap_err();

    assert_eq!(
        changed_page_error.problem(),
        VaultFileProblem::FileSystemFailed
    );
    assert_eq!(new_page_error.problem(), VaultFileProblem::FileSystemFailed);
    assert_eq!(vault.read_text("Plan.md"), "one\n");
    assert_eq!(vault.top_level_file_names(), ["Plan.md"]);
}

#[cfg(unix)]
#[test]
fn page_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let vault = TestVault::new("permissions");
    fs::write(vault.file("Plan.md"), "one\n").unwrap();
    fs::set_permissions(vault.file("Plan.md"), fs::Permissions::from_mode(0o640)).unwrap();
    let mut writer = vault.writer();

    writer
        .write_page_text(&page("Plan.md"), Some("one\n"), "two\n", &user_tag())
        .unwrap();

    let mode = fs::metadata(vault.file("Plan.md"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o640);
}

#[test]
fn vault_file_gets_the_new_content_only_when_it_has_the_content_before() {
    let vault = TestVault::new("vault-file");
    let mut writer = vault.writer();
    let favorites = VaultPath::new(".mind/favorites.yml").unwrap();

    writer
        .write_vault_file(&favorites, None, b"- Plan.md\n")
        .unwrap();
    assert_eq!(vault.read_text(".mind/favorites.yml"), "- Plan.md\n");

    writer
        .write_vault_file(
            &favorites,
            Some(b"- Plan.md\n"),
            b"- Plan.md\n- Journal.md\n",
        )
        .unwrap();
    assert_eq!(
        vault.read_text(".mind/favorites.yml"),
        "- Plan.md\n- Journal.md\n"
    );

    // The file has a different content, the writer thinks that the file is new, or the file is
    // not there. Each case gives the error and changes no file.
    let order_file = VaultPath::new("_order.yml").unwrap();
    let stale_writes: [(&VaultPath, Option<&[u8]>); 3] = [
        (&favorites, Some(b"- Plan.md\n")),
        (&favorites, None),
        (&order_file, Some(b"- Plan\n")),
    ];
    for (file, content_before) in stale_writes {
        let error = writer
            .write_vault_file(file, content_before, b"the stale change\n")
            .unwrap_err();
        assert_eq!(error.problem(), VaultFileProblem::ChangedByOtherWriter);
    }
    assert_eq!(
        vault.read_text(".mind/favorites.yml"),
        "- Plan.md\n- Journal.md\n"
    );
    assert_eq!(vault.top_level_file_names(), [".mind"]);
    let mind_folder_entries = fs::read_dir(vault.file(".mind")).unwrap().count();
    assert_eq!(mind_folder_entries, 1);
}

/// Starts this test program again as a child process that runs one ignored test.
fn spawn_child_test(test_name: &str, test_folder: &Path, writer_name: &str) -> Child {
    Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", test_name, "--nocapture"])
        .env(TEST_FOLDER_VARIABLE, test_folder)
        .env(WRITER_NAME_VARIABLE, writer_name)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

fn child_test_folder() -> PathBuf {
    let test_folder = env::var_os(TEST_FOLDER_VARIABLE)
        .expect("only a parent test starts this test, and it gives the test folder");
    PathBuf::from(test_folder)
}

fn child_writer_tag() -> (String, AuthorTag) {
    let writer_name = env::var(WRITER_NAME_VARIABLE)
        .expect("only a parent test starts this test, and it gives the writer name");
    let author_tag = if writer_name.starts_with("Agent") {
        agent_tag(&writer_name)
    } else {
        user_tag()
    };
    (writer_name, author_tag)
}

fn line_of_process(writer_name: &str, line_number: usize) -> String {
    format!("{writer_name} line {line_number}\n")
}

/// The child process of [`four_processes_write_one_page_and_no_line_is_lost`].
///
/// As the open app does, it reads the page one time. Then each write operation gives the text
/// of the last result as the text before. Thus each write operation of a different process
/// between two of its write operations makes a merge necessary.
#[test]
#[ignore = "the test four_processes_write_one_page_and_no_line_is_lost runs it as a child process"]
fn child_process_adds_lines_to_the_shared_page() {
    let test_folder = child_test_folder();
    let (writer_name, author_tag) = child_writer_tag();
    let mut writer = open_writer(&test_folder, AppendedLinesMerger);
    let shared_page = page("Shared.md");
    let mut known_text = fs::read_to_string(test_folder.join("vault").join("Shared.md")).unwrap();
    // Each process starts to write at the same time.
    while !test_folder.join("start").exists() {
        thread::sleep(Duration::from_millis(1));
    }

    let mut merged_write_count = 0;
    for line_number in 0..LINES_OF_EACH_PROCESS {
        let text_after = format!("{known_text}{}", line_of_process(&writer_name, line_number));
        let write_result = writer
            .write_page_text(&shared_page, Some(&known_text), &text_after, &author_tag)
            .unwrap();
        known_text = match write_result {
            PageWriteResult::Written => text_after,
            PageWriteResult::Merged { merged_text } => {
                merged_write_count += 1;
                merged_text
            }
            PageWriteResult::ConflictCopyWritten { conflict_copy } => {
                panic!("added lines always merge, but the result is {conflict_copy}")
            }
        };
    }
    println!("{MERGED_WRITES_LINE_START}{merged_write_count}");
}

#[test]
fn four_processes_write_one_page_and_no_line_is_lost() {
    let vault = TestVault::new("four-processes");
    vault
        .writer()
        .write_page_text(&page("Shared.md"), None, "start\n", &user_tag())
        .unwrap();

    let child_processes: Vec<Child> = PROCESS_WRITER_NAMES
        .iter()
        .map(|writer_name| {
            spawn_child_test(
                "child_process_adds_lines_to_the_shared_page",
                &vault.test_folder,
                writer_name,
            )
        })
        .collect();
    fs::write(vault.test_folder.join("start"), "").unwrap();
    let mut merged_write_count = 0;
    for child_process in child_processes {
        let output = child_process.wait_with_output().unwrap();
        let standard_output = String::from_utf8(output.stdout).unwrap();
        assert!(output.status.success(), "{standard_output}");
        // libtest writes the name of the test on the same line, before the first output of
        // the test.
        let (_, merged_writes) = standard_output
            .split_once(MERGED_WRITES_LINE_START)
            .expect("the child process writes the number of its merged write operations");
        let merged_writes = merged_writes.lines().next().unwrap();
        merged_write_count += merged_writes.parse::<usize>().unwrap();
    }

    // Without a merge, the processes did not write at the same time, and the test shows nothing.
    assert!(merged_write_count > 0);
    println!("{MERGED_WRITES_LINE_START}{merged_write_count} (the four processes together)");
    let shared_text = vault.read_text("Shared.md");
    let mut found_lines: Vec<&str> = shared_text.lines().collect();
    found_lines.sort_unstable();
    let mut expected_lines = vec![String::from("start")];
    for writer_name in PROCESS_WRITER_NAMES {
        for line_number in 0..LINES_OF_EACH_PROCESS {
            let line = line_of_process(writer_name, line_number);
            expected_lines.push(line.trim_end().to_owned());
        }
    }
    expected_lines.sort_unstable();
    assert_eq!(found_lines, expected_lines);
    assert_eq!(vault.top_level_file_names(), ["Shared.md"]);

    // Each write operation of an agent has one row, and the row adds only the line of that
    // write operation to the text that was on the disk.
    let agent_changes = vault
        .agent_change_table()
        .list_agent_changes(&page("Shared.md"))
        .unwrap();
    assert_eq!(agent_changes.len(), 2 * LINES_OF_EACH_PROCESS);
    for agent_change in &agent_changes {
        let added_text = agent_change
            .text_after()
            .strip_prefix(agent_change.text_before().unwrap())
            .unwrap();
        assert_eq!(added_text.lines().count(), 1);
        let Author::Agent(agent) = agent_change.author_tag().author() else {
            panic!("only an agent has a row");
        };
        assert!(added_text.starts_with(agent.as_str()));
    }
    // The page file has the text of the last row or a newer text of a user.
    let last_agent_text = agent_changes.last().unwrap().text_after();
    assert!(shared_text.starts_with(last_agent_text));
}

/// Returns a complete page text of approximately 2 MB. Each line has `word`.
fn large_page_text(word: &str) -> String {
    format!("a line with the word {word}\n").repeat(80_000)
}

/// The child process of [`page_file_is_complete_after_the_process_stops`]. It writes two large
/// texts in turn until the parent process stops it.
#[test]
#[ignore = "the test page_file_is_complete_after_the_process_stops runs it as a child process"]
fn child_process_writes_large_texts_until_it_stops() {
    let test_folder = child_test_folder();
    let mut writer = open_writer(&test_folder, AppendedLinesMerger);
    let large_page = page("Large.md");
    let texts = [large_page_text("first"), large_page_text("second")];
    let mut text_before = fs::read_to_string(test_folder.join("vault").join("Large.md")).unwrap();
    for text_after in texts.iter().cycle() {
        let write_result = writer
            .write_page_text(
                &large_page,
                Some(&text_before),
                text_after,
                &agent_tag("Amp"),
            )
            .unwrap();
        assert_eq!(write_result, PageWriteResult::Written);
        text_before.clone_from(text_after);
    }
}

#[test]
fn page_file_is_complete_after_the_process_stops() {
    let vault = TestVault::new("process-stops");
    let large_page = page("Large.md");
    let complete_texts = [large_page_text("first"), large_page_text("second")];
    let mut writer = vault.writer();
    writer
        .write_page_text(&large_page, None, &complete_texts[1], &user_tag())
        .unwrap();
    let is_complete_text = |text: &str| complete_texts.iter().any(|complete| complete == text);

    let mut stale_temporary_file_count = 0;
    for round in 0..12_u64 {
        let text_at_start = vault.read_text("Large.md");
        let mut child_process = spawn_child_test(
            "child_process_writes_large_texts_until_it_stops",
            &vault.test_folder,
            "Agent",
        );
        // Wait until the child process writes. Then read during its write operations, and
        // stop it at a time that is different in each round.
        let wait_limit = Instant::now() + Duration::from_secs(30);
        while vault.read_text("Large.md") == text_at_start {
            assert!(
                Instant::now() < wait_limit,
                "the child process does not write"
            );
        }
        let stop_time = Instant::now() + Duration::from_millis(3 + round * 7 % 40);
        while Instant::now() < stop_time {
            assert!(is_complete_text(&vault.read_text("Large.md")));
        }
        child_process.kill().unwrap();
        child_process.wait().unwrap();

        // The page is complete. A file that the stopped process left has the temporary name.
        let text_after_stop = vault.read_text("Large.md");
        assert!(is_complete_text(&text_after_stop));
        for file_name in vault.top_level_file_names() {
            if file_name != "Large.md" {
                assert!(
                    file_name.starts_with(TEMPORARY_FILE_NAME_START),
                    "{file_name}"
                );
                stale_temporary_file_count += 1;
                fs::remove_file(vault.file(&file_name)).unwrap();
            }
        }
        // No lock stays after the stop: the next write operation of this process is quick.
        let write_start = Instant::now();
        let other_text = complete_texts
            .iter()
            .find(|complete| **complete != text_after_stop)
            .unwrap();
        let write_result = writer
            .write_page_text(&large_page, Some(&text_after_stop), other_text, &user_tag())
            .unwrap();
        assert_eq!(write_result, PageWriteResult::Written);
        assert!(write_start.elapsed() < Duration::from_secs(2));
    }
    println!("stale_temporary_files={stale_temporary_file_count} (in 12 stopped processes)");
}
