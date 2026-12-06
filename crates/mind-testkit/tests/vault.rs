//! Tests of the vault generator.

mod common;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use common::TempDir;
use mind_testkit::Seed;
use mind_testkit::vault::{self, PageCount};

/// The files of a vault on disk, with their bytes, sorted by path.
type VaultFiles = [(PathBuf, Vec<u8>)];

/// Makes sure that the vault has the layout of tech plan section 2.
fn assert_vault_layout(root: &Path, returned_files: &[PathBuf]) {
    let on_disk = common::read_all_files_sorted(root);
    assert_returned_paths_are_page_files(&on_disk, returned_files);
    let titles = assert_titles_are_unique(returned_files);
    assert!(root.join("Tasks/_db.yml").is_file());
    assert!(root.join(".mind/favorites.yml").is_file());
    assert!(root.join(".mind/settings.yml").is_file());
    assert_order_files_list_child_pages(root, &on_disk);
    assert_attachments_are_png_files(&on_disk);
    assert_page_links_have_targets(root, &on_disk, &titles);
    assert_child_folders_have_parent_pages(root, &on_disk);
}

fn assert_returned_paths_are_page_files(on_disk: &VaultFiles, returned_files: &[PathBuf]) {
    let page_files: Vec<&PathBuf> = on_disk
        .iter()
        .map(|(path, _)| path)
        .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
        .collect();
    let mut sorted: Vec<&PathBuf> = returned_files.iter().collect();
    sorted.sort();
    assert_eq!(
        sorted, page_files,
        "the returned paths are not the page files"
    );
}

/// Returns the titles after it makes sure that no two titles differ only in case.
fn assert_titles_are_unique(files: &[PathBuf]) -> HashSet<&str> {
    let lower_case_paths: HashSet<String> = files
        .iter()
        .map(|file| file.to_str().unwrap().to_lowercase())
        .collect();
    assert_eq!(
        lower_case_paths.len(),
        files.len(),
        "two pages differ only in case"
    );
    let titles: HashSet<&str> = files
        .iter()
        .map(|file| file.file_stem().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(titles.len(), files.len(), "two pages have the same title");
    titles
}

fn assert_order_files_list_child_pages(root: &Path, on_disk: &VaultFiles) {
    let mut order_file_count = 0;
    for (path, bytes) in on_disk
        .iter()
        .filter(|(path, _)| path.ends_with("_order.yml"))
    {
        order_file_count += 1;
        let folder = path.parent().unwrap();
        for line in std::str::from_utf8(bytes).unwrap().lines() {
            let child = line.strip_prefix("- ").unwrap();
            assert!(root.join(folder).join(format!("{child}.md")).is_file());
        }
    }
    assert!(order_file_count > 0, "no folder has an _order.yml");
}

fn assert_attachments_are_png_files(on_disk: &VaultFiles) {
    for (path, bytes) in on_disk {
        if path.parent() == Some(Path::new("_assets")) {
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{path:?}");
        }
    }
}

/// Makes sure that each `[[...]]` link and each image refers to a file that exists.
///
/// The function also makes sure that no page is deeper than 4 parent pages.
fn assert_page_links_have_targets(root: &Path, on_disk: &VaultFiles, titles: &HashSet<&str>) {
    let mut image_count = 0;
    let mut link_count = 0;
    for (path, bytes) in on_disk {
        if path.extension().is_none_or(|extension| extension != "md") {
            continue;
        }
        assert!(path.components().count() <= 5, "{path:?} is too deep");
        let text = std::str::from_utf8(bytes).unwrap();
        for target in text.split("[[").skip(1) {
            let target = target.split("]]").next().unwrap();
            assert!(titles.contains(target), "no page {target:?}");
            link_count += 1;
        }
        for target in text.split("](_assets/").skip(1) {
            let target = target.split(')').next().unwrap();
            assert!(root.join("_assets").join(target).is_file(), "{target}");
            image_count += 1;
        }
    }
    assert!(image_count > 0, "no page has an image");
    assert!(link_count > 0, "no page has a link");
}

fn assert_child_folders_have_parent_pages(root: &Path, on_disk: &VaultFiles) {
    for (path, _) in on_disk {
        let folder = path.parent().unwrap();
        if folder != Path::new("")
            && !folder.starts_with("_assets")
            && !folder.starts_with(".mind")
            && folder != Path::new("Tasks")
        {
            assert!(
                root.join(folder.with_extension("md")).is_file(),
                "{folder:?}"
            );
        }
    }
}

#[test]
fn writes_a_small_vault() {
    let dir = TempDir::new("vault");
    let start = Instant::now();
    let files = vault::write_vault(dir.path(), PageCount::new(2000), Seed::new(1)).unwrap();
    eprintln!("vault of 2000 pages in {:?}", start.elapsed());
    assert_eq!(files.len(), 2000);
    assert_vault_layout(dir.path(), &files);
    assert_eq!(fs::read_dir(dir.path().join("Tasks")).unwrap().count(), 101);
}

#[test]
fn same_seed_gives_same_files() {
    let first = TempDir::new("vault-first");
    let second = TempDir::new("vault-second");
    let third = TempDir::new("vault-third");
    vault::write_vault(first.path(), PageCount::new(300), Seed::new(2)).unwrap();
    vault::write_vault(second.path(), PageCount::new(300), Seed::new(2)).unwrap();
    vault::write_vault(third.path(), PageCount::new(300), Seed::new(3)).unwrap();
    let first = common::read_all_files_sorted(first.path());
    assert_eq!(first, common::read_all_files_sorted(second.path()));
    assert_ne!(first, common::read_all_files_sorted(third.path()));
}

#[test]
#[ignore = "writes 50,000 files; run it with `cargo test -p mind-testkit -- --ignored`"]
fn writes_the_full_vault() {
    let dir = TempDir::new("vault-full");
    let start = Instant::now();
    let files = vault::write_vault(dir.path(), PageCount::SPEED_TEST, Seed::new(1)).unwrap();
    let duration = start.elapsed();
    let byte_count: u64 = files
        .iter()
        .map(|file| fs::metadata(dir.path().join(file)).unwrap().len())
        .sum();
    eprintln!(
        "vault of {} pages, {byte_count} bytes, in {duration:?}",
        PageCount::SPEED_TEST.get()
    );
    assert_eq!(files.len(), PageCount::SPEED_TEST.get());
    assert_vault_layout(dir.path(), &files);
}
