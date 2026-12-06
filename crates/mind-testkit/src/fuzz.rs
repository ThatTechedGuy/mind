//! Fuzzer files for the round-trip test: Markdown that an open and a save must not change.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::blocks::{self, Names};
use crate::random::{Random, Seed};
use crate::words;

/// Front matter forms. Each one starts on the first line of a file.
const FRONT_MATTER: &[&str] = &[
    "---\n---",
    "---\ntitle: Example\n---",
    "---\n# A comment before the first key\nz: 1\na: 2\nm: 3 # a comment after a value\n---",
    "---\ntags: [one, two]\naliases:\n  - First\n  - Second\ncreated: 2026-01-02\nempty:\n---",
    "---\nquoted: \"a: b\"\nsingle: 'it''s'\nmulti: |\n  line one\n  line two\nfolded: >\n  one\n  two\n---",
    "---\nnested:\n  key: value\n  list:\n    - 1\n    - 2.5\ndone: true\nlink: \"[[Some page]]\"\n---",
    "---\nunicode: café 日記 😀\ntrailing: value   \n---",
];

/// Markdown forms that a round trip can change by mistake.
const FRAGMENTS: &[&str] = &[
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

/// The line ending of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineEnding {
    Lf,
    Crlf,
    /// LF and CRLF at random.
    Mixed,
}

/// Where a file has spaces at the end of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrailingSpaces {
    /// Only where a form has them.
    InForms,
    /// Also after some other lines.
    Added,
}

/// Returns one fuzzer file.
///
/// A file joins random forms: front matter, the forms of tech plan section 2, callouts, block
/// IDs, raw blocks, tables, code, lists, links, marks, and generated blocks. It varies the blank
/// lines between blocks, the line endings (LF, CRLF, or mixed), the final new line, trailing
/// spaces, and a byte order mark. One file in 100 is empty.
pub fn fuzz_file(seed: Seed) -> String {
    let mut random = Random::new(seed);
    if random.chance(1) {
        return String::new();
    }
    let parts = parts(&mut random);
    let body = join_parts(&mut random, &parts) + final_new_lines(&mut random);
    let trailing = if random.chance(10) {
        TrailingSpaces::Added
    } else {
        TrailingSpaces::InForms
    };
    let ending = match random.between(1..=20) {
        1 | 2 => LineEnding::Crlf,
        3 => LineEnding::Mixed,
        _ => LineEnding::Lf,
    };
    let byte_order_mark = if random.chance(3) { "\u{feff}" } else { "" };
    byte_order_mark.to_owned() + &rewrite_lines(&mut random, &body, trailing, ending)
}

/// Writes `count` fuzzer files to the folder `dir` and returns their paths, relative to `dir`.
///
/// The name of each file contains the seed of its text in hexadecimal, thus
/// `fuzz_file(Seed::new(seed))` makes a failed file again: `fuzz-00042-<seed>.md`.
///
/// # Errors
///
/// Returns an error if the folder or a file cannot be written.
pub fn write_fuzz_files(dir: &Path, count: FileCount, seed: Seed) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let mut random = Random::new(seed);
    let mut files = Vec::with_capacity(count.get());
    for index in 0..count.get() {
        let file_seed = random.next_seed();
        let file = PathBuf::from(format!("fuzz-{index:05}-{:016x}.md", file_seed.get()));
        fs::write(dir.join(&file), fuzz_file(file_seed))?;
        files.push(file);
    }
    Ok(files)
}

/// Returns front matter for 4 files in 10, then 1–30 forms or groups of generated blocks.
fn parts(random: &mut Random) -> Vec<String> {
    let mut parts = Vec::new();
    if random.chance(40) {
        parts.push(String::from(*random.pick(FRONT_MATTER)));
    }
    let pages: Vec<String> = (0..8).map(|_| words::title(random)).collect();
    let images = [String::from("0123456789abcdef.png")];
    let names = Names::new(&pages, &images);
    for _ in 0..random.between(1..=30) {
        if random.chance(70) {
            parts.push(String::from(*random.pick(FRAGMENTS)));
        } else {
            let count = random.between(1..=4);
            parts.push(blocks::markdown(random, count, names));
        }
    }
    parts
}

/// Joins the parts with one blank line, and sometimes with no blank line or with 2 or 3.
fn join_parts(random: &mut Random, parts: &[String]) -> String {
    let mut body = String::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            body.push_str(match random.between(1..=10) {
                1 => "\n",
                2 => "\n\n\n",
                3 => "\n\n\n\n",
                _ => "\n\n",
            });
        }
        body.push_str(part);
    }
    body
}

/// Returns no final new line for 1 file in 10, two for 1 file in 10, and one for the others.
fn final_new_lines(random: &mut Random) -> &'static str {
    match random.between(1..=10) {
        1 => "",
        2 => "\n\n",
        _ => "\n",
    }
}

/// Returns the body with its line endings, and trailing spaces added to 1 line in 5.
fn rewrite_lines(
    random: &mut Random,
    body: &str,
    trailing: TrailingSpaces,
    ending: LineEnding,
) -> String {
    let mut out = String::with_capacity(body.len() + 64);
    for line in body.split_inclusive('\n') {
        let (content, has_new_line) = match line.strip_suffix('\n') {
            Some(content) => (content, true),
            None => (line, false),
        };
        out.push_str(content);
        if trailing == TrailingSpaces::Added && !content.is_empty() && random.chance(20) {
            out.push_str(if random.chance(50) { " " } else { "\t " });
        }
        if has_new_line {
            let crlf = match ending {
                LineEnding::Lf => false,
                LineEnding::Crlf => true,
                LineEnding::Mixed => random.chance(50),
            };
            out.push_str(if crlf { "\r\n" } else { "\n" });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_have_each_variation() {
        let files: Vec<String> = (0..2000).map(|seed| fuzz_file(Seed::new(seed))).collect();
        let has = |check: &dyn Fn(&String) -> bool| files.iter().any(check);
        assert!(has(&|file| file.is_empty()));
        assert!(has(&|file| file.starts_with('\u{feff}')));
        assert!(has(&|file| file.contains("\r\n")));
        assert!(has(
            &|file| file.contains("\r\n") && file.replace("\r\n", "").contains('\n')
        ));
        assert!(has(&|file| file.contains(" \n") || file.contains(" \r\n")));
        assert!(has(&|file| !file.is_empty() && !file.ends_with('\n')));
        assert!(has(&|file| file.ends_with("\n\n")));
        assert!(has(&|file| file.starts_with("---")));
        for fragment in FRAGMENTS {
            let first = fragment.lines().next().unwrap_or_default();
            assert!(
                has(&|file| file.contains(first)),
                "no file has {fragment:?}"
            );
        }
    }
}
