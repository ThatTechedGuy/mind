//! Fuzzer files for the round-trip test: Markdown that an open and a save must not change.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::block_sequence::{self, LinkTargets};
use crate::random::{RandomSource, Seed};
use crate::words;

/// The front matter forms.
///
/// Each form must start on the first line of a file.
const FRONT_MATTER_FORMS: &[&str] = &[
    "---\n---",
    "---\ntitle: Example\n---",
    "---\n# A comment before the first key\nz: 1\na: 2\nm: 3 # a comment after a value\n---",
    "---\ntags: [one, two]\naliases:\n  - First\n  - Second\ncreated: 2026-01-02\nempty:\n---",
    "---\nquoted: \"a: b\"\nsingle: 'it''s'\nmulti: |\n  line one\n  line two\nfolded: >\n  one\n  two\n---",
    "---\nnested:\n  key: value\n  list:\n    - 1\n    - 2.5\ndone: true\nlink: \"[[Some page]]\"\n---",
    "---\nunicode: café 日記 😀\ntrailing: value   \n---",
];

/// The Markdown forms that a round trip can change by mistake.
const MARKDOWN_FORMS: &[&str] = &[
    // The forms of tech plan section 2.
    "> [!toggle]- Closed toggle\n> Child text\n>\n> - child item",
    "> [!toggle]+ Open toggle\n> > [!toggle]- Nested toggle\n> > Deep child",
    "> [!toggle]- Toggle with no children",
    "> [!toggle-h1]- Toggle heading 1\n> Body",
    "> [!toggle-h2]+ Toggle heading 2\n> Body",
    "> [!toggle-h3]- Toggle heading 3\n> Body",
    "> [!toggle-h4]+ Toggle heading 4\n> Body",
    "<span data-color=\"red\">red text</span> and <mark data-color=\"yellow\">marked text</mark>",
    "<span data-color=\"blue\"><mark data-color=\"gray\">both</mark></span>",
    "![A caption](_assets/0123456789abcdef.png)",
    "![](_assets/fedcba9876543210.png)",
    "<u>underline</u> and __bold, not underline__",
    // Callouts.
    "> [!note] Callout title\n> Body with **bold**",
    "> [!warning]-\n> Folded callout with no title",
    "> [!NOTE]\n> Upper-case type",
    // Block IDs.
    "Paragraph with a block ID ^abc123",
    "- list item ^item-1\n- second item",
    "# Heading with an ID ^head1",
    "| a | b |\n|---|---|\n| 1 | 2 |\n\n^table1",
    // Raw blocks.
    "##### Heading 5",
    "###### Heading 6",
    "####### Seven hashes is text",
    "<div align=\"center\">\n  HTML block\n</div>",
    "<details>\n<summary>Summary</summary>\n\nBody\n</details>",
    "<!-- a comment -->",
    "Text with a footnote[^1].\n\n[^1]: The footnote.",
    "[^unused]: A footnote with no reference.",
    // Tables.
    "| Left | Center | Right |\n|:---|:---:|---:|\n| a | b | c |",
    "| a \\| pipe | `code \\| pipe` |\n|---|---|\n| 1 | 2 |",
    "|a|b|\n|-|-|\n|no spaces|x|",
    "| Ragged |\n|---|\n| one | extra |",
    // Code.
    "```rust\nfn main() {}\n```",
    "~~~\n```nested backticks```\n~~~",
    "````md\n```inner```\n````",
    "```\nno language\n\n\nblank lines inside\n```",
    "    indented code block",
    "```unclosed fence\nthe rest of the file",
    // Headings and breaks.
    "Setext heading\n==============",
    "Setext heading 2\n--------",
    "#Not a heading",
    "#   Spaces after hashes   ",
    "## Closing hashes ##",
    "Hard break with spaces  \nnext line",
    "Hard break with a backslash\\\nnext line",
    "***",
    "___",
    "- - -",
    // Lists.
    "* star list\n* item",
    "+ plus list\n+ item",
    "1) paren numbered\n2) two",
    "3. starts at three\n4. four",
    "1. one\n1. one again",
    "- [ ] open\n- [x] done\n- [X] upper done",
    "- a\n\t- tab-indented child",
    "- a\n    - four-space child",
    "1. item\n\n   continued paragraph\n2. next",
    "- loose\n\n- list",
    "-\n  empty first line",
    // Links.
    "[[Page]] [[Page|Alias]] [[Page#Heading]] [[Page#^blockid]]",
    "![[Embedded page]] ![[image.png]]",
    "[text](https://example.com \"title\") [empty]() <https://angle.example.com>",
    "Bare https://autolink.example.com link",
    "[ref link][1]\n\n[1]: https://example.com \"Title\"",
    "![cap](<path with spaces.png>)",
    // Inline marks and text.
    "==highlight== ~~strike~~ ***bold italic*** _underscore italic_ **bold**text",
    "Escapes: \\* \\_ \\# \\[ \\] \\\\ \\< \\>",
    "Entities: &amp; &copy; &#x1F600; &nbsp;",
    "Emoji 😀, CJK 日本語, RTL שלום, combined e\u{301}, and NFC é",
    "Zero\u{200b}width and no\u{a0}break space",
    "$$\nx^2\n$$",
    "Inline math $a + b$ and a price of $5",
    "#tag and #tag/nested and not#tag",
    "%%an Obsidian comment%%",
    "> plain quote\nlazy continuation",
    "> quote\n>\n> > nested quote",
    "Trailing spaces   ",
    "\tLeading tab",
    "Unmatched **bold and `code",
    "<b>inline html</b> and <br> and </span>",
];

