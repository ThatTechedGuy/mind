//! What: This file is responsible for the Markdown of a list of blocks. It gives each block its
//! lines, and puts the lines of the children at the right place.
//! Why: an AI assistant must see the kind of each block and which block is the child of which, in
//! a form that it knows and can write back.
//! How: one walk over the flat list. `prefix` is the start of each line in the current parent:
//! spaces in an item of a list, and "> " in a quote. The children of a kind that Markdown can
//! nest go under the prefix, and those of the other kinds go between `<inside>` and `</inside>`.
//! A blank line separates two blocks, but not two items of a list. An empty text is `<br>`,
//! because Markdown has no empty paragraph. `inline` gives the Markdown of a text.

mod inline;

use mind_editor::{Artifact, Block, BlockKind, Colour, Document, Picture};

use super::language;
use inline::{Place, inline};

/// The Markdown of `blocks`, which are whole branches.
pub(super) fn write(blocks: &[Block]) -> String {
    let mut writer = Writer {
        blocks,
        numbers: Document::new(blocks.to_vec()).list_numbers(),
        out: String::new(),
        prefix: String::new(),
        after_item: false,
    };
    writer.branches(0, blocks.len());
    writer.out
}

/// The Markdown of a page, which grows block by block.
struct Writer<'a> {
    blocks: &'a [Block],
    /// The number of each numbered item.
    numbers: Vec<usize>,
    out: String,
    /// The start of each line in the current parent.
    prefix: String,
    /// True after an item with a text. The next item then needs no blank line before it.
    after_item: bool,
}

