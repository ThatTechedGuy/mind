//! The vault: the page tree, the favorites, the theme setting, and the attachments (PRD S1, S4).
//!
//! The vault folder is the only source of truth. This module reads it with `std::fs`. It writes
//! `_order.yml`, the files in `.mind`, and the attachments through the write path. It moves the
//! page files with `std::fs::rename`, because the write path has no move operation.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use yaml_edit::{Document, Sequence};

use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::vault_file_error::{VaultFileError, VaultFileProblem};
use crate::contract::vault_tree::{
    AttachmentStore, PageTreeEditor, PageTreeEntry, PageTreeReader, ThemeSetting, VaultSettings,
};
use crate::contract::vault_writes::VaultWriter;

/// The end of the file name of each page.
const PAGE_FILE_ENDING: &str = ".md";
/// The file that gives the manual order of the entries in its folder.
const ORDER_FILE_NAME: &str = "_order.yml";
/// The file that makes a folder a database.
const DATABASE_FILE_NAME: &str = "_db.yml";
/// The folder of the attachments. The sidebar does not show it.
const ATTACHMENT_FOLDER_NAME: &str = "_assets";
/// The file of the favorites. The owner has not approved the file names in `.mind` (open item).
const FAVORITES_FILE: &str = ".mind/favorites.yml";
/// The file of the settings. The owner has not approved the file names in `.mind` (open item).
const SETTINGS_FILE: &str = ".mind/settings.yml";
/// The key of the theme setting in the settings file.
const THEME_KEY: &str = "theme";
/// The number of times that Mind reads and writes a file when a different writer changes it.
const WRITE_ATTEMPTS: usize = 3;

/// The method that removes an entry from the vault when the user moves it to the Trash.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TrashMethod {
    /// Moves the files into a trash folder, for example `~/.Trash` on the Mac.
    ///
    /// The trash folder must be on the volume of the vault. A move to a different volume fails,
    /// and then the files stay in the vault.
    MoveToFolder(PathBuf),
    /// Deletes the files. The iPhone has no system trash, thus sync moves them to the Mac Trash.
    DeleteFiles,
}

/// The vault folder, with the write path that changes its files.
#[derive(Debug)]
pub struct Vault<W> {
    vault_folder: PathBuf,
    trash_method: TrashMethod,
    writer: W,
}

impl<W: VaultWriter> Vault<W> {
    /// Makes a vault for a folder on this device.
    pub fn new(vault_folder: PathBuf, trash_method: TrashMethod, writer: W) -> Self {
        Self {
            vault_folder,
            trash_method,
            writer,
        }
    }

    fn file_system_path(&self, path: &VaultPath) -> PathBuf {
        path.to_file_system_path(&self.vault_folder)
    }

