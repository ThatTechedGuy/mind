//! Mixed blocks of each type of PRD E1, in the Markdown forms of tech plan section 2.

use crate::inline;
use crate::random::Random;
use crate::words;

/// The type of one generated block. A list item and each child block of a toggle are one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Text,
    Heading,
    BulletItem,
    NumberedItem,
    Todo,
    Toggle,
    ToggleHeading,
    Quote,
    Callout,
    Divider,
    Code,
    Image,
    Table,
    /// Markdown with no Mind block: Heading 5–6, HTML, and footnotes.
    Raw,
}

/// How often each kind occurs, in parts of the total.
const WEIGHTS: &[(Kind, usize)] = &[
    (Kind::Text, 30),
    (Kind::Heading, 6),
    (Kind::BulletItem, 10),
    (Kind::NumberedItem, 6),
    (Kind::Todo, 6),
    (Kind::Toggle, 5),
    (Kind::ToggleHeading, 3),
    (Kind::Quote, 4),
    (Kind::Callout, 4),
    (Kind::Divider, 3),
    (Kind::Code, 6),
    (Kind::Image, 4),
    (Kind::Table, 4),
    (Kind::Raw, 9),
];

/// A toggle in a toggle in a toggle is the deepest.
const MAX_TOGGLE_NESTING: usize = 2;
/// A list item has at most two levels of parents.
const MAX_LIST_DEPTH: usize = 2;
const LANGUAGES: &[&str] = &[
    "rust",
    "python",
    "typescript",
    "swift",
    "sql",
    "bash",
    "json",
    "yaml",
    "go",
    "",
];
const CALLOUTS: &[&str] = &["note", "tip", "info", "warning", "important", "danger"];
const ALIGNMENTS: &[&str] = &["---", ":---", ":---:", "---:"];

/// The names that blocks can refer to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Names<'a> {
    pages: &'a [String],
    images: &'a [String],
}

impl<'a> Names<'a> {
    /// `pages` gives the titles for `[[...]]` links. `images` gives the file names in `_assets/`.
    /// If `images` is empty, the blocks have no images.
    pub(crate) fn new(pages: &'a [String], images: &'a [String]) -> Self {
        Self { pages, images }
    }
}

/// Returns `count` mixed blocks as Markdown, separated by blank lines, with no final new line.
pub(crate) fn markdown(random: &mut Random, count: usize, names: Names<'_>) -> String {
    let mut writer = Writer::new(random, names, 0);
    writer.fill(count);
    writer.blocks.join("\n\n")
}

/// Collects blocks and their kinds.
struct Writer<'r, 'n> {
    random: &'r mut Random,
    names: Names<'n>,
    /// The number of toggles around these blocks.
    nesting: usize,
    blocks: Vec<String>,
    kinds: Vec<Kind>,
}

impl<'r, 'n> Writer<'r, 'n> {
    fn new(random: &'r mut Random, names: Names<'n>, nesting: usize) -> Self {
        Self {
            random,
            names,
            nesting,
            blocks: Vec::new(),
            kinds: Vec::new(),
        }
    }

    /// Adds blocks until there are exactly `count`.
    fn fill(&mut self, count: usize) {
        while self.kinds.len() < count {
            self.add(count - self.kinds.len());
        }
    }

    /// Adds one block, or one list or toggle of at most `left` blocks.
    fn add(&mut self, left: usize) {
        let kind = self.choose(left);
        let text = match kind {
            Kind::Text => paragraph(self.random, self.names),
            Kind::Heading => heading(self.random),
            Kind::Quote => quote(self.random, self.names),
            Kind::Callout => callout(self.random, self.names),
            Kind::Divider => String::from("---"),
            Kind::Code => code(self.random),
            Kind::Image => image(self.random, self.names),
            Kind::Table => table(self.random),
            Kind::Raw if left >= 2 && self.random.chance(25) => return self.add_footnote(),
            Kind::Raw => raw(self.random),
            Kind::BulletItem | Kind::NumberedItem | Kind::Todo => return self.add_list(kind, left),
            Kind::Toggle | Kind::ToggleHeading => return self.add_toggle(kind, left),
        };
        self.push(text, &[kind]);
    }

