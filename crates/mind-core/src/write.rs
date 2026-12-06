//! The write path: the one way to write a file of the vault (tech plan section 3).
//!
//! One write operation has these steps, in the write transaction of `state.db`:
//!
//! 1. Read the file and compare it with the content that the writer read. For a page with a
//!    different text, merge.
//! 2. Write the new content to a temporary file in the folder of the file.
//! 3. For an agent, add the row of the change to the transaction.
//! 4. Give the temporary file the name of the file, if no other writer changed the file after
//!    step 1.
//! 5. Commit the transaction.
//!
//! A failure before step 4 changes no file of the vault and adds no row.

use std::error::Error;
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::Connection;

use crate::contract::authors::{Author, AuthorTag};
use crate::contract::page_merge::{PageMergeResult, PageTextMerger};
use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::vault_file_error::{VaultFileError, VaultFileProblem};
use crate::contract::vault_writes::{PageWriteResult, VaultWriter};
use crate::state;

/// The start of the name of each temporary file that the write path makes in the vault.
///
/// A write operation that stops can leave one such file. It is not a page. The vault tree, the
/// index, the file watch, and sync must ignore a file with this name.
pub const TEMPORARY_FILE_NAME_START: &str = ".mind-write-";

/// The number of times that one write operation reads the file again, when an external editor
/// changes the file during the write operation.
const WRITE_ATTEMPT_LIMIT: u32 = 3;

/// The largest number in the name of a second file after a failed merge.
const CONFLICT_COPY_NUMBER_LIMIT: u32 = 1000;

/// The number of temporary files that this process made. It makes each name different.
static TEMPORARY_FILE_COUNT: AtomicU64 = AtomicU64::new(0);

/// Writes the files of one vault folder, with the write transaction of `state.db` as the lock.
#[derive(Debug)]
pub struct VaultFolderWriter<Merger> {
    vault_folder: PathBuf,
    state_database: Connection,
    page_text_merger: Merger,
}

impl<Merger: PageTextMerger> VaultFolderWriter<Merger> {
    /// Makes a writer for the vault in `vault_folder`.
    ///
    /// `state_database` is a connection that [`state::open_state_database`] opened. Each writer
    /// of one vault must use the same `state.db` file. If not, they do not share the lock.
    pub fn new(
        vault_folder: PathBuf,
        state_database: Connection,
        page_text_merger: Merger,
    ) -> Self {
        Self {
            vault_folder,
            state_database,
            page_text_merger,
        }
    }

    /// Does one write operation on a page in one write transaction.
    ///
    /// Returns `None` if an external editor changed a file during the write operation. Then
    /// the vault and `state.db` have no change from this call, and the caller tries again.
    fn try_write_page_text(
        &mut self,
        page: &PagePath,
        text_before: Option<&str>,
        text_after: &str,
        author_tag: &AuthorTag,
    ) -> Result<Option<PageWriteResult>, VaultFileError> {
        let page_file = page.as_vault_path();
        let write_transaction = state::begin_write_transaction(&mut self.state_database)
            .map_err(to_write_error(page_file))?;
        let planned_write = match plan_page_write(
            &self.page_text_merger,
            &self.vault_folder,
            page,
            text_before,
            text_after,
        )? {
            PageWritePlan::KeepPageFile(write_result) => return Ok(Some(write_result)),
            PageWritePlan::WritePageFile(planned_write) => planned_write,
        };

        let target_file = planned_write
            .target
            .as_vault_path()
            .to_file_system_path(&self.vault_folder);
        let file_on_disk = planned_write.file_on_disk.as_ref();
        let temporary_file = TemporaryFile::write_beside(
            &target_file,
            planned_write.new_text.as_bytes(),
            file_on_disk.map(|file_on_disk| &file_on_disk.permissions),
        )
        .map_err(to_write_error(page_file))?;
        // The row comes before the change of the file. Thus a failure of `state.db` here
        // leaves the vault without a change.
        if let Author::Agent(agent) = author_tag.author() {
            state::insert_agent_change(
                &write_transaction,
                &planned_write.target,
                agent,
                author_tag.time(),
                file_on_disk.map(|file_on_disk| file_on_disk.text.as_str()),
                &planned_write.new_text,
            )
            .map_err(to_write_error(page_file))?;
        }
        let file_placement = match file_on_disk {
            Some(file_on_disk) => {
                temporary_file.replace_file(&target_file, file_on_disk.text.as_bytes())
            }
            None => temporary_file.link_as_new_file(&target_file),
        }
        .map_err(to_write_error(page_file))?;
        if file_placement == FilePlacement::StoppedByOtherWriter {
            return Ok(None);
        }
        state::commit_write_transaction(write_transaction).map_err(to_write_error(page_file))?;
        Ok(Some(planned_write.write_result))
    }
}