    /// Returns the content of a file, or `None` if the vault has no such file.
    fn read_optional_file(&self, file: &VaultPath) -> Result<Option<Vec<u8>>, VaultFileError> {
        match fs::read(self.file_system_path(file)) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(to_vault_file_error(file, error)),
        }
    }

    /// Writes a file through the write path. The parent folder can be new.
    fn write_file(
        &mut self,
        file: &VaultPath,
        content_before: Option<&[u8]>,
        content_after: &[u8],
    ) -> Result<(), VaultFileError> {
        if let Some(parent_folder) = file.parent_folder() {
            fs::create_dir_all(self.file_system_path(&parent_folder))
                .map_err(|error| to_vault_file_error(&parent_folder, error))?;
        }
        self.writer
            .write_vault_file(file, content_before, content_after)
    }

    /// Reads a file, changes its content, and writes it through the write path.
    ///
    /// `change_content` gets the content before the change, and returns `None` when the file
    /// must not change. When a different writer changes the file first, the function starts
    /// again, because the change must apply to the newest content.
    fn change_vault_file(
        &mut self,
        file: &VaultPath,
        change_content: impl Fn(&Self, Option<&[u8]>) -> Result<Option<String>, VaultFileError>,
    ) -> Result<(), VaultFileError> {
        for _ in 0..WRITE_ATTEMPTS {
            let content_before = self.read_optional_file(file)?;
            let Some(content_after) = change_content(self, content_before.as_deref())? else {
                return Ok(());
            };
            match self.write_file(file, content_before.as_deref(), content_after.as_bytes()) {
                Err(error) if error.problem() == VaultFileProblem::ChangedByOtherWriter => {}
                result => return result,
            }
        }
        Err(VaultFileError::new(
            file.clone(),
            VaultFileProblem::ChangedByOtherWriter,
        ))
    }

    /// Returns the visible names in a folder, divided into files and folders.
    fn read_folder_names(&self, folder: &VaultPath) -> Result<FolderNames, VaultFileError> {
        let folder_path = self.file_system_path(folder);
        let to_error = |error| to_vault_file_error(folder, error);
        let mut names = FolderNames::default();
        for entry in fs::read_dir(&folder_path).map_err(to_error)? {
            let entry = entry.map_err(to_error)?;
            // A name that is not UTF-8 cannot be a vault path. A hidden name is not a page.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let file_type = entry.file_type().map_err(to_error)?;
            let is_folder = file_type.is_dir() || (file_type.is_symlink() && entry.path().is_dir());
            if is_folder {
                names.folders.insert(name);
            } else {
                names.files.push(name);
            }
        }
        Ok(names)
    }

    fn is_database_folder(&self, folder: &VaultPath) -> bool {
        self.file_system_path(folder)
            .join(DATABASE_FILE_NAME)
            .is_file()
    }

    /// Returns `true` if the folder has a page or a database.
    fn folder_has_entries(&self, folder: &VaultPath) -> Result<bool, VaultFileError> {
        let names = self.read_folder_names(folder)?;
        let has_page = names.files.iter().any(|name| page_title(name).is_some());
        let has_database = names
            .folders
            .iter()
            .any(|name| self.is_database_folder(&join_name(folder, name)));
        Ok(has_page || has_database)
    }

    /// Returns the entries of a folder in the order of the file system.
    ///
    /// A folder with the title of a page in the same folder holds the child pages of that page.
    /// A different folder is a database only if it has a `_db.yml` file. The sidebar does not
    /// show a folder with no page and no `_db.yml` file, because the contract has no entry for
    /// it (open item).
    fn list_unordered_entries(
        &self,
        folder: &VaultPath,
    ) -> Result<Vec<PageTreeEntry>, VaultFileError> {
        let names = self.read_folder_names(folder)?;
        let page_titles: HashSet<&str> = names
            .files
            .iter()
            .filter_map(|name| page_title(name))
            .collect();
        let mut entries = Vec::new();
        for name in &names.files {
            let Some(title) = page_title(name) else {
                continue;
            };
            let page = PagePath::try_from(join_name(folder, name))
                .expect("a name with a title and `.md` is a page file name");
            let has_child_pages =
                names.folders.contains(title) && self.folder_has_entries(&page.child_folder())?;
            entries.push(PageTreeEntry::Page {
                page,
                has_child_pages,
            });
        }
        for name in &names.folders {
            if name == ATTACHMENT_FOLDER_NAME || page_titles.contains(name.as_str()) {
                continue;
            }
            let database_folder = join_name(folder, name);
            if self.is_database_folder(&database_folder) {
                entries.push(PageTreeEntry::Database {
                    folder: database_folder,
                });
            }
        }
        Ok(entries)
    }

    /// Returns the entries of a folder in the order of the sidebar.
    fn list_entries_in_order(
        &self,
        folder: &VaultPath,
        order_titles: &[String],
    ) -> Result<Vec<PageTreeEntry>, VaultFileError> {
        let mut entries = self.list_unordered_entries(folder)?;
        let mut order_positions = HashMap::new();
        for (position, title) in order_titles.iter().enumerate() {
            order_positions.entry(title.as_str()).or_insert(position);
        }
        // The titles of `_order.yml` come first. The other titles come after them, in A–Z order
        // with no difference between upper case and lower case, as in Finder.
        entries.sort_by_cached_key(|entry| {
            let title = entry.title();
            let order_position = order_positions.get(title).copied().unwrap_or(usize::MAX);
            (order_position, title.to_lowercase(), title.to_owned())
        });
        Ok(entries)
    }

    /// Finds the files of an entry of the page tree.
    fn find_entry(&self, entry: &VaultPath) -> Result<EntryFiles, VaultFileError> {
        let not_found = || VaultFileError::new(entry.clone(), VaultFileProblem::NotFound);
        if entry.is_vault_folder() {
            return Err(not_found());
        }
        if let Ok(page) = PagePath::try_from(entry.clone()) {
            if self.file_system_path(entry).is_file() {
                return Ok(EntryFiles::Page(page));
            }
        } else if self.is_database_folder(entry) {
            return Ok(EntryFiles::Database(entry.clone()));
        }
        Err(not_found())
    }

    /// Makes sure that a folder can receive an entry.
    ///
    /// The folder must be the vault folder, a folder of the vault, or the child folder of a
    /// page. The function makes the child folder of a page that has no child pages yet.
    fn prepare_parent_folder(&self, folder: &VaultPath) -> Result<(), VaultFileError> {
        let folder_path = self.file_system_path(folder);
        if folder.is_vault_folder() || folder_path.is_dir() {
            return Ok(());
        }
        let page_of_folder = folder.parent_folder().and_then(|parent| {
            let title = folder.last_name()?;
            parent.join(&format!("{title}{PAGE_FILE_ENDING}")).ok()
        });
        match page_of_folder {
            Some(page) if self.file_system_path(&page).is_file() => {
                fs::create_dir(&folder_path).map_err(|error| to_vault_file_error(folder, error))
            }
            _ => Err(VaultFileError::new(
                folder.clone(),
                VaultFileProblem::NotFound,
            )),
        }
    }

    /// Returns an error if a folder already has an entry or a file with the title.
    ///
    /// The comparison ignores case, because the file systems of the Mac and the iPhone do. The
    /// entry itself does not count.
    fn check_title_is_free(
        &self,
        entry_files: &EntryFiles,
        parent_folder: &VaultPath,
        title: &str,
    ) -> Result<(), VaultFileError> {
        let names = self.read_folder_names(parent_folder)?;
        let is_same_folder = entry_files.parent_folder() == *parent_folder;
        let title_in_lower_case = title.to_lowercase();
        let title_is_in_use = names
            .files
            .iter()
            .chain(names.folders.iter())
            .map(|name| name.strip_suffix(PAGE_FILE_ENDING).unwrap_or(name))
            .filter(|existing_title| !(is_same_folder && *existing_title == entry_files.title()))
            .any(|existing_title| existing_title.to_lowercase() == title_in_lower_case);
        if title_is_in_use {
            return Err(VaultFileError::new(
                entry_files.path_with_title(parent_folder, title),
                VaultFileProblem::NameInUse,
            ));
        }
        Ok(())
    }

    /// Moves the files of an entry into a folder of the vault, with a title. Returns the new
    /// path of the entry.
    fn move_entry_files(
        &self,
        entry_files: &EntryFiles,
        parent_folder: &VaultPath,
        title: &str,
    ) -> Result<VaultPath, VaultFileError> {
        self.check_title_is_free(entry_files, parent_folder, title)?;
        let parent_folder_path = self.file_system_path(parent_folder);
        let moves = entry_files
            .file_names_with_title(title)
            .into_iter()
            .map(|(path, new_name)| (path, parent_folder_path.join(new_name)));
        self.move_files(moves)?;
        Ok(entry_files.path_with_title(parent_folder, title))
    }

    /// Moves files of the vault to new places. A path with no file on disk is not an error.
    ///
    /// If one move fails, the function moves the files back. Thus a page does not lose its
    /// child folder.
    fn move_files(
        &self,
        moves: impl IntoIterator<Item = (VaultPath, PathBuf)>,
    ) -> Result<(), VaultFileError> {
        let mut completed_moves: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (path, destination) in moves {
            let source = self.file_system_path(&path);
            if !path_is_in_use(&source) {
                continue;
            }
            if let Err(error) = fs::rename(&source, &destination) {
                for (source, destination) in completed_moves.iter().rev() {
                    // The first error is the error for the caller. Thus the function ignores
                    // an error of this move back.
                    let _ = fs::rename(destination, source);
                }
                return Err(to_vault_file_error(&path, error));
            }
            completed_moves.push((source, destination));
        }
        Ok(())
    }

    /// Deletes the files of an entry. A path with no file on disk is not an error.
    fn delete_entry_files(&self, entry_files: &EntryFiles) -> Result<(), VaultFileError> {
        for (path, _) in entry_files.file_names_with_title(entry_files.title()) {
            let file_system_path = self.file_system_path(&path);
            let result = if file_system_path.is_dir() {
                fs::remove_dir_all(&file_system_path)
            } else if path_is_in_use(&file_system_path) {
                fs::remove_file(&file_system_path)
            } else {
                Ok(())
            };
            result.map_err(|error| to_vault_file_error(&path, error))?;
        }
        Ok(())
    }

    /// Changes `_order.yml` of a folder through the write path.
    fn change_order_file(
        &mut self,
        folder: &VaultPath,
        order_change: OrderChange<'_>,
    ) -> Result<(), VaultFileError> {
        let order_file = join_name(folder, ORDER_FILE_NAME);
        self.change_vault_file(&order_file, |vault, content_before| {
            let titles = read_yaml_list(content_before);
            let new_titles: Vec<String> = match order_change {
                OrderChange::Remove { title } => {
                    if !titles.iter().any(|listed| listed == title) {
                        return Ok(None);
                    }
                    titles
                        .into_iter()
                        .filter(|listed| listed != title)
                        .collect()
                }
                OrderChange::Rename {
                    old_title,
                    new_title,
                } => {
                    if !titles.iter().any(|listed| listed == old_title) {
                        return Ok(None);
                    }
                    titles
                        .into_iter()
                        .map(|listed| {
                            if listed == old_title {
                                new_title.to_owned()
                            } else {
                                listed
                            }
                        })
                        .collect()
                }
                OrderChange::Place { title, position } => {
                    // The file gets the full order. Thus the entry stays at its position when
                    // a new page comes into the folder.
                    let mut ordered_titles: Vec<String> = vault
                        .list_entries_in_order(folder, &titles)?
                        .iter()
                        .map(|entry| entry.title().to_owned())
                        .filter(|listed| listed != title)
                        .collect();
                    ordered_titles.insert(position.min(ordered_titles.len()), title.to_owned());
                    ordered_titles
                }
            };
            Ok(Some(write_yaml_list(content_before, &new_titles)))
        })
    }
}

