//! What: This file is responsible for the random notes of the tests: their blocks, their texts, and
//! their styles.
//! Why: the texts that break Markdown are made of its own signs. A person does not think of each
//! combination, thus the tests make many of them.
//! How: a linear congruential generator, as in the other tests of Mind. A text is a row of
//! pieces, and most pieces are signs of Markdown. The structure of a note is always one that the
//! app can make: the children of a tabs block are tabs, and the rows of a table have one length.

use std::sync::Arc;

use mind_editor::code::Language;
use mind_editor::link::page_address;
use mind_editor::{
    Artifact, AssetId, Block, BlockId, BlockKind, Colour, InlineStyle, Marks, Picture, Span, Spans,
    Table,
};
use uuid::Uuid;

/// The pieces of a text.
const PIECES: [&str; 96] = [
    "#",
    "##",
    "-",
    "+",
    "*",
    "**",
    "***",
    "_",
    "__",
    "~",
    "~~",
    "~~~",
    "`",
    "``",
    "```",
    ">",
    "1.",
    "12)",
    "=",
    "===",
    "---",
    "|",
    "||",
    ":",
    "[",
    "]",
    "(",
    ")",
    "](",
    "![",
    "[ ]",
    "[x]",
    "[x]:",
    "<",
    "<b>",
    "</b>",
    "<br>",
    "<callout>",
    "</callout>",
    "<tab>",
    "</tab>",
    "<u>",
    "<!--",
    "&",
    "&amp;",
    "&#35;",
    "\\",
    "\\\\",
    "\\|",
    "!",
    "  ",
    "    ",
    "\t",
    "a",
    "b",
    "word",
    "snake_case",
    "2 * 3",
    "é",
    "日本",
    "。",
    "🙂",
    "👩‍👩‍👧",
    "“",
    "”",
    "\u{a0}",
    "\u{301}",
    "http://a.b/c_d",
    "$x$",
    "{#id}",
    "^",
    "%",
    "\"",
    "'",
    "~5",
    "AT&T",
    "</code>",
    "<code>",
    "|---|",
    ":-:",
    " ",
    " ",
    " ",
    " ",
    " ",
    " ",
    "a",
    "Z",
    "9",
    "10",
    ".",
    "€",
    "¿",
    "—",
    "<https://a.b>",
    "/",
];

/// The pieces of a short text, which can change the line above it or start a block.
const LINES: [&str; 24] = [
    "-", "--", "---", "|", "|---|", "-|-", ":-:", "=", "==", " ", " ", "a", "a|b", "1.", "[x]",
    "]:", "#", "+", ">", "```", "~~~", "\n", "\n", "<br>",
];

/// The addresses of the links.
const ADDRESSES: [&str; 14] = [
    "https://a.b/c?d=1&e=2",
    "https://a.b/Rust_(language)",
    "a b",
    "<x>",
    "a\\b\\",
    "x&copy;y&",
    "a|b",
    "r_(",
    "*_x_*",
    "](y)",
    "a\"b'c",
    "é日",
    "a\nb",
    "#",
];

/// A source of random numbers that gives the same numbers for the same seed.
pub(super) struct Random(pub(super) u64);

