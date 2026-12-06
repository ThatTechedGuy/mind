//! The page files of the vault folder, with the time and the size that the index compares.

use std::fs;
use std::path::Path;

use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::timestamp::Timestamp;

/// The folder of the attachments. It contains no pages.
const ATTACHMENT_FOLDER_NAME: &str = "_assets";

/// One page file and the state of the file when Mind read the folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct PageFileStatus {
    pub(super) page: PagePath,
    pub(super) modified: Timestamp,
    pub(super) byte_size: u64,
}

/// Returns each page file of the vault, at each depth.
///
/// The list has no file in `_assets` and no file in a folder whose name starts with `.`, for
/// example `.mind`, `.git`, or `.obsidian`. It has no symbolic link, because a link can make
/// a loop or point out of the vault. A folder or a file that Mind cannot read is not in the
/// list.
pub(super) fn list_page_files(vault_folder: &Path) -> Vec<PageFileStatus> {
    let mut page_files = Vec::new();
    let mut folders = vec![VaultPath::vault_folder()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder.to_file_system_path(vault_folder)) else {
            continue;
        };
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if name.starts_with('.') || name == ATTACHMENT_FOLDER_NAME {
                continue;
            }
            let (Ok(file_type), Ok(path)) = (entry.file_type(), folder.join(&name)) else {
                continue;
            };
            if file_type.is_dir() {
                folders.push(path);
            } else if file_type.is_file()
                && let Some(page_file) = read_page_file_status(path, &entry.path())
            {
                page_files.push(page_file);
            }
        }
    }
    page_files
}

/// Returns the state of the file, or `None` if it is not a page or Mind cannot read its state.
fn read_page_file_status(path: VaultPath, file: &Path) -> Option<PageFileStatus> {
    let page = PagePath::try_from(path).ok()?;
    let metadata = fs::metadata(file).ok()?;
    Some(PageFileStatus {
        page,
        modified: Timestamp::from(metadata.modified().ok()?),
        byte_size: metadata.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::test_page_readers::TemporaryFolder;

    #[test]
    fn list_has_the_pages_at_each_depth_and_no_other_file() {
        let vault = TemporaryFolder::new("vault-files");
        for file in [
            "Plan.md",
            "Plan/Child.md",
            "Plan/Child/Grandchild.md",
            "Tasks/_db.yml",
            "Tasks/Buy milk.md",
            "_assets/image.png",
            "_assets/Not a page.md",
            ".mind/Not a page.md",
            ".obsidian/Not a page.md",
            "Notes.txt",
        ] {
            vault.write_file(file, "text");
        }

        let mut pages: Vec<String> = list_page_files(vault.path())
            .into_iter()
            .map(|page_file| page_file.page.as_str().to_owned())
            .collect();
        pages.sort();
        assert_eq!(
            pages,
            [
                "Plan.md",
                "Plan/Child.md",
                "Plan/Child/Grandchild.md",
                "Tasks/Buy milk.md"
            ]
        );
    }

    #[test]
    fn status_has_the_size_and_the_time_of_the_file() {
        let vault = TemporaryFolder::new("vault-file-status");
        vault.write_file("Plan.md", "four");
        let page_files = list_page_files(vault.path());
        assert_eq!(page_files.len(), 1);
        assert_eq!(page_files[0].byte_size, 4);
        let modified = fs::metadata(vault.path().join("Plan.md"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(page_files[0].modified, Timestamp::from(modified));
    }

    #[test]
    fn missing_vault_folder_gives_no_pages() {
        let vault = TemporaryFolder::new("vault-missing");
        assert!(list_page_files(&vault.path().join("absent")).is_empty());
    }
}