impl<W: VaultWriter> PageTreeReader for Vault<W> {
    fn list_page_tree_entries(
        &self,
        folder: &VaultPath,
    ) -> Result<Vec<PageTreeEntry>, VaultFileError> {
        let order_file = join_name(folder, ORDER_FILE_NAME);
        let order_titles = read_yaml_list(self.read_optional_file(&order_file)?.as_deref());
        self.list_entries_in_order(folder, &order_titles)
    }
}

impl<W: VaultWriter> PageTreeEditor for Vault<W> {
    fn move_page_tree_entry(
        &mut self,
        entry: &VaultPath,
        new_parent_folder: &VaultPath,
        new_position: usize,
    ) -> Result<VaultPath, VaultFileError> {
        let entry_files = self.find_entry(entry)?;
        if entry_files.contains_folder(new_parent_folder) {
            return Err(invalid_input_error(
                new_parent_folder,
                "the folder is in the entry",
            ));
        }
        self.prepare_parent_folder(new_parent_folder)?;
        let old_parent_folder = entry_files.parent_folder();
        let title = entry_files.title();
        let mut new_path = entry.clone();
        if old_parent_folder != *new_parent_folder {
            new_path = self.move_entry_files(&entry_files, new_parent_folder, title)?;
            self.change_order_file(&old_parent_folder, OrderChange::Remove { title })?;
        }
        self.change_order_file(
            new_parent_folder,
            OrderChange::Place {
                title,
                position: new_position,
            },
        )?;
        Ok(new_path)
    }

    fn rename_page_tree_entry(
        &mut self,
        entry: &VaultPath,
        new_title: &str,
    ) -> Result<VaultPath, VaultFileError> {
        check_title(entry, new_title)?;
        let entry_files = self.find_entry(entry)?;
        let old_title = entry_files.title();
        if old_title == new_title {
            return Ok(entry.clone());
        }
        let parent_folder = entry_files.parent_folder();
        let new_path = self.move_entry_files(&entry_files, &parent_folder, new_title)?;
        self.change_order_file(
            &parent_folder,
            OrderChange::Rename {
                old_title,
                new_title,
            },
        )?;
        Ok(new_path)
    }