impl Writer<'_> {
    /// Writes the branches from block `at` to block `end`.
    fn branches(&mut self, mut at: usize, end: usize) {
        while at < end {
            let next = self.branch_end(at, end);
            self.branch(at, next);
            at = next;
        }
    }

    /// The end of the branch of block `at`, at most `end`.
    fn branch_end(&self, at: usize, end: usize) -> usize {
        let depth = self.blocks[at].depth();
        let deeper = |block: &&Block| block.depth() > depth;
        at + 1 + self.blocks[at + 1..end].iter().take_while(deeper).count()
    }

    /// Writes block `at` and its children, which end at `end`.
    fn branch(&mut self, at: usize, end: usize) {
        let block = &self.blocks[at];
        let children = at + 1;
        match block.kind() {
            // A tab, a row, or a cell at a wrong place shows its text.
            BlockKind::Paragraph
            | BlockKind::Tab
            | BlockKind::TableRow
            | BlockKind::TableCell { .. } => {
                self.text(at);
                self.inside(children, end);
            }
            BlockKind::Heading1 => self.heading(1, at, end),
            BlockKind::Heading2 => self.heading(2, at, end),
            BlockKind::Heading3 => self.heading(3, at, end),
            BlockKind::Heading4 => self.heading(4, at, end),
            BlockKind::BulletItem => self.item("- ", "", at, end),
            BlockKind::NumberedItem => {
                let marker = format!("{}. ", self.numbers[at]);
                self.item(&marker, "", at, end);
            }
            BlockKind::Todo { checked: false } => self.item("- ", "[ ] ", at, end),
            BlockKind::Todo { checked: true } => self.item("- ", "[x] ", at, end),
            BlockKind::Quote => {
                self.separate();
                let text = self.paragraph(at);
                let parent = self.prefix.len();
                self.prefix.push_str("> ");
                self.lines(&text);
                self.branches(children, end);
                self.prefix.truncate(parent);
            }
            BlockKind::Divider => {
                self.single("---");
                self.inside(children, end);
            }
            BlockKind::Code { language } => {
                self.code(language.map_or("", language::word), block.text());
                self.inside(children, end);
            }
            BlockKind::Artifact(Artifact { .. }) => {
                self.code("html artifact", block.text());
                self.inside(children, end);
            }
            BlockKind::Image(Picture { asset, .. }) => {
                let address = asset.map(|asset| format!("mind://file/{}", asset.uuid()));
                self.single(&format!("![]({})", address.unwrap_or_default()));
                self.inside(children, end);
            }
            BlockKind::Toggle { .. } => {
                self.single("<toggle>");
                self.text(at);
                self.close("</toggle>", children, end);
            }
            BlockKind::ToggleHeading1 { .. } => self.toggle_heading(1, at, end),
            BlockKind::ToggleHeading2 { .. } => self.toggle_heading(2, at, end),
            BlockKind::ToggleHeading3 { .. } => self.toggle_heading(3, at, end),
            BlockKind::ToggleHeading4 { .. } => self.toggle_heading(4, at, end),
            BlockKind::Callout { colour } => {
                match colour {
                    Colour::Gray => self.single("<callout>"),
                    _ => self.single(&format!("<callout colour=\"{}\">", colour.name())),
                }
                self.text(at);
                self.close("</callout>", children, end);
            }
            BlockKind::Tabs { .. } => self.tabs(children, end),
            BlockKind::Table(_) => self.table(at, end),
        }
    }

    /// Writes the blank line between two blocks.
    fn separate(&mut self) {
        if !self.out.is_empty() {
            self.lines("");
        }
        self.after_item = false;
    }

    /// Writes `text` with the prefix before each of its lines. An empty line gets no spaces at
    /// its end.
    fn lines(&mut self, text: &str) {
        for line in text.split('\n') {
            match line.is_empty() {
                true => self.out.push_str(self.prefix.trim_end()),
                false => {
                    self.out.push_str(&self.prefix);
                    self.out.push_str(line);
                }
            }
            self.out.push('\n');
        }
    }

    /// Writes a block of the one line `line`, such as a tag.
    fn single(&mut self, line: &str) {
        self.separate();
        self.lines(line);
    }

    /// The Markdown of the text of block `at` as a paragraph.
    fn paragraph(&self, at: usize) -> String {
        let block = &self.blocks[at];
        match inline(block.text(), block.spans(), Place::Paragraph) {
            text if text.is_empty() => "<br>".to_owned(),
            text => text,
        }
    }

    /// Writes the text of block `at` as a paragraph.
    fn text(&mut self, at: usize) {
        self.separate();
        let text = self.paragraph(at);
        self.lines(&text);
    }

    /// Writes the text of block `at` as a heading of `level`.
    fn title(&mut self, level: usize, at: usize) {
        let block = &self.blocks[at];
        let text = inline(block.text(), block.spans(), Place::Heading);
        self.single(format!("{} {text}", "#".repeat(level)).trim_end());
    }

    /// Writes a heading and its children.
    fn heading(&mut self, level: usize, at: usize, end: usize) {
        self.title(level, at);
        self.inside(at + 1, end);
    }

    /// Writes a toggle heading and its children.
    fn toggle_heading(&mut self, level: usize, at: usize, end: usize) {
        self.single("<toggle>");
        self.title(level, at);
        self.close("</toggle>", at + 1, end);
    }

    /// Writes the children of a kind that Markdown cannot nest.
    fn inside(&mut self, children: usize, end: usize) {
        if children < end {
            self.single("<inside>");
            self.close("</inside>", children, end);
        }
    }

    /// Writes the children of a tag, and `tag`, which closes it.
    fn close(&mut self, tag: &str, children: usize, end: usize) {
        self.branches(children, end);
        self.single(tag);
    }

    /// Writes an item of a list and its children, which start below the text of the item. `check`
    /// is the box of a to-do.
    fn item(&mut self, marker: &str, check: &str, at: usize, end: usize) {
        if !self.after_item {
            self.separate();
        }
        let text = self.paragraph(at);
        let parent = self.prefix.len();
        let (first, rest) = text
            .split_once('\n')
            .map_or((&*text, None), |(a, b)| (a, Some(b)));
        self.lines(&format!("{marker}{check}{first}"));
        self.prefix.extend(marker.chars().map(|_| ' '));
        if let Some(rest) = rest {
            self.lines(rest);
        }
        // `<br>` takes the lines after it up to a blank line.
        self.after_item = text != "<br>";
        self.branches(at + 1, end);
        self.prefix.truncate(parent);
    }

    /// Writes code between two fences, which are longer than each row of backticks in the code.
    fn code(&mut self, word: &str, text: &str) {
        let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(longest.max(2) + 1);
        self.single(&format!("{fence}{word}"));
        if !text.is_empty() {
            // A carriage return ends a line in Markdown, and the next line needs its prefix.
            self.lines(&text.replace("\r\n", "\n").replace('\r', "\n"));
        }
        self.lines(&fence);
    }

    /// Writes the tabs of a tabs block. A block that is not a tab does not get its own tag, and
    /// the reader puts it into a new tab.
    fn tabs(&mut self, mut at: usize, end: usize) {
        self.single("<tabs>");
        while at < end {
            let next = self.branch_end(at, end);
            match self.blocks[at].kind() {
                BlockKind::Tab => {
                    self.single("<tab>");
                    self.text(at);
                    self.close("</tab>", at + 1, next);
                }
                _ => self.branch(at, next),
            }
            at = next;
        }
        self.single("</tabs>");
    }

    /// Writes the table of block `at`. The first row is the header, because each table of Markdown
    /// has one. In a damaged table, a short row gets more cells, and a block at a wrong place
    /// becomes a cell, thus the Markdown has each text.
    fn table(&mut self, at: usize, end: usize) {
        let mut rows: Vec<Vec<String>> = Vec::new();
        for block in &self.blocks[at + 1..end] {
            let first = block.depth() <= self.blocks[at].depth() + 1;
            if first {
                rows.push(Vec::new());
            }
            if let (false, Some(row)) = (
                first && block.kind() == BlockKind::TableRow,
                rows.last_mut(),
            ) {
                row.push(inline(block.text(), block.spans(), Place::Cell));
            }
        }
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
        rows.resize(rows.len().max(1), Vec::new());
        self.separate();
        for (index, mut row) in rows.into_iter().enumerate() {
            row.resize(columns, String::new());
            self.lines(&format!("| {} |", row.join(" | ")));
            if index == 0 {
                self.lines(&format!("|{}", " --- |".repeat(columns)));
            }
        }
    }
}