/// The number of fuzzer files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileCount(usize);

impl FileCount {
    /// Makes a file count.
    pub const fn new(files: usize) -> Self {
        Self(files)
    }

    /// Returns the number of files.
    pub const fn get(self) -> usize {
        self.0
    }
}

/// The line ending of a fuzzer file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineEnding {
    Lf,
    Crlf,
    /// Each line gets LF or CRLF at random.
    Mixed,
}

/// The lines of a fuzzer file that have spaces at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrailingSpaces {
    /// Only the forms that have trailing spaces have them.
    OnlyInForms,
    /// The generator also adds trailing spaces to some other lines.
    AddedAtRandom,
}

/// Returns the text of one fuzzer file.
///
/// The file joins random Markdown forms and random blocks.
/// The file has random blank lines, line endings, final new lines, and trailing spaces.
/// Some files start with a byte order mark. One file in 100 is empty.
pub fn random_fuzz_file_markdown(seed: Seed) -> String {
    let mut random = RandomSource::new(seed);
    if random.succeeds_in_percent(1) {
        return String::new();
    }
    let sections = random_file_sections(&mut random);
    let body =
        join_with_random_blank_lines(&mut random, &sections) + random_final_new_lines(&mut random);
    let trailing_spaces = if random.succeeds_in_percent(10) {
        TrailingSpaces::AddedAtRandom
    } else {
        TrailingSpaces::OnlyInForms
    };
    let line_ending = match random.number_in(1..=20) {
        1 | 2 => LineEnding::Crlf,
        3 => LineEnding::Mixed,
        _ => LineEnding::Lf,
    };
    let byte_order_mark = if random.succeeds_in_percent(3) {
        "\u{feff}"
    } else {
        ""
    };
    byte_order_mark.to_owned()
        + &rewrite_line_ends_at_random(&mut random, &body, trailing_spaces, line_ending)
}

/// Writes `count` fuzzer files to the folder `dir` and returns their paths, relative to `dir`.
///
/// Each file name contains the seed of the file in hexadecimal: `fuzz-00042-<seed>.md`.
/// Give this seed to `random_fuzz_file_markdown` to make a failed file again.
///
/// # Errors
///
/// Returns an error if the function cannot write the folder or a file.
pub fn write_fuzz_files(dir: &Path, count: FileCount, seed: Seed) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let mut random = RandomSource::new(seed);
    let mut files = Vec::with_capacity(count.get());
    for index in 0..count.get() {
        let file_seed = random.next_seed();
        let file = PathBuf::from(format!("fuzz-{index:05}-{:016x}.md", file_seed.get()));
        fs::write(dir.join(&file), random_fuzz_file_markdown(file_seed))?;
        files.push(file);
    }
    Ok(files)
}