impl<Merger: PageTextMerger> VaultWriter for VaultFolderWriter<Merger> {
    /// When the commit of `state.db` fails after the page file got its new text, the function
    /// returns the error and the page file keeps the new text. Only then, an error does not
    /// mean that the vault has no change.
    ///
    /// After [`PageWriteResult::ConflictCopyWritten`], the writer continues on the second
    /// file. If it writes the same text to the page again, the result is the same second file.
    /// A different text makes one more second file.
    fn write_page_text(
        &mut self,
        page: &PagePath,
        text_before: Option<&str>,
        text_after: &str,
        author_tag: &AuthorTag,
    ) -> Result<PageWriteResult, VaultFileError> {
        for _attempt in 0..WRITE_ATTEMPT_LIMIT {
            let write_result =
                self.try_write_page_text(page, text_before, text_after, author_tag)?;
            if let Some(write_result) = write_result {
                return Ok(write_result);
            }
        }
        Err(VaultFileError::new(
            page.as_vault_path().clone(),
            VaultFileProblem::ChangedByOtherWriter,
        ))
    }

    fn write_vault_file(
        &mut self,
        file: &VaultPath,
        content_before: Option<&[u8]>,
        content_after: &[u8],
    ) -> Result<(), VaultFileError> {
        if file.is_vault_folder() {
            return Err(VaultFileError::new(
                file.clone(),
                VaultFileProblem::NameInUse,
            ));
        }
        let write_transaction = state::begin_write_transaction(&mut self.state_database)
            .map_err(to_write_error(file))?;
        let target_file = file.to_file_system_path(&self.vault_folder);
        let file_on_disk = read_file_if_present(&target_file).map_err(to_write_error(file))?;
        let has_content_before = match (content_before, &file_on_disk) {
            (None, None) => true,
            (Some(content_before), Some(file_on_disk)) => file_on_disk.content == content_before,
            (None, Some(_)) | (Some(_), None) => false,
        };
        if !has_content_before {
            return Err(VaultFileError::new(
                file.clone(),
                VaultFileProblem::ChangedByOtherWriter,
            ));
        }

        let temporary_file = TemporaryFile::write_beside(
            &target_file,
            content_after,
            file_on_disk
                .as_ref()
                .map(|file_on_disk| &file_on_disk.permissions),
        )
        .map_err(to_write_error(file))?;
        let file_placement = match &file_on_disk {
            Some(file_on_disk) => temporary_file.replace_file(&target_file, &file_on_disk.content),
            None => temporary_file.link_as_new_file(&target_file),
        }
        .map_err(to_write_error(file))?;
        if file_placement == FilePlacement::StoppedByOtherWriter {
            return Err(VaultFileError::new(
                file.clone(),
                VaultFileProblem::ChangedByOtherWriter,
            ));
        }
        state::commit_write_transaction(write_transaction).map_err(to_write_error(file))
    }
}

/// What one write operation does with the page files, after it read the page file.
enum PageWritePlan {
    /// The page file already has the correct text. The write operation changes no file.
    KeepPageFile(PageWriteResult),
    /// The write operation writes one file.
    WritePageFile(PlannedPageWrite),
}

/// The one file that a write operation on a page writes.
struct PlannedPageWrite {
    /// The page, or the second file after a failed merge.
    target: PagePath,
    /// The target as the write operation read it. `None` means that the vault must have no
    /// file with the name of the target.
    file_on_disk: Option<PageFileOnDisk>,
    /// The text that the target gets.
    new_text: String,
    /// The result for the writer, when the target has the new text.
    write_result: PageWriteResult,
}

