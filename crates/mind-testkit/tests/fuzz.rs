//! Tests of the fuzzer files.

mod common;

use std::fs;
use std::time::Instant;

use common::TempDir;
use mind_testkit::Seed;
use mind_testkit::fuzz::{self, FileCount};

#[test]
fn writes_files_that_their_seed_makes_again() {
    let dir = TempDir::new("fuzz");
    let start = Instant::now();
    let files = fuzz::write_fuzz_files(dir.path(), FileCount::new(1000), Seed::new(5)).unwrap();
    eprintln!("1000 fuzzer files in {:?}", start.elapsed());
    assert_eq!(files.len(), 1000);
    for file in &files {
        let name = file.to_str().unwrap();
        let seed = name
            .strip_suffix(".md")
            .and_then(|name| name.rsplit('-').next())
            .unwrap();
        let seed = u64::from_str_radix(seed, 16).unwrap();
        let text = fs::read_to_string(dir.path().join(file)).unwrap();
        assert_eq!(
            text,
            fuzz::random_fuzz_file_markdown(Seed::new(seed)),
            "{name}"
        );
    }
}

#[test]
fn same_seed_gives_same_files() {
    let first = TempDir::new("fuzz-first");
    let second = TempDir::new("fuzz-second");
    let third = TempDir::new("fuzz-third");
    fuzz::write_fuzz_files(first.path(), FileCount::new(50), Seed::new(8)).unwrap();
    fuzz::write_fuzz_files(second.path(), FileCount::new(50), Seed::new(8)).unwrap();
    fuzz::write_fuzz_files(third.path(), FileCount::new(50), Seed::new(9)).unwrap();
    let first = common::read_all_files_sorted(first.path());
    assert_eq!(first, common::read_all_files_sorted(second.path()));
    assert_ne!(first, common::read_all_files_sorted(third.path()));
}