    fn move_page_tree_entry_to_trash(&mut self, entry: &VaultPath) -> Result<(), VaultFileError> {
        let entry_files = self.find_entry(entry)?;
        match &self.trash_method {
            TrashMethod::MoveToFolder(trash_folder) => {
                fs::create_dir_all(trash_folder)
                    .map_err(|error| to_vault_file_error(entry, error))?;
                let title = free_title_in_trash(&entry_files, trash_folder);
                let moves = entry_files
                    .file_names_with_title(&title)
                    .into_iter()
                    .map(|(path, new_name)| (path, trash_folder.join(new_name)));
                self.move_files(moves)?;
            }
            TrashMethod::DeleteFiles => self.delete_entry_files(&entry_files)?,
        }
        let title = entry_files.title();
        self.change_order_file(&entry_files.parent_folder(), OrderChange::Remove { title })
    }
}

impl<W: VaultWriter> VaultSettings for Vault<W> {
    fn read_favorites(&self) -> Result<Vec<VaultPath>, VaultFileError> {
        let content = self.read_optional_file(&favorites_file())?;
        // A path that is not correct cannot open a page, thus the list does not show it.
        let favorites = read_yaml_list(content.as_deref())
            .iter()
            .filter_map(|path| VaultPath::new(path).ok())
            .collect();
        Ok(favorites)
    }

    fn write_favorites(&mut self, favorites: &[VaultPath]) -> Result<(), VaultFileError> {
        let paths: Vec<String> = favorites.iter().map(ToString::to_string).collect();
        self.change_vault_file(&favorites_file(), |_, content_before| {
            Ok(Some(write_yaml_list(content_before, &paths)))
        })
    }

    fn read_theme_setting(&self) -> Result<ThemeSetting, VaultFileError> {
        let content = self.read_optional_file(&settings_file())?;
        let theme_name = read_yaml_mapping(content.as_deref())
            .and_then(|document| document.get_string(THEME_KEY));
        // A value that Mind does not know gives the default, thus the app always opens.
        let theme_setting = match theme_name.as_deref() {
            Some("light") => ThemeSetting::Light,
            Some("dark") => ThemeSetting::Dark,
            _ => ThemeSetting::System,
        };
        Ok(theme_setting)
    }

    fn write_theme_setting(&mut self, theme_setting: ThemeSetting) -> Result<(), VaultFileError> {
        let theme_name = match theme_setting {
            ThemeSetting::Light => "light",
            ThemeSetting::Dark => "dark",
            ThemeSetting::System => "system",
        };
        self.change_vault_file(&settings_file(), |_, content_before| {
            let document = read_yaml_mapping(content_before).unwrap_or_else(Document::new_mapping);
            if document.get_string(THEME_KEY).as_deref() == Some(theme_name) {
                return Ok(None);
            }
            document.set(THEME_KEY, theme_name);
            Ok(Some(document.to_string()))
        })
    }
}

impl<W: VaultWriter> AttachmentStore for Vault<W> {
    fn add_attachment(
        &mut self,
        content: &[u8],
        file_extension: &str,
    ) -> Result<VaultPath, VaultFileError> {
        let attachment = attachment_path(content, file_extension)?;
        match self.read_optional_file(&attachment)? {
            Some(existing_content) if existing_content == content => return Ok(attachment),
            // Two contents have the same hash. Mind keeps the file of the first content.
            Some(_) => {
                return Err(VaultFileError::new(attachment, VaultFileProblem::NameInUse));
            }
            None => {}
        }
        match self.write_file(&attachment, None, content) {
            Ok(()) => Ok(attachment),
            Err(error) if error.problem() == VaultFileProblem::ChangedByOtherWriter => {
                // A different writer added the same attachment first.
                match self.read_optional_file(&attachment)? {
                    Some(existing_content) if existing_content == content => Ok(attachment),
                    _ => Err(error),
                }
            }
            Err(error) => Err(error),
        }
    }
}

/// The visible names in one folder of the vault.
#[derive(Debug, Default)]
struct FolderNames {
    files: Vec<String>,
    folders: HashSet<String>,
}

/// The files of one entry of the page tree.
#[derive(Debug)]
enum EntryFiles {
    /// A page file. Its child folder can also be on disk.
    Page(PagePath),
    /// A database folder.
    Database(VaultPath),
}

impl EntryFiles {
    fn title(&self) -> &str {
        match self {
            Self::Page(page) => page.title(),
            Self::Database(folder) => folder
                .last_name()
                .expect("a database folder is not the vault folder"),
        }
    }

    fn parent_folder(&self) -> VaultPath {
        match self {
            Self::Page(page) => page.parent_folder(),
            Self::Database(folder) => folder
                .parent_folder()
                .expect("a database folder is not the vault folder"),
        }
    }

    /// Returns the path that the entry has in a folder, with a title.
    fn path_with_title(&self, parent_folder: &VaultPath, title: &str) -> VaultPath {
        let name = match self {
            Self::Page(_) => format!("{title}{PAGE_FILE_ENDING}"),
            Self::Database(_) => title.to_owned(),
        };
        join_name(parent_folder, &name)
    }

    /// Returns each path of the entry, with its file name for a different title.
    fn file_names_with_title(&self, title: &str) -> Vec<(VaultPath, String)> {
        match self {
            Self::Page(page) => vec![
                (
                    page.as_vault_path().clone(),
                    format!("{title}{PAGE_FILE_ENDING}"),
                ),
                (page.child_folder(), title.to_owned()),
            ],
            Self::Database(folder) => vec![(folder.clone(), title.to_owned())],
        }
    }

    /// Returns `true` if the folder is the folder of the entry, or is in it.
    fn contains_folder(&self, folder: &VaultPath) -> bool {
        let own_folder = match self {
            Self::Page(page) => page.child_folder(),
            Self::Database(folder) => folder.clone(),
        };
        let mut ancestor = Some(folder.clone());
        while let Some(current) = ancestor {
            if current == own_folder {
                return true;
            }
            ancestor = current.parent_folder();
        }
        false
    }
}