/// A page file as one write operation read it.
struct PageFileOnDisk {
    text: String,
    permissions: Permissions,
}

/// Reads the page file and decides which file the write operation writes.
fn plan_page_write(
    page_text_merger: &impl PageTextMerger,
    vault_folder: &Path,
    page: &PagePath,
    text_before: Option<&str>,
    text_after: &str,
) -> Result<PageWritePlan, VaultFileError> {
    let page_file = page.as_vault_path();
    let file_on_disk = read_file_if_present(&page_file.to_file_system_path(vault_folder))
        .map_err(to_write_error(page_file))?;
    let (text_before, file_on_disk) = match (text_before, file_on_disk) {
        (None, None) => {
            return Ok(PageWritePlan::WritePageFile(PlannedPageWrite {
                target: page.clone(),
                file_on_disk: None,
                new_text: text_after.to_owned(),
                write_result: PageWriteResult::Written,
            }));
        }
        (None, Some(_)) => {
            return Err(VaultFileError::new(
                page_file.clone(),
                VaultFileProblem::NameInUse,
            ));
        }
        (Some(_), None) => {
            return Err(VaultFileError::new(
                page_file.clone(),
                VaultFileProblem::NotFound,
            ));
        }
        (Some(text_before), Some(file_on_disk)) => (text_before, file_on_disk),
    };

    // A file that is not UTF-8 has no text to merge. It stays as it is.
    let Ok(file_text) = String::from_utf8(file_on_disk.content) else {
        return plan_conflict_copy(vault_folder, page, text_after);
    };
    if file_text == text_after {
        return Ok(PageWritePlan::KeepPageFile(PageWriteResult::Written));
    }
    let new_text = if file_text == text_before {
        text_after.to_owned()
    } else {
        match page_text_merger.merge_page_texts(text_before, &file_text, text_after) {
            PageMergeResult::Merged(merged_text) => merged_text,
            PageMergeResult::Conflict => return plan_conflict_copy(vault_folder, page, text_after),
        }
    };
    let write_result = if new_text == text_after {
        PageWriteResult::Written
    } else {
        PageWriteResult::Merged {
            merged_text: new_text.clone(),
        }
    };
    if new_text == file_text {
        return Ok(PageWritePlan::KeepPageFile(write_result));
    }
    Ok(PageWritePlan::WritePageFile(PlannedPageWrite {
        target: page.clone(),
        file_on_disk: Some(PageFileOnDisk {
            text: file_text,
            permissions: file_on_disk.permissions,
        }),
        new_text,
        write_result,
    }))
}

/// Plans the second file for the text of the writer, after a failed merge. The page file keeps
/// the text that is on disk.
fn plan_conflict_copy(
    vault_folder: &Path,
    page: &PagePath,
    text_after: &str,
) -> Result<PageWritePlan, VaultFileError> {
    let page_file = page.as_vault_path();
    for copy_number in 1..=CONFLICT_COPY_NUMBER_LIMIT {
        let conflict_copy = make_conflict_copy_path(page, copy_number);
        let copy_file = conflict_copy
            .as_vault_path()
            .to_file_system_path(vault_folder);
        let copy_on_disk = read_file_if_present(&copy_file).map_err(to_write_error(page_file))?;
        let Some(copy_on_disk) = copy_on_disk else {
            return Ok(PageWritePlan::WritePageFile(PlannedPageWrite {
                target: conflict_copy.clone(),
                file_on_disk: None,
                new_text: text_after.to_owned(),
                write_result: PageWriteResult::ConflictCopyWritten { conflict_copy },
            }));
        };
        // The writer can give the same text again before it reads the result. Then the second
        // file of the first call is the result, and the vault gets no third file.
        if copy_on_disk.content == text_after.as_bytes() {
            return Ok(PageWritePlan::KeepPageFile(
                PageWriteResult::ConflictCopyWritten { conflict_copy },
            ));
        }
    }
    Err(VaultFileError::new(
        page.as_vault_path().clone(),
        VaultFileProblem::NameInUse,
    ))
}