    /// Returns a random kind that fits here, or `Text` if the random kind does not fit.
    fn choose(&mut self, left: usize) -> Kind {
        let kind = self.random.pick_weighted(WEIGHTS);
        let fits = match kind {
            Kind::Toggle | Kind::ToggleHeading => left >= 2 && self.nesting < MAX_TOGGLE_NESTING,
            // A divider on the first line of a file starts the YAML properties.
            Kind::Divider => !self.blocks.is_empty(),
            Kind::Image => !self.names.images.is_empty(),
            _ => true,
        };
        if fits { kind } else { Kind::Text }
    }

    fn push(&mut self, text: String, kinds: &[Kind]) {
        self.blocks.push(text);
        self.kinds.extend_from_slice(kinds);
    }

    /// Adds a list of 1–6 items, some of them nested.
    fn add_list(&mut self, kind: Kind, left: usize) {
        let count = self.random.between(1..=left.min(6));
        let mut numbers = [0; MAX_LIST_DEPTH + 1];
        let mut depth = 0;
        let mut lines = Vec::with_capacity(count);
        for index in 0..count {
            if index > 0 {
                depth = self.random.between(0..=(depth + 1).min(MAX_LIST_DEPTH));
            }
            numbers[depth] += 1;
            numbers[depth + 1..].fill(0);
            lines.push(list_item(
                self.random,
                self.names,
                kind,
                depth,
                numbers[depth],
            ));
        }
        self.push(lines.join("\n"), &vec![kind; count]);
    }

    /// Adds a toggle or a toggle heading with 1–4 child blocks in its callout body.
    fn add_toggle(&mut self, kind: Kind, left: usize) {
        let name = match kind {
            Kind::ToggleHeading => format!("toggle-h{}", self.random.between(1..=4)),
            _ => String::from("toggle"),
        };
        let state = if self.random.chance(70) { '-' } else { '+' };
        let title = words::title(self.random);
        let count = self.random.between(1..=(left - 1).min(4));

        let mut children = Writer::new(self.random, self.names, self.nesting + 1);
        children.fill(count);
        let mut lines = vec![format!("> [!{name}]{state} {title}")];
        lines.extend(children.blocks.join("\n\n").lines().map(quote_line));
        let mut kinds = vec![kind];
        kinds.append(&mut children.kinds);
        self.push(lines.join("\n"), &kinds);
    }

    /// Adds a paragraph with a footnote reference, then the footnote, which is a raw block.
    fn add_footnote(&mut self) {
        let label = words::block_id(self.random);
        let line = inline::line(self.random, self.names.pages);
        let note = words::words(self.random, 2..=10);
        self.push(format!("{line}[^{label}]"), &[Kind::Text]);
        self.push(format!("[^{label}]: {note}"), &[Kind::Raw]);
    }
}

/// Adds ` ^id` to the end of one block in 10.
fn with_block_id(random: &mut Random, text: String) -> String {
    if random.chance(10) {
        format!("{text} ^{}", words::block_id(random))
    } else {
        text
    }
}

fn paragraph(random: &mut Random, names: Names<'_>) -> String {
    let line = inline::line(random, names.pages);
    with_block_id(random, line)
}

/// Returns Heading 1–4.
fn heading(random: &mut Random) -> String {
    let level = random.between(1..=4);
    let heading = format!("{} {}", "#".repeat(level), words::title(random));
    with_block_id(random, heading)
}

fn quote(random: &mut Random, names: Names<'_>) -> String {
    format!("> {}", inline::line(random, names.pages))
}

fn callout(random: &mut Random, names: Names<'_>) -> String {
    let kind = random.pick(CALLOUTS);
    let title = words::title(random);
    let body = inline::line(random, names.pages);
    format!("> [!{kind}] {title}\n> {body}")
}

/// Returns an image with a caption in its alt text. One image in 5 has no caption.
fn image(random: &mut Random, names: Names<'_>) -> String {
    let caption = if random.chance(20) {
        String::new()
    } else {
        words::words(random, 1..=6)
    };
    format!("![{caption}](_assets/{})", random.pick(names.images))
}