impl Random {
    /// A number from 0 to `n` - 1.
    pub(super) fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }

    /// One of `all`.
    pub(super) fn one<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    /// A text of at most 9 pieces, sometimes with line breaks, or a short text of `LINES`.
    pub(super) fn text(&mut self) -> String {
        if self.below(4) == 0 {
            return (0..self.below(5)).map(|_| self.one(&LINES)).collect();
        }
        let breaks = self.below(6) == 0;
        let mut text = String::new();
        for _ in 0..self.below(10) {
            match breaks && self.below(4) == 0 {
                true => text.push_str(self.one(&["\n", " \n ", "\n\n", "\r\n", "\r"])),
                false => text.push_str(self.one(&PIECES)),
            }
        }
        text
    }

    /// The styles of `text`: ranges that start and end at any character.
    pub(super) fn spans(&mut self, text: &str) -> Spans {
        let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let mut cuts: Vec<usize> = match ends.is_empty() {
            true => Vec::new(),
            false => (0..self.below(7)).map(|_| self.one(&ends)).collect(),
        };
        cuts.push(text.len());
        cuts.sort_unstable();
        let mut style = InlineStyle::default();
        let spans: Vec<Span> = cuts
            .windows(2)
            .map(|cut| {
                // A part of the last style often goes on, thus the ranges overlap.
                match self.below(4) {
                    0 => style = InlineStyle::default(),
                    1 => style.marks = Marks::from_bits(self.below(32) as u8).unwrap(),
                    2 => style.colour = self.one(&Colour::ALL),
                    _ => {}
                }
                match self.below(6) {
                    0 => style.highlight = self.one(&Colour::ALL),
                    1 => style.link = None,
                    2 => style.link = Some(self.address()),
                    3 => style.marks = Marks::from_bits(1 << self.below(5)).unwrap(),
                    _ => {}
                }
                Span {
                    range: cut[0]..cut[1],
                    style: style.clone(),
                }
            })
            .collect();
        Spans::from_spans(spans).unwrap()
    }

    fn address(&mut self) -> Arc<str> {
        match self.below(4) {
            0 => page_address(Uuid::now_v7()).into(),
            _ => self.one(&ADDRESSES).into(),
        }
    }

    /// A block with a random text, and with styles when its kind can have them.
    pub(super) fn block(&mut self, kind: BlockKind, depth: u8) -> Block {
        let text = match kind {
            BlockKind::Divider
            | BlockKind::Tabs { .. }
            | BlockKind::Image(_)
            | BlockKind::Table(_)
            | BlockKind::TableRow => String::new(),
            _ => self.text(),
        };
        let spans = match kind.is_code() {
            true => Spans::default(),
            false => self.spans(&text),
        };
        Block::new(BlockId::new(), text)
            .with_spans(spans)
            .with_kind(kind, depth)
    }

    /// Any kind that is not a part of a table or a tab, with random values.
    fn kind(&mut self) -> BlockKind {
        let open = self.below(2) == 0;
        // Most pages have lists, and only their lines have no blank line between them.
        let kind = match self.below(3) {
            0 => self.one(&[
                BlockKind::BulletItem,
                BlockKind::NumberedItem,
                BlockKind::Todo { checked: open },
            ]),
            _ => self.one(&BlockKind::ALL).with_open(open),
        };
        match kind {
            BlockKind::Todo { .. } => BlockKind::Todo { checked: open },
            BlockKind::Code { .. } => BlockKind::Code {
                language: Language::from_code(self.below(25) as u8),
            },
            BlockKind::Callout { .. } => BlockKind::Callout {
                colour: self.one(&Colour::ALL),
            },
            BlockKind::Tabs { .. } => BlockKind::Tabs {
                active: self.below(3) as u8,
            },
            BlockKind::Image(_) if open => BlockKind::Image(Picture {
                asset: Some(AssetId::new()),
                width: self.below(900) as u16,
                size: (self.below(900) as u32, 7),
            }),
            BlockKind::Artifact(_) => BlockKind::Artifact(Artifact {
                page: open,
                internet: self.below(2) == 0,
                height: self.below(900) as u16,
            }),
            BlockKind::Table(_) => BlockKind::Table(Table {
                header_row: open,
                header_column: self.below(2) == 0,
                widths: [self.below(255) as u8; Table::COLUMNS],
            }),
            kind => kind,
        }
    }

    /// Adds a block at `depth` with its children to `page`.
    pub(super) fn branch(&mut self, page: &mut Vec<Block>, depth: u8) {
        let kind = self.kind();
        page.push(self.block(kind, depth));
        match kind {
            BlockKind::Table(_) => {
                let columns = 1 + self.below(4);
                for _ in 0..1 + self.below(3) {
                    page.push(self.block(BlockKind::TableRow, depth + 1));
                    for _ in 0..columns {
                        let fill = self.one(&Colour::ALL);
                        page.push(self.block(BlockKind::TableCell { fill }, depth + 2));
                    }
                }
            }
            BlockKind::Tabs { .. } => {
                for _ in 0..self.below(4) {
                    page.push(self.block(BlockKind::Tab, depth + 1));
                    self.children(page, depth + 2);
                }
            }
            _ => self.children(page, depth + 1),
        }
    }

    /// Adds some branches at `depth` to `page`, but not on each level.
    fn children(&mut self, page: &mut Vec<Block>, depth: u8) {
        if depth < 7 && self.below(3) == 0 {
            for _ in 0..1 + self.below(3) {
                self.branch(page, depth);
            }
        }
    }

    /// A page with at least one block.
    pub(super) fn page(&mut self) -> Vec<Block> {
        let mut page = Vec::new();
        for _ in 0..1 + self.below(5) {
            self.branch(&mut page, 0);
        }
        page
    }
}
