//! Tests of the vault generator.

mod common;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use common::TempDir;
use mind_testkit::Seed;
use mind_testkit::vault::{self, PageCount};

/// Checks the layout of tech plan section 2 and returns the number of page files on disk.
fn check_vault(root: &Path, files: &[PathBuf]) -> usize {
    let on_disk = common::snapshot(root);
    let pages: Vec<&PathBuf> = on_disk
        .iter()
        .map(|(path, _)| path)
        .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
        .collect();
    let mut sorted: Vec<&PathBuf> = files.iter().collect();
    sorted.sort();
    assert_eq!(sorted, pages, "the returned paths are not the page files");

    let lower: HashSet<String> = files
        .iter()
        .map(|file| file.to_str().unwrap().to_lowercase())
        .collect();
    assert_eq!(lower.len(), files.len(), "two pages differ only in case");

    let titles: HashSet<&str> = files
        .iter()
        .map(|file| file.file_stem().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(titles.len(), files.len(), "two pages have the same title");

    assert!(root.join("Tasks/_db.yml").is_file());
    assert!(root.join(".mind/favorites.yml").is_file());
    assert!(root.join(".mind/settings.yml").is_file());

    let mut orders = 0;
    let mut images = 0;
    let mut links = 0;
    for (path, bytes) in &on_disk {
        let name = path.file_name().unwrap().to_str().unwrap();
        let parent = path.parent().unwrap();
        if name == "_order.yml" {
            orders += 1;
            for line in std::str::from_utf8(bytes).unwrap().lines() {
                let child = line.strip_prefix("- ").unwrap();
                assert!(root.join(parent).join(format!("{child}.md")).is_file());
            }
        } else if parent == Path::new("_assets") {
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        } else if name.ends_with(".md") {
            assert!(path.components().count() <= 5, "{path:?} is too deep");
            let text = std::str::from_utf8(bytes).unwrap();
            images += text.matches("](_assets/").count();
            for target in text.split("[[").skip(1) {
                let target = target.split("]]").next().unwrap();
                assert!(titles.contains(target), "no page {target:?}");
                links += 1;
            }
            for target in text.split("](_assets/").skip(1) {
                let target = target.split(')').next().unwrap();
                assert!(root.join("_assets").join(target).is_file(), "{target}");
            }
        }
    }
    assert!(orders > 0, "no folder has an _order.yml");
    assert!(images > 0, "no page has an image");
    assert!(links > 0, "no page has a link");

    // Each folder of child pages has the page with its name.
    for (path, _) in &on_disk {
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
    pages.len()
}

#[test]
fn writes_a_small_vault() {
    let dir = TempDir::new("vault");
    let start = Instant::now();
    let files = vault::write_vault(dir.path(), PageCount::new(2000), Seed::new(1)).unwrap();
    eprintln!("vault of 2000 pages in {:?}", start.elapsed());
    assert_eq!(files.len(), 2000);
    assert_eq!(check_vault(dir.path(), &files), 2000);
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
    let first = common::snapshot(first.path());
    assert_eq!(first, common::snapshot(second.path()));
    assert_ne!(first, common::snapshot(third.path()));
}

#[test]
#[ignore = "writes 50,000 files; run it with `cargo test -p mind-testkit -- --ignored`"]
fn writes_the_full_vault() {
    let dir = TempDir::new("vault-full");
    let start = Instant::now();
    let files = vault::write_vault(dir.path(), PageCount::SPEED_TEST, Seed::new(1)).unwrap();
    let written = start.elapsed();
    let bytes: u64 = files
        .iter()
        .map(|file| fs::metadata(dir.path().join(file)).unwrap().len())
        .sum();
    eprintln!(
        "vault of {} pages, {bytes} bytes, in {written:?}",
        PageCount::SPEED_TEST.get()
    );
    assert_eq!(files.len(), PageCount::SPEED_TEST.get());
    assert_eq!(check_vault(dir.path(), &files), PageCount::SPEED_TEST.get());
}