/// Returns a fenced code block of 1–8 lines.
fn code(random: &mut Random) -> String {
    let language = *random.pick(LANGUAGES);
    let count = random.between(1..=8);
    let lines: Vec<String> = (0..count).map(|_| code_line(random, language)).collect();
    format!("```{language}\n{}\n```", lines.join("\n"))
}

fn code_line(random: &mut Random, language: &str) -> String {
    let name = words::block_id(random);
    let value = random.between(0..=999);
    match language {
        "rust" => format!("let {name} = {value}; // {}", words::word(random)),
        "python" => format!("{name} = {value}  # {}", words::word(random)),
        "typescript" => format!("const {name}: number = {value};"),
        "swift" => format!("let {name} = {value}"),
        "sql" => format!("SELECT {name} FROM pages WHERE id = {value};"),
        "bash" => format!("echo \"{name}\" > /tmp/{value}.txt"),
        "json" => format!("{{\"{name}\": {value}}}"),
        "yaml" => format!("{name}: {value}"),
        "go" => format!("{name} := {value}"),
        _ => words::words(random, 4..=4),
    }
}

/// Returns a table of 2–4 columns and 1–6 rows, with a mix of column alignments.
fn table(random: &mut Random) -> String {
    let columns = random.between(2..=4);
    let header: Vec<String> = (0..columns)
        .map(|_| words::capitalize(words::word(random)))
        .collect();
    let alignment: Vec<String> = (0..columns)
        .map(|_| String::from(*random.pick(ALIGNMENTS)))
        .collect();
    let mut rows = vec![table_row(&header), table_row(&alignment)];
    for _ in 0..random.between(1..=6) {
        let cells: Vec<String> = (0..columns).map(|_| words::words(random, 1..=3)).collect();
        rows.push(table_row(&cells));
    }
    rows.join("\n")
}

fn table_row(cells: &[String]) -> String {
    format!("| {} |", cells.join(" | "))
}

/// Returns Heading 5, Heading 6, or an HTML block.
fn raw(random: &mut Random) -> String {
    match random.between(0..=2) {
        0 => format!("##### {}", words::title(random)),
        1 => format!("###### {}", words::title(random)),
        _ => {
            let note = words::word(random);
            let text = words::words(random, 2..=8);
            format!("<div data-note=\"{note}\">\n{text}\n</div>")
        }
    }
}

/// Returns one list item: a bullet, a number, or a to-do box, indented for its depth.
fn list_item(
    random: &mut Random,
    names: Names<'_>,
    kind: Kind,
    depth: usize,
    number: usize,
) -> String {
    let (indent, marker) = match kind {
        Kind::NumberedItem => ("   ", format!("{number}.")),
        Kind::Todo if random.chance(40) => ("  ", String::from("- [x]")),
        Kind::Todo => ("  ", String::from("- [ ]")),
        _ => ("  ", String::from("-")),
    };
    let text = paragraph(random, names);
    format!("{}{marker} {text}", indent.repeat(depth))
}

/// Puts one line in a callout body.
fn quote_line(line: &str) -> String {
    if line.is_empty() {
        String::from(">")
    } else {
        format!("> {line}")
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::random::Seed;

    fn kinds(count: usize, seed: u64) -> Vec<Kind> {
        let mut random = Random::new(Seed::new(seed));
        let pages = vec![String::from("Linked page")];
        let images = vec![String::from("0123456789abcdef.png")];
        let mut writer = Writer::new(&mut random, Names::new(&pages, &images), 0);
        writer.fill(count);
        writer.kinds
    }

    #[test]
    fn makes_the_exact_block_count() {
        for count in [1, 2, 3, 10, 257, 10_000] {
            assert_eq!(kinds(count, 9).len(), count);
        }
    }

    #[test]
    fn long_page_has_each_kind() {
        let seen: HashSet<Kind> = kinds(10_000, 1).into_iter().collect();
        assert_eq!(seen.len(), WEIGHTS.len(), "{seen:?}");
    }
}
