//! What: This file is responsible for filling a database with test notes. It makes one note with
//! 10,000 blocks of each kind. Each block has styles.
//! Why: the sidebar, the page view, and the speed check need notes before the app can make them.
//! How: `cargo run -p mind-core --example seed -- <database path>`. It adds each note in one
//! transaction through the notes API, and the long note in two. It stops if the database already
//! has notes, thus it does not add a second copy.

use std::{env, error::Error, path::Path, process, sync::Arc, time::Instant};

use futures_executor::block_on;
use mind_core::{Database, PagesService};
use mind_editor::{Block, BlockId, BlockKind, Colour, InlineStyle, Mark, Marks, Span, Spans};

/// The number of blocks in the long note.
const LONG_NOTE_BLOCKS: usize = 10_000;

/// The number of short numbered notes. With them, the sidebar list is taller than a window.
const NUMBERED_NOTES: usize = 30;

fn main() {
    let Some(path) = env::args_os().nth(1) else {
        eprintln!("usage: cargo run -p mind-core --example seed -- <database path>");
        process::exit(2);
    };
    if let Err(error) = seed(Path::new(&path)) {
        eprintln!("seed: {error}");
        // `source` gives the cause, for example the SQLite message.
        let mut cause = error.source();
        while let Some(error) = cause {
            eprintln!("  because: {error}");
            cause = error.source();
        }
        process::exit(1);
    }
}

fn seed(path: &Path) -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let pages = PagesService::new(&Database::open(path)?);
    let found = block_on(pages.list())?.len();
    if found > 0 {
        return Err(format!("{} already has {found} notes", path.display()).into());
    }

    let lines = |items: &[&str]| items.iter().map(|&item| item.to_owned()).collect();
    block_on(pages.add(
        "Welcome to Mind",
        lines(&[
            "This note comes from the seed example.",
            "Each line here is one paragraph.",
        ]),
    ))?;
    block_on(pages.add("Groceries", lines(&["Milk", "Eggs", "Bread", "Coffee"])))?;
    block_on(pages.add(
        "Café notes: naïve résumé 🎉",
        lines(&[
            "Accents: é è ê ë à ç ñ ø å ü.",
            "Emoji: 👋🏽 👨‍👩‍👧 🇦🇺 ❤️.",
            "Japanese: 日本語のテキスト. Arabic: نص عربي.",
        ]),
    ))?;
    // The kinds of emoji that break text code: a code point above U+FFFF (two UTF-16 units),
    // modifiers, zero-width joiners, flags, keycaps, variation selectors, and tag sequences.
    // Each one must show as one character, and a caret must not stop inside it.
    let mut emoji = lines(&[
        "Simple: 😀 😂 🎉 🚀 🧠",
        "Skin tones: 👋 👋🏻 👋🏼 👋🏽 👋🏾 👋🏿",
        "Joined with ZWJ: 👨‍👩‍👧‍👦 🧑‍💻 👩🏾‍🚀 🏳️‍🌈 🐦‍🔥",
        // The flag of Scotland is a tag sequence; the escapes show its invisible characters.
        "Flags: 🇦🇺 🇯🇵 🇧🇷 \u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
        "Keycaps: 1️⃣ 2️⃣ #️⃣ *️⃣",
        "Text style, then emoji style: ❤ ❤️ ☺ ☺️ ✔ ✔️",
        "Newer emoji: 🫨 🪿 🫎 🙂‍↔️ 🙂‍↕️ 🍋‍🟩 🫩 🫆",
        "Next to letters: café☕time, 3🍎s, and at the end 🎉",
        "Right to left: مرحبا 👋 بالعالم",
    ]);
    // A long run with no spaces, thus the line must wrap between emoji.
    emoji.push(format!("No spaces: {}", "🌊👨‍👩‍👧‍👦🇦🇺".repeat(30)));
    block_on(pages.add("Emoji test 😀", emoji))?;
    block_on(pages.add("🎉", lines(&["The title is only one emoji."])))?;
    block_on(pages.add(
        "👨‍👩‍👧‍👦 Title that starts with a joined emoji",
        lines(&["A caret at the start of the title must not stop inside the family."]),
    ))?;
    block_on(pages.add("Empty note", Vec::new()))?;
    block_on(pages.add("", lines(&["This note has no title."])))?;
    block_on(pages.add(
        "A note with a very long title that does not fit in the width of the sidebar",
        lines(&["The sidebar must cut this title."]),
    ))?;
    for number in 1..=NUMBERED_NOTES {
        block_on(pages.add(
            &format!("Test note {number}"),
            vec![format!("The text of test note {number}.")],
        ))?;
    }
    // The text goes in first, thus the rows get short order keys. Then one save gives each
    // block its kind, depth, and styles, and keeps the keys.
    let blocks: Vec<Block> = (1..=LONG_NOTE_BLOCKS).map(long_note_block).collect();
    let texts = blocks.iter().map(|block| block.text().to_owned()).collect();
    let id = block_on(pages.add("10,000 blocks", texts))?;
    let (_, document) = block_on(pages.open(id))?;
    let mut before = None;
    let changed = document
        .blocks()
        .iter()
        .zip(blocks)
        .map(|(saved, block)| {
            let block = Block::new(saved.id(), block.text().to_owned())
                .with_spans(block.spans().clone())
                .with_kind(block.kind(), block.depth());
            (block, before.replace(saved.id()))
        })
        .collect();
    block_on(pages.save_blocks(id, changed, Vec::new()))?;

    let total = block_on(pages.list())?.len();
    println!(
        "Added {total} notes to {} in {:.0?}.",
        path.display(),
        started.elapsed()
    );
    Ok(())
}