/// Returns the path of a second file of a page: `Title (conflict).md`, then
/// `Title (conflict 2).md`, in the folder of the page.
fn make_conflict_copy_path(page: &PagePath, copy_number: u32) -> PagePath {
    let title = page.title();
    let file_name = if copy_number == 1 {
        format!("{title} (conflict).md")
    } else {
        format!("{title} (conflict {copy_number}).md")
    };
    let conflict_copy = page
        .parent_folder()
        .join(&file_name)
        .expect("a page title with text after it is one name of a vault path");
    PagePath::try_from(conflict_copy).expect("the file name ends in `.md`")
}

/// A file of the vault as one write operation read it.
struct FileOnDisk {
    content: Vec<u8>,
    permissions: Permissions,
}

/// Reads a file. Returns `None` if the folder has no file with that name.
fn read_file_if_present(file: &Path) -> io::Result<Option<FileOnDisk>> {
    let content = match fs::read(file) {
        Ok(content) => content,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let permissions = fs::metadata(file)?.permissions();
    Ok(Some(FileOnDisk {
        content,
        permissions,
    }))
}

/// Tells if a temporary file got the name of its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilePlacement {
    /// The target has the content of the temporary file.
    Placed,
    /// A writer that does not use the write path changed the target first. The target keeps
    /// the content of that writer.
    StoppedByOtherWriter,
}

/// A complete file with a temporary name, in the folder of its target.
///
/// The value removes the temporary name when it drops.
struct TemporaryFile {
    path: PathBuf,
}

impl TemporaryFile {
    /// Writes a complete file with a temporary name in the folder of `target_file`, and makes
    /// that folder if it is not there.
    ///
    /// The function waits until the content is on the disk. Thus the target is complete also
    /// when the device loses power after the file gets the name of the target.
    fn write_beside(
        target_file: &Path,
        content: &[u8],
        permissions: Option<&Permissions>,
    ) -> io::Result<Self> {
        let folder = target_file
            .parent()
            .expect("the path of a file in the vault has a folder");
        fs::create_dir_all(folder)?;
        let (path, mut file) = create_file_with_temporary_name(folder)?;
        let temporary_file = Self { path };
        file.write_all(content)?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions.clone())?;
        }
        file.sync_all()?;
        Ok(temporary_file)
    }

    /// Gives the temporary file the name of `file`, if `file` still has `content_before`.
    ///
    /// The file system changes the name in one step. Thus each reader sees the complete old
    /// content or the complete new content.
    fn replace_file(&self, file: &Path, content_before: &[u8]) -> io::Result<FilePlacement> {
        // The write of the temporary file takes time, and an external editor does not wait for
        // the write transaction. This second read operation finds its change.
        let file_now = read_file_if_present(file)?;
        let is_changed = file_now.is_none_or(|file_now| file_now.content != content_before);
        if is_changed {
            return Ok(FilePlacement::StoppedByOtherWriter);
        }
        fs::rename(&self.path, file)?;
        sync_folder_of(file);
        Ok(FilePlacement::Placed)
    }

    /// Gives the complete content the name of `file`, if the folder has no such name.
    ///
    /// A hard link fails when the name is in use. A change of name does not: it replaces the
    /// file that has the name.
    fn link_as_new_file(&self, file: &Path) -> io::Result<FilePlacement> {
        match fs::hard_link(&self.path, file) {
            Ok(()) => {
                sync_folder_of(file);
                Ok(FilePlacement::Placed)
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                Ok(FilePlacement::StoppedByOtherWriter)
            }
            Err(error) => Err(error),
        }
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        // After a change of name, the temporary name is not there. A temporary file that
        // stays is not a page and loses no text. Thus the error has no use.
        let _ = fs::remove_file(&self.path);
    }
}

/// Asks the file system to put the new name of `file` on the disk.
fn sync_folder_of(file: &Path) {
    let folder = file
        .parent()
        .expect("the path of a file in the vault has a folder");
    // The file is complete with or without this step, and some file systems cannot do it.
    // Thus the error has no use.
    let _ = File::open(folder).and_then(|folder| folder.sync_all());
}

