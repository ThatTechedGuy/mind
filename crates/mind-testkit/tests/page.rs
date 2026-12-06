//! Tests of the long page of mixed blocks.

use std::time::Instant;

use mind_testkit::Seed;
use mind_testkit::page::{self, BlockCount};

#[test]
fn makes_the_long_page_the_same_for_one_seed() {
    let start = Instant::now();
    let first = page::random_mixed_page_markdown(BlockCount::SPEED_TEST, Seed::new(11));
    eprintln!(
        "page of {} blocks: {} bytes in {:?}",
        BlockCount::SPEED_TEST.get(),
        first.len(),
        start.elapsed()
    );
    assert_eq!(
        first,
        page::random_mixed_page_markdown(BlockCount::SPEED_TEST, Seed::new(11))
    );
    assert_ne!(
        first,
        page::random_mixed_page_markdown(BlockCount::SPEED_TEST, Seed::new(12))
    );
    assert!(first.ends_with('\n'));
}

#[test]
fn long_page_has_each_form_of_tech_plan_section_2() {
    let page = page::random_mixed_page_markdown(BlockCount::SPEED_TEST, Seed::new(1));
    assert!(page.starts_with("---\n"));
    for form in [
        "> [!toggle]- ",
        "> [!toggle]+ ",
        "> [!toggle-h1]",
        "> [!toggle-h4]",
        "> > [!toggle",
        "> [!note] ",
        "<span data-color=\"",
        "<mark data-color=\"",
        "<u>",
        "**",
        "~~",
        "==",
        "[[",
        "](https://example.com/",
        "](_assets/",
        "![](_assets/",
        " ^",
        "##### ",
        "###### ",
        "<div data-note=",
        "[^",
        "- [ ] ",
        "- [x] ",
        "\n  - ",
        "\n   1. ",
        "```rust\n",
        "| :---: |",
        "\n\n---\n\n",
    ] {
        assert!(page.contains(form), "the page has no {form:?}");
    }
}