/// Returns the sections of one file, in their order.
///
/// Four files in 10 start with front matter. Then 1–30 sections follow.
/// Each section is one Markdown form or 1–4 random blocks.
fn random_file_sections(random: &mut RandomSource) -> Vec<String> {
    let mut sections = Vec::new();
    if random.succeeds_in_percent(40) {
        sections.push(String::from(*random.pick_one(FRONT_MATTER_FORMS)));
    }
    let page_titles: Vec<String> = (0..8).map(|_| words::random_title(random)).collect();
    let image_files = [String::from("0123456789abcdef.png")];
    let targets = LinkTargets::new(&page_titles, &image_files);
    for _ in 0..random.number_in(1..=30) {
        if random.succeeds_in_percent(70) {
            sections.push(String::from(*random.pick_one(MARKDOWN_FORMS)));
        } else {
            let count = random.number_in(1..=4);
            sections.push(block_sequence::random_blocks_markdown(
                random, count, targets,
            ));
        }
    }
    sections
}

/// Joins the sections with one blank line, or sometimes with 0, 2, or 3 blank lines.
fn join_with_random_blank_lines(random: &mut RandomSource, sections: &[String]) -> String {
    let mut body = String::new();
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            body.push_str(match random.number_in(1..=10) {
                1 => "\n",
                2 => "\n\n\n",
                3 => "\n\n\n\n",
                _ => "\n\n",
            });
        }
        body.push_str(section);
    }
    body
}

/// Returns the new lines at the end of a file.
///
/// One file in 10 has no final new line, and one file in 10 has two.
fn random_final_new_lines(random: &mut RandomSource) -> &'static str {
    match random.number_in(1..=10) {
        1 => "",
        2 => "\n\n",
        _ => "\n",
    }
}

/// Returns the body with new trailing spaces and line endings.
///
/// The function changes the two ends of the line in one pass.
/// Two passes use the random numbers in a different order, and thus change the data of each seed.
fn rewrite_line_ends_at_random(
    random: &mut RandomSource,
    body: &str,
    trailing_spaces: TrailingSpaces,
    line_ending: LineEnding,
) -> String {
    let mut text = String::with_capacity(body.len() + 64);
    for line in body.split_inclusive('\n') {
        let (content, has_new_line) = match line.strip_suffix('\n') {
            Some(content) => (content, true),
            None => (line, false),
        };
        text.push_str(content);
        if trailing_spaces == TrailingSpaces::AddedAtRandom
            && !content.is_empty()
            && random.succeeds_in_percent(20)
        {
            text.push_str(if random.succeeds_in_percent(50) {
                " "
            } else {
                "\t "
            });
        }
        if has_new_line {
            let use_crlf = match line_ending {
                LineEnding::Lf => false,
                LineEnding::Crlf => true,
                LineEnding::Mixed => random.succeeds_in_percent(50),
            };
            text.push_str(if use_crlf { "\r\n" } else { "\n" });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_have_each_variation() {
        let files: Vec<String> = (0..2000)
            .map(|seed| random_fuzz_file_markdown(Seed::new(seed)))
            .collect();
        let any_file = |check: &dyn Fn(&String) -> bool| files.iter().any(check);
        assert!(any_file(&|file| file.is_empty()));
        assert!(any_file(&|file| file.starts_with('\u{feff}')));
        assert!(any_file(&|file| file.contains("\r\n")));
        assert!(any_file(
            &|file| file.contains("\r\n") && file.replace("\r\n", "").contains('\n')
        ));
        assert!(any_file(
            &|file| file.contains(" \n") || file.contains(" \r\n")
        ));
        assert!(any_file(&|file| !file.is_empty() && !file.ends_with('\n')));
        assert!(any_file(&|file| file.ends_with("\n\n")));
        assert!(any_file(&|file| file.starts_with("---")));
        for form in MARKDOWN_FORMS {
            let first_line = form.lines().next().unwrap_or_default();
            assert!(
                any_file(&|file| file.contains(first_line)),
                "no file has {form:?}"
            );
        }
    }
}