/// Makes an empty file with a name that no other file of the folder has.
fn create_file_with_temporary_name(folder: &Path) -> io::Result<(PathBuf, File)> {
    loop {
        let file_number = TEMPORARY_FILE_COUNT.fetch_add(1, Ordering::Relaxed);
        let file_name = format!("{TEMPORARY_FILE_NAME_START}{}-{file_number}", process::id());
        let path = folder.join(file_name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            // A process with the same ID that stopped can leave a file with this name.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

/// Returns the function that makes the error of a write operation from its cause.
fn to_write_error<Cause>(file: &VaultPath) -> impl FnOnce(Cause) -> VaultFileError
where
    Cause: Error + Send + Sync + 'static,
{
    |cause| VaultFileError::from_file_system_error(file.clone(), Box::new(cause))
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    /// Makes an empty folder in the system temp folder. Give each test a different `name`.
    fn make_test_folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("mind-core-write-unit-{name}-{}", process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).unwrap();
        }
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn list_file_names(folder: &Path) -> Vec<String> {
        let mut file_names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        file_names.sort();
        file_names
    }

    #[test]
    fn conflict_copy_is_in_the_folder_of_the_page() {
        let page = PagePath::new("Projects/Mind v1.0.md").unwrap();
        assert_eq!(
            make_conflict_copy_path(&page, 1).as_str(),
            "Projects/Mind v1.0 (conflict).md"
        );
        assert_eq!(
            make_conflict_copy_path(&page, 2).as_str(),
            "Projects/Mind v1.0 (conflict 2).md"
        );
        let top_level_page = PagePath::new("Journal.md").unwrap();
        assert_eq!(
            make_conflict_copy_path(&top_level_page, 1).as_str(),
            "Journal (conflict).md"
        );
    }

    #[test]
    fn temporary_file_does_not_replace_a_file_that_changed() {
        let folder = make_test_folder("replace-changed");
        let target_file = folder.join("Plan.md");
        fs::write(&target_file, "the newer text of an editor\n").unwrap();

        let temporary_file = TemporaryFile::write_beside(&target_file, b"new\n", None).unwrap();
        let file_placement = temporary_file.replace_file(&target_file, b"old\n").unwrap();
        drop(temporary_file);

        assert_eq!(file_placement, FilePlacement::StoppedByOtherWriter);
        assert_eq!(
            fs::read_to_string(&target_file).unwrap(),
            "the newer text of an editor\n"
        );
        assert_eq!(list_file_names(&folder), ["Plan.md"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn temporary_file_does_not_replace_a_file_that_is_not_there() {
        let folder = make_test_folder("replace-removed");
        let target_file = folder.join("Plan.md");

        let temporary_file = TemporaryFile::write_beside(&target_file, b"new\n", None).unwrap();
        let file_placement = temporary_file.replace_file(&target_file, b"old\n").unwrap();
        drop(temporary_file);

        assert_eq!(file_placement, FilePlacement::StoppedByOtherWriter);
        assert!(list_file_names(&folder).is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn temporary_file_does_not_take_a_name_that_is_in_use() {
        let folder = make_test_folder("link-in-use");
        let target_file = folder.join("Plan.md");
        let temporary_file = TemporaryFile::write_beside(&target_file, b"new\n", None).unwrap();
        // An external editor makes the file after the write path found no file.
        fs::write(&target_file, "the text of an editor\n").unwrap();

        let file_placement = temporary_file.link_as_new_file(&target_file).unwrap();
        drop(temporary_file);

        assert_eq!(file_placement, FilePlacement::StoppedByOtherWriter);
        assert_eq!(
            fs::read_to_string(&target_file).unwrap(),
            "the text of an editor\n"
        );
        assert_eq!(list_file_names(&folder), ["Plan.md"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn temporary_file_has_the_temporary_name_and_goes_away_when_it_drops() {
        let folder = make_test_folder("temporary-name");
        let target_file = folder.join("Plan.md");

        let first_file = TemporaryFile::write_beside(&target_file, b"one\n", None).unwrap();
        let second_file = TemporaryFile::write_beside(&target_file, b"two\n", None).unwrap();
        let file_names = list_file_names(&folder);
        assert_eq!(file_names.len(), 2);
        for file_name in &file_names {
            assert!(file_name.starts_with(TEMPORARY_FILE_NAME_START));
        }
        drop(first_file);
        drop(second_file);

        assert!(list_file_names(&folder).is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }
}