/// One change to the list of `_order.yml`.
#[derive(Debug, Clone, Copy)]
enum OrderChange<'a> {
    /// Removes a title from the list.
    Remove { title: &'a str },
    /// Puts a new title in the place of a title of the list.
    Rename {
        old_title: &'a str,
        new_title: &'a str,
    },
    /// Writes the full order of the folder, with the title at a position.
    Place { title: &'a str, position: usize },
}

/// Returns the title of a page file name, or `None` if the name is not a page file name.
fn page_title(file_name: &str) -> Option<&str> {
    file_name
        .strip_suffix(PAGE_FILE_ENDING)
        .filter(|title| !title.is_empty())
}

/// Returns the path of a name in a folder. The name comes from a file system or a checked title.
fn join_name(folder: &VaultPath, name: &str) -> VaultPath {
    folder
        .join(name)
        .expect("a file name or a checked title is one correct name")
}

fn favorites_file() -> VaultPath {
    VaultPath::new(FAVORITES_FILE).expect("the favorites file is a correct vault path")
}

fn settings_file() -> VaultPath {
    VaultPath::new(SETTINGS_FILE).expect("the settings file is a correct vault path")
}

/// Returns `true` if the path has a file, a folder, or a link, also a broken link.
fn path_is_in_use(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Returns a title that gives no name in the trash folder that is in use.
///
/// The title of the entry comes first. Then the title gets the number 2, 3, and up, as in
/// Finder.
fn free_title_in_trash(entry_files: &EntryFiles, trash_folder: &Path) -> String {
    let title = entry_files.title();
    (1_usize..)
        .map(|number| match number {
            1 => title.to_owned(),
            _ => format!("{title} {number}"),
        })
        .find(|candidate| {
            entry_files
                .file_names_with_title(candidate)
                .iter()
                .all(|(_, name)| !path_is_in_use(&trash_folder.join(name)))
        })
        .expect("a trash folder has a finite number of names")
}

/// Returns an error if a title cannot be the name of a file in the vault.
///
/// A title that starts with `.` gives a hidden file, and the sidebar does not show it.
fn check_title(entry: &VaultPath, title: &str) -> Result<(), VaultFileError> {
    let problem = if title.is_empty() {
        "the title is empty"
    } else if title.contains('/') {
        "the title has a `/`"
    } else if title.contains('\0') {
        "the title has a null character"
    } else if title.starts_with('.') {
        "the title starts with `.`"
    } else {
        return Ok(());
    };
    Err(invalid_input_error(entry, problem))
}

/// Returns the path of an attachment: `_assets/<hash>.<extension>`.
///
/// The extension has lower case, thus the same content gives the same path.
fn attachment_path(content: &[u8], file_extension: &str) -> Result<VaultPath, VaultFileError> {
    let attachment_folder = join_name(&VaultPath::vault_folder(), ATTACHMENT_FOLDER_NAME);
    if !file_extension
        .chars()
        .all(|character| character.is_ascii_alphanumeric())
    {
        return Err(invalid_input_error(
            &attachment_folder,
            "the file extension has a character that is not a letter or a digit",
        ));
    }
    let hash = format!("{:016x}", compute_attachment_hash(content));
    let name = match file_extension {
        "" => hash,
        _ => format!("{hash}.{}", file_extension.to_ascii_lowercase()),
    };
    Ok(join_name(&attachment_folder, &name))
}

/// Returns the content hash that names an attachment: the FNV-1a hash of 64 bits.
///
/// The owner has not selected the hash (open item). This is the only place that computes it.
/// `mind-testkit` uses the same hash for its test vault.
fn compute_attachment_hash(content: &[u8]) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01B3;
    content.iter().fold(FNV_OFFSET_BASIS, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// Returns the text items of a YAML list. Content that is not a YAML list gives no items.
fn read_yaml_list(content: Option<&[u8]>) -> Vec<String> {
    let Some(document) = read_yaml_document(content) else {
        return Vec::new();
    };
    let Some(sequence) = document.as_sequence() else {
        return Vec::new();
    };
    sequence
        .values()
        .filter_map(|node| node.as_scalar().map(|scalar| scalar.as_string()))
        .collect()
}

/// Returns YAML text with a list of the items.
///
/// When the content before is a YAML list, the function keeps its comments.
fn write_yaml_list(content_before: Option<&[u8]>, items: &[String]) -> String {
    let document = read_yaml_document(content_before);
    let yaml = match document.as_ref().and_then(Document::as_sequence) {
        Some(sequence) => {
            sequence.clear();
            for item in items {
                sequence.push(item.as_str());
            }
            document
                .expect("a sequence comes from a document")
                .to_string()
        }
        None => {
            let sequence = Sequence::new();
            for item in items {
                sequence.push(item.as_str());
            }
            sequence.to_string()
        }
    };
    if yaml.ends_with('\n') {
        yaml
    } else {
        yaml + "\n"
    }
}

/// Returns the YAML document of the content if it is a mapping.
fn read_yaml_mapping(content: Option<&[u8]>) -> Option<Document> {
    read_yaml_document(content).filter(|document| document.as_mapping().is_some())
}

fn read_yaml_document(content: Option<&[u8]>) -> Option<Document> {
    let text = std::str::from_utf8(content?).ok()?;
    Document::from_str(text).ok()
}

fn to_vault_file_error(path: &VaultPath, error: io::Error) -> VaultFileError {
    match error.kind() {
        io::ErrorKind::NotFound => VaultFileError::new(path.clone(), VaultFileProblem::NotFound),
        _ => VaultFileError::from_file_system_error(path.clone(), Box::new(error)),
    }
}

/// Returns an error for an argument that Mind cannot apply to the vault.
///
/// The contract has no problem for such an argument (open item). Thus the error has the
/// problem `FileSystemFailed`, and its source gives the reason.
fn invalid_input_error(path: &VaultPath, reason: &str) -> VaultFileError {
    let cause = io::Error::new(io::ErrorKind::InvalidInput, reason);
    VaultFileError::from_file_system_error(path.clone(), Box::new(cause))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::contract::authors::AuthorTag;
    use crate::contract::vault_writes::PageWriteResult;

    /// A write path that writes the files directly and logs each written path.
    #[derive(Debug)]
    struct LoggingWriter {
        vault_folder: PathBuf,
        written_files: Rc<RefCell<Vec<String>>>,
    }

    impl VaultWriter for LoggingWriter {
        fn write_page_text(
            &mut self,
            page: &PagePath,
            text_before: Option<&str>,
            text_after: &str,
            _author_tag: &AuthorTag,
        ) -> Result<PageWriteResult, VaultFileError> {
            self.write_vault_file(
                page.as_vault_path(),
                text_before.map(str::as_bytes),
                text_after.as_bytes(),
            )?;
            Ok(PageWriteResult::Written)
        }

        fn write_vault_file(
            &mut self,
            file: &VaultPath,
            content_before: Option<&[u8]>,
            content_after: &[u8],
        ) -> Result<(), VaultFileError> {
            let path = file.to_file_system_path(&self.vault_folder);
            if fs::read(&path).ok().as_deref() != content_before {
                return Err(VaultFileError::new(
                    file.clone(),
                    VaultFileProblem::ChangedByOtherWriter,
                ));
            }
            fs::write(&path, content_after).unwrap();
            self.written_files.borrow_mut().push(file.to_string());
            Ok(())
        }
    }

    /// A vault in a new temporary folder. The folder goes away at the end of the test.
    struct TestVault {
        root: PathBuf,
        vault: Vault<LoggingWriter>,
        written_files: Rc<RefCell<Vec<String>>>,
    }

    impl TestVault {
        fn new(test_name: &str, files: &[(&str, &str)]) -> Self {
            Self::with_trash(test_name, files, |root| {
                TrashMethod::MoveToFolder(root.join("Trash"))
            })
        }

        fn with_trash(
            test_name: &str,
            files: &[(&str, &str)],
            trash_method: impl Fn(&Path) -> TrashMethod,
        ) -> Self {
            let root = std::env::temp_dir().join(format!(
                "mind-core-vault-{test_name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            let vault_folder = root.join("vault");
            fs::create_dir_all(&vault_folder).unwrap();
            for (path, content) in files {
                // A path that ends with `/` is an empty folder.
                if let Some(folder) = path.strip_suffix('/') {
                    fs::create_dir_all(vault_folder.join(folder)).unwrap();
                    continue;
                }
                let path = vault_folder.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            let written_files = Rc::new(RefCell::new(Vec::new()));
            let writer = LoggingWriter {
                vault_folder: vault_folder.clone(),
                written_files: Rc::clone(&written_files),
            };
            let vault = Vault::new(vault_folder, trash_method(&root), writer);
            Self {
                root,
                vault,
                written_files,
            }
        }

        fn vault_file(&self, path: &str) -> PathBuf {
            self.root.join("vault").join(path)
        }

        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.vault_file(path)).unwrap()
        }

        fn titles(&self, folder: &str) -> Vec<String> {
            self.vault
                .list_page_tree_entries(&path(folder))
                .unwrap()
                .iter()
                .map(|entry| entry.title().to_owned())
                .collect()
        }
    }

    impl Drop for TestVault {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn path(text: &str) -> VaultPath {
        VaultPath::new(text).unwrap()
    }

    #[test]
    fn page_tree_puts_order_file_first_then_a_to_z() {
        let test = TestVault::new(
            "order",
            &[
                ("_order.yml", "# manual order\n- Zebra\n- Gone\n- Mango\n"),
                ("apple.md", ""),
                ("Banana.md", ""),
                ("Mango.md", ""),
                ("Zebra.md", ""),
            ],
        );
        assert_eq!(test.titles(""), ["Zebra", "Mango", "apple", "Banana"]);
    }

    #[test]
    fn page_tree_hides_assets_settings_and_other_files() {
        let test = TestVault::new(
            "hidden",
            &[
                ("Page.md", ""),
                ("_assets/0123.png", "png"),
                (".mind/settings.yml", "theme: dark\n"),
                (".Hidden.md", ""),
                ("notes.txt", ""),
                ("_order.yml", "- Page\n"),
                ("Loose folder/readme.txt", ""),
                ("Tasks/_db.yml", "properties: []\n"),
                ("Tasks/Buy milk.md", ""),
            ],
        );
        let entries = test.vault.list_page_tree_entries(&path("")).unwrap();
        assert_eq!(
            entries,
            [
                PageTreeEntry::Page {
                    page: PagePath::new("Page.md").unwrap(),
                    has_child_pages: false,
                },
                PageTreeEntry::Database {
                    folder: path("Tasks"),
                },
            ]
        );
        assert_eq!(test.titles("Tasks"), ["Buy milk"]);
    }

    #[test]
    fn child_folder_gives_child_pages_only_when_it_has_a_page() {
        let test = TestVault::new(
            "children",
            &[
                ("Parent.md", ""),
                ("Parent/Child.md", ""),
                ("Empty.md", ""),
                ("Empty/", ""),
                ("Assets only.md", ""),
                ("Assets only/notes.txt", ""),
            ],
        );
        let entries = test.vault.list_page_tree_entries(&path("")).unwrap();
        let has_children: Vec<(&str, bool)> = entries
            .iter()
            .map(|entry| match entry {
                PageTreeEntry::Page {
                    page,
                    has_child_pages,
                } => (page.title(), *has_child_pages),
                PageTreeEntry::Database { .. } => panic!("no database"),
            })
            .collect();
        assert_eq!(
            has_children,
            [("Assets only", false), ("Empty", false), ("Parent", true)]
        );
        assert_eq!(test.titles("Parent"), ["Child"]);
    }

    #[test]
    fn missing_folder_is_not_found() {
        let test = TestVault::new("missing", &[]);
        let error = test
            .vault
            .list_page_tree_entries(&path("Nothing"))
            .unwrap_err();
        assert_eq!(error.problem(), VaultFileProblem::NotFound);
    }

    #[test]
    fn move_in_same_folder_changes_only_the_order_file() {
        let mut test = TestVault::new("reorder", &[("A.md", "a"), ("B.md", "b"), ("C.md", "c")]);
        let new_path = test
            .vault
            .move_page_tree_entry(&path("C.md"), &path(""), 0)
            .unwrap();
        assert_eq!(new_path, path("C.md"));
        assert_eq!(test.titles(""), ["C", "A", "B"]);
        assert_eq!(test.read("_order.yml"), "- C\n- A\n- B\n");
        assert_eq!(*test.written_files.borrow(), ["_order.yml"]);
        // A position after the end puts the entry last.
        test.vault
            .move_page_tree_entry(&path("C.md"), &path(""), 99)
            .unwrap();
        assert_eq!(test.titles(""), ["A", "B", "C"]);
    }

    #[test]
    fn move_to_other_folder_takes_child_pages_and_updates_both_orders() {
        let mut test = TestVault::new(
            "move",
            &[
                ("_order.yml", "- Plan\n- Target\n"),
                ("Plan.md", "plan"),
                ("Plan/Step.md", "step"),
                ("Target.md", ""),
                ("Target/First.md", ""),
                ("Target/Second.md", ""),
            ],
        );
        let new_path = test
            .vault
            .move_page_tree_entry(&path("Plan.md"), &path("Target"), 1)
            .unwrap();
        assert_eq!(new_path, path("Target/Plan.md"));
        assert_eq!(test.read("Target/Plan.md"), "plan");
        assert_eq!(test.read("Target/Plan/Step.md"), "step");
        assert!(!test.vault_file("Plan.md").exists());
        assert!(!test.vault_file("Plan").exists());
        assert_eq!(test.read("_order.yml"), "- Target\n");
        assert_eq!(test.titles("Target"), ["First", "Plan", "Second"]);
    }

    #[test]
    fn move_into_page_with_no_children_makes_its_child_folder() {
        let mut test = TestVault::new("new-child", &[("Leaf.md", ""), ("Note.md", "n")]);
        test.vault
            .move_page_tree_entry(&path("Note.md"), &path("Leaf"), 0)
            .unwrap();
        assert_eq!(test.read("Leaf/Note.md"), "n");
        let entries = test.vault.list_page_tree_entries(&path("")).unwrap();
        assert!(matches!(
            entries.as_slice(),
            [PageTreeEntry::Page {
                has_child_pages: true,
                ..
            }]
        ));
    }

    #[test]
    fn move_refuses_own_child_folder_used_name_and_missing_entry() {
        let mut test = TestVault::new(
            "move-errors",
            &[
                ("Plan.md", ""),
                ("Plan/Step.md", ""),
                ("Other.md", ""),
                ("Other/plan.md", "keep"),
            ],
        );
        let into_itself = test
            .vault
            .move_page_tree_entry(&path("Plan.md"), &path("Plan/Step"), 0)
            .unwrap_err();
        assert_eq!(into_itself.problem(), VaultFileProblem::FileSystemFailed);
        let name_in_use = test
            .vault
            .move_page_tree_entry(&path("Plan.md"), &path("Other"), 0)
            .unwrap_err();
        assert_eq!(name_in_use.problem(), VaultFileProblem::NameInUse);
        let missing = test
            .vault
            .move_page_tree_entry(&path("Nothing.md"), &path(""), 0)
            .unwrap_err();
        assert_eq!(missing.problem(), VaultFileProblem::NotFound);
        assert_eq!(test.read("Other/plan.md"), "keep");
        assert!(test.vault_file("Plan/Step.md").exists());
        assert!(test.written_files.borrow().is_empty());
    }

    #[test]
    fn move_of_database_moves_its_folder() {
        let mut test = TestVault::new(
            "database",
            &[
                ("Tasks/_db.yml", "x"),
                ("Tasks/Row.md", "row"),
                ("Home.md", ""),
            ],
        );
        let new_path = test
            .vault
            .move_page_tree_entry(&path("Tasks"), &path("Home"), 0)
            .unwrap();
        assert_eq!(new_path, path("Home/Tasks"));
        assert_eq!(test.read("Home/Tasks/Row.md"), "row");
        assert_eq!(test.titles("Home"), ["Tasks"]);
    }

    #[test]
    fn rename_changes_page_child_folder_and_order_and_keeps_comments() {
        let mut test = TestVault::new(
            "rename",
            &[
                ("_order.yml", "# keep this comment\n- Old\n- Other\n"),
                ("Old.md", "text"),
                ("Old/Child.md", "child"),
                ("Other.md", ""),
            ],
        );
        let new_path = test
            .vault
            .rename_page_tree_entry(&path("Old.md"), "New: v2")
            .unwrap();
        assert_eq!(new_path, path("New: v2.md"));
        assert_eq!(test.read("New: v2.md"), "text");
        assert_eq!(test.read("New: v2/Child.md"), "child");
        assert_eq!(
            test.read("_order.yml"),
            "# keep this comment\n- 'New: v2'\n- Other\n"
        );
        assert_eq!(test.titles(""), ["New: v2", "Other"]);
    }

    #[test]
    fn rename_refuses_used_name_and_bad_title() {
        let mut test = TestVault::new("rename-errors", &[("A.md", "a"), ("B.md", "b")]);
        let name_in_use = test
            .vault
            .rename_page_tree_entry(&path("A.md"), "b")
            .unwrap_err();
        assert_eq!(name_in_use.problem(), VaultFileProblem::NameInUse);
        for bad_title in ["", "x/y", ".hidden"] {
            assert!(
                test.vault
                    .rename_page_tree_entry(&path("A.md"), bad_title)
                    .is_err()
            );
        }
        // A change of case only is not a name in use.
        test.vault
            .rename_page_tree_entry(&path("A.md"), "a")
            .unwrap();
        assert_eq!(test.titles(""), ["a", "B"]);
    }

    #[test]
    fn trash_folder_gets_page_and_child_pages_with_free_name() {
        let mut test = TestVault::new(
            "trash",
            &[
                ("_order.yml", "- Plan\n- Keep\n"),
                ("Plan.md", "new"),
                ("Plan/Step.md", "step"),
                ("Keep.md", ""),
            ],
        );
        fs::create_dir_all(test.root.join("Trash")).unwrap();
        fs::write(test.root.join("Trash/Plan.md"), "old").unwrap();
        test.vault
            .move_page_tree_entry_to_trash(&path("Plan.md"))
            .unwrap();
        assert_eq!(
            fs::read_to_string(test.root.join("Trash/Plan.md")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(test.root.join("Trash/Plan 2.md")).unwrap(),
            "new"
        );
        assert_eq!(
            fs::read_to_string(test.root.join("Trash/Plan 2/Step.md")).unwrap(),
            "step"
        );
        assert!(!test.vault_file("Plan").exists());
        assert_eq!(test.read("_order.yml"), "- Keep\n");
        let missing = test
            .vault
            .move_page_tree_entry_to_trash(&path("Plan.md"))
            .unwrap_err();
        assert_eq!(missing.problem(), VaultFileProblem::NotFound);
    }

    #[test]
    fn trash_on_iphone_deletes_files() {
        let mut test = TestVault::with_trash(
            "delete",
            &[("Plan.md", ""), ("Plan/Step.md", ""), ("Keep.md", "")],
            |_| TrashMethod::DeleteFiles,
        );
        test.vault
            .move_page_tree_entry_to_trash(&path("Plan.md"))
            .unwrap();
        assert!(!test.vault_file("Plan.md").exists());
        assert!(!test.vault_file("Plan").exists());
        assert_eq!(test.titles(""), ["Keep"]);
        // The folder had no `_order.yml`, thus the function writes none.
        assert!(test.written_files.borrow().is_empty());
    }

    #[test]
    fn favorites_go_to_mind_folder_in_order() {
        let mut test = TestVault::new("favorites", &[]);
        assert!(test.vault.read_favorites().unwrap().is_empty());
        let favorites = [
            path("Zebra.md"),
            path("Projects/Plan: v2.md"),
            path("Tasks"),
        ];
        test.vault.write_favorites(&favorites).unwrap();
        assert_eq!(test.vault.read_favorites().unwrap(), favorites);
        assert_eq!(
            test.read(".mind/favorites.yml"),
            "- Zebra.md\n- 'Projects/Plan: v2.md'\n- Tasks\n"
        );
        assert_eq!(*test.written_files.borrow(), [".mind/favorites.yml"]);
    }

    #[test]
    fn theme_setting_is_system_by_default_and_keeps_other_settings() {
        let mut test = TestVault::new("theme", &[]);
        assert_eq!(
            test.vault.read_theme_setting().unwrap(),
            ThemeSetting::System
        );
        test.vault.write_theme_setting(ThemeSetting::Dark).unwrap();
        assert_eq!(test.vault.read_theme_setting().unwrap(), ThemeSetting::Dark);
        fs::write(
            test.vault_file(".mind/settings.yml"),
            "# my settings\ntheme: dark # night\nfont: serif\n",
        )
        .unwrap();
        test.vault.write_theme_setting(ThemeSetting::Light).unwrap();
        assert_eq!(
            test.read(".mind/settings.yml"),
            "# my settings\ntheme: light # night\nfont: serif\n"
        );
        fs::write(test.vault_file(".mind/settings.yml"), "theme: purple\n").unwrap();
        assert_eq!(
            test.vault.read_theme_setting().unwrap(),
            ThemeSetting::System
        );
    }

    #[test]
    fn attachment_name_is_content_hash_and_same_content_writes_once() {
        let mut test = TestVault::new("attachment", &[]);
        let first = test.vault.add_attachment(b"image bytes", "PNG").unwrap();
        let second = test.vault.add_attachment(b"image bytes", "png").unwrap();
        let other = test.vault.add_attachment(b"other bytes", "png").unwrap();
        // The FNV-1a hash of 64 bits of an empty content is its offset basis.
        let empty = test.vault.add_attachment(b"", "pdf").unwrap();
        assert_eq!(first, second);
        assert_ne!(first, other);
        assert_eq!(empty, path("_assets/cbf29ce484222325.pdf"));
        assert!(first.as_str().starts_with("_assets/"));
        assert!(first.as_str().ends_with(".png"));
        assert_eq!(
            fs::read(test.vault_file(first.as_str())).unwrap(),
            b"image bytes"
        );
        assert_eq!(test.written_files.borrow().len(), 3);
        assert!(test.vault.add_attachment(b"x", "p.ng").is_err());
        assert!(test.titles("").is_empty());
    }
}