/// Block `number` of the long note. Each group of 20 blocks has each kind and depths from 0 to
/// 2, and each block with text has each style, thus the speed check draws all of them.
fn long_note_block(number: usize) -> Block {
    let (kind, depth) = match (number - 1) % 20 {
        0 => (BlockKind::Heading1, 0),
        1 | 13 | 19 => (BlockKind::Paragraph, 0),
        2 => (BlockKind::BulletItem, 0),
        3 => (BlockKind::BulletItem, 1),
        4 => (BlockKind::BulletItem, 2),
        5 => (BlockKind::Paragraph, 2),
        6 => (BlockKind::NumberedItem, 0),
        7 | 8 => (BlockKind::NumberedItem, 1),
        9 => (BlockKind::Todo { checked: false }, 0),
        10 => (BlockKind::Todo { checked: true }, 1),
        11 => (BlockKind::Quote, 0),
        12 => (BlockKind::Heading2, 0),
        14 => (BlockKind::Heading3, 0),
        15 => (BlockKind::Heading4, 0),
        16 => (BlockKind::Code { language: None }, 0),
        17 => (BlockKind::Divider, 0),
        _ => (BlockKind::Paragraph, 1),
    };
    let text = match kind {
        BlockKind::Divider => String::new(),
        _ => paragraph(number),
    };
    // A code block has the colours of its language, not styles.
    let spans = match kind {
        BlockKind::Code { .. } => Spans::default(),
        _ => styles(&text, number),
    };
    Block::new(BlockId::new(), text)
        .with_spans(spans)
        .with_kind(kind, depth)
}

/// The styles of the words of `text`: 6 of each 8 words get a style, and each style shows in
/// each block. The colours change from block to block.
fn styles(text: &str, number: usize) -> Spans {
    let link: Arc<str> = Arc::from("https://example.com");
    let marks = |marks: &[Mark]| marks.iter().fold(Marks::default(), |all, &m| all.with(m));
    let colour = Colour::ALL[1 + number % (Colour::ALL.len() - 1)];
    let mut start = 0;
    let spans = text.split(' ').enumerate().filter_map(|(word, part)| {
        let range = start..start + part.len();
        start = range.end + 1;
        let style = match word % 8 {
            1 => InlineStyle {
                marks: marks(&[Mark::Bold]),
                ..InlineStyle::default()
            },
            2 => InlineStyle {
                marks: marks(&[Mark::Italic]),
                ..InlineStyle::default()
            },
            3 => InlineStyle {
                marks: marks(&[Mark::Underline]),
                colour,
                ..InlineStyle::default()
            },
            4 => InlineStyle {
                marks: marks(&[Mark::Code]),
                ..InlineStyle::default()
            },
            5 => InlineStyle {
                link: Some(link.clone()),
                ..InlineStyle::default()
            },
            6 => InlineStyle {
                marks: marks(&[Mark::Strikethrough, Mark::Bold, Mark::Italic]),
                highlight: colour,
                ..InlineStyle::default()
            },
            _ => return None,
        };
        Some(Span { range, style })
    });
    Spans::from_spans(spans).expect("the words come in the order of the text")
}

/// The text of block `number` of the long note: 8 to 67 words, thus the lines wrap to different
/// heights. The same number always gives the same text.
fn paragraph(number: usize) -> String {
    const WORDS: &[&str] = &[
        "the", "notes", "of", "a", "quiet", "mind", "grow", "slowly", "into", "clear", "ideas",
        "that", "connect", "across", "many", "pages", "and", "days", "while", "each", "small",
        "thought", "finds", "its", "place",
    ];
    // A multiplication by a prime number gives a spread of lengths with no visible pattern.
    let count = 8 + (number * 7919) % 60;
    let mut text = format!("{number}.");
    for index in 0..count {
        text.push(' ');
        text.push_str(WORDS[(number + index * 31) % WORDS.len()]);
    }
    text.push('.');
    text
}
