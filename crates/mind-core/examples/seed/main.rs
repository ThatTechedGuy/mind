//! What: This file is responsible for filling a database with test notes. It makes one note with
//! 10,000 blocks of each kind. Each block has styles. The note also has the blocks of Slice 4: a
//! closed toggle with 5,000 blocks, callouts, a tabs block, 20 pictures, 5 artifacts, and one
//! artifact of 1,000 lines. It also has the table of Slice 5: 1,000 rows and 3 columns.
//! Why: the sidebar, the page view, and the speed check need notes before the app can make them.
//! How: `cargo run -p mind-core --example seed -- <database path>`. It adds each note in one
//! transaction through the notes API, and the long note in two. The files of the pictures go in
//! first. It stops if the database already has notes, thus it does not add a second copy. With the
//! word `tree` after the path, it also adds the 50,000 pages of `tree.rs`. Use a new folder for them.

mod tree;

use std::{env, error::Error, path::Path, process, sync::Arc, time::Instant};

use futures_executor::block_on;
use mind_core::{AssetsService, Database, PagesService};
use mind_editor::{
    Artifact, Block, BlockId, BlockKind, Colour, InlineStyle, Mark, Marks, Picture, Span, Spans,
    Table,
};

/// The number of blocks in the long note.
const LONG_NOTE_BLOCKS: usize = 10_000;

/// The number of blocks in the closed toggle of the long note.
const TOGGLE_BLOCKS: usize = 5_000;

/// The number of pictures in the long note.
const PICTURES: usize = 20;

/// The number of lines of the long artifact.
const LONG_ARTIFACT_LINES: usize = 1_000;

/// The number of rows of the long table, with its header row.
const TABLE_ROWS: usize = 1_000;

/// The number of short numbered notes. With them, the sidebar list is taller than a window.
const NUMBERED_NOTES: usize = 30;

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (path, with_tree) = match args.as_slice() {
        [path] => (path, false),
        [path, tree] if tree == "tree" => (path, true),
        _ => {
            eprintln!("usage: cargo run -p mind-core --example seed -- <database path> [tree]");
            process::exit(2);
        }
    };
    if let Err(error) = seed(Path::new(path), with_tree) {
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

fn seed(path: &Path, with_tree: bool) -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let db = Database::open(path)?;
    let pages = PagesService::new(&db);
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
    let assets = AssetsService::new(&db);
    let pictures = (0..PICTURES)
        .map(|number| {
            let (w, h) = (
                320 + 40 * (number as u32 % 5),
                180 + 30 * (number as u32 % 3),
            );
            let asset = block_on(assets.add(png(w, h, number)))?;
            Ok(Picture::new(asset.id, asset.size))
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let blocks = long_note(&pictures);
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
    if with_tree {
        tree::add(&pages, path)?;
    }

    let total = block_on(pages.list())?.len();
    println!(
        "Added {total} notes to {} in {:.0?}.",
        path.display(),
        started.elapsed()
    );
    Ok(())
}

/// The blocks of the long note: the 10,000 blocks of `long_note_block`, with the blocks of
/// Slice 4 and 5 among them. After block 20 comes one block of each new kind, the closed toggle,
/// the long artifact, and the long table, thus they are near the top. After each 500 blocks comes a callout and a
/// picture, and after each 2,000 blocks an artifact, which shows its page or its code.
fn long_note(pictures: &[Picture]) -> Vec<Block> {
    let block = |kind, depth, text: &str| {
        Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
    };
    let mut blocks = Vec::with_capacity(LONG_NOTE_BLOCKS + TOGGLE_BLOCKS + 100);
    for number in 1..=LONG_NOTE_BLOCKS {
        blocks.push(long_note_block(number));
        let group = number / 500;
        if number == 20 {
            let callout = BlockKind::Callout {
                colour: Colour::Gray,
            };
            blocks.extend([
                block(callout, 0, "A callout near the top of the long note."),
                block(BlockKind::Tabs { active: 0 }, 0, ""),
                block(BlockKind::Tab, 1, "First tab"),
                block(BlockKind::Paragraph, 2, "The text of the first tab."),
                block(BlockKind::Paragraph, 2, "More text of the first tab."),
                block(BlockKind::Tab, 1, "Second tab"),
                block(BlockKind::Paragraph, 2, "The text of the second tab."),
                block(BlockKind::Image(pictures[0]), 0, ""),
                block(artifact(true), 0, &small_html(0)),
                block(
                    BlockKind::Toggle { open: false },
                    0,
                    "A closed toggle with 5,000 blocks",
                ),
            ]);
            // The blocks of the toggle are the blocks of the note one level deeper.
            blocks.extend((1..=TOGGLE_BLOCKS).map(|child| {
                let child = long_note_block(LONG_NOTE_BLOCKS + child);
                let (kind, depth) = (child.kind(), child.depth());
                child.with_kind(kind, depth + 1)
            }));
            blocks.push(block(artifact(false), 0, &long_html()));
            blocks.extend(long_table());
        } else if number % 500 == 0 {
            let colour = Colour::ALL[1 + group % (Colour::ALL.len() - 1)];
            let text = format!("Callout {group} of the long note.");
            blocks.push(block(BlockKind::Callout { colour }, 0, &text));
            if let Some(&picture) = pictures.get(group) {
                blocks.push(block(BlockKind::Image(picture), 0, ""));
            }
            if group % 4 == 0 && group < 20 {
                blocks.push(block(artifact(group % 8 == 0), 0, &small_html(group)));
            }
        }
    }
    blocks
}

/// A table of `TABLE_ROWS` rows with a header row and 3 columns: a name, a number, and a note
/// with a bold word. The names and the numbers are not in order, thus a sort moves most rows.
fn long_table() -> Vec<Block> {
    let values = Table {
        header_row: true,
        ..Table::NEW
    };
    let cell = |text: String| Block::new(BlockId::new(), text).with_kind(BlockKind::CELL, 2);
    let mut blocks =
        vec![Block::new(BlockId::new(), String::new()).with_kind(BlockKind::Table(values), 0)];
    for row in 0..TABLE_ROWS {
        blocks.push(Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, 1));
        let texts = match row {
            0 => ["Name".to_owned(), "Count".to_owned(), "Note".to_owned()],
            _ => {
                let words: Vec<String> = paragraph(row)
                    .split(' ')
                    .skip(1)
                    .map(str::to_owned)
                    .collect();
                let name = format!("{} {row}", words[0]);
                // A multiplication by a prime number gives numbers with no order.
                let count = (row * 7919 % 10_007).to_string();
                [name, count, words[1..6].join(" ")]
            }
        };
        for (column, text) in texts.into_iter().enumerate() {
            let block = cell(text);
            blocks.push(match column {
                2 if row > 0 => {
                    let spans = styles(block.text(), row);
                    block.with_spans(spans)
                }
                _ => block,
            });
        }
    }
    blocks
}

/// The kind of a new artifact that shows its page when `page` is true, else its code.
fn artifact(page: bool) -> BlockKind {
    BlockKind::Artifact(Artifact {
        page,
        ..Artifact::NEW
    })
}

/// A short HTML page with a style, a button, and a script, which differs for each `number`.
fn small_html(number: usize) -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Artifact {number}</title>
<style>
  body {{ font: 15px/1.5 -apple-system, sans-serif; margin: 24px; color: #222; }}
  button {{ padding: 6px 12px; border-radius: 6px; border: 1px solid #ccc; }}
  .count {{ font-weight: 600; color: hsl({hue}, 60%, 40%); }}
</style>
</head>
<body>
<h1>Artifact {number}</h1>
<p>A click on the button adds one to the count: <span class="count">0</span>.</p>
<button type="button">Add one</button>
<script>
  const count = document.querySelector('.count');
  document.querySelector('button').addEventListener('click', () => {{
    count.textContent = String(Number(count.textContent) + 1);
  }});
</script>
</body>
</html>"#,
        hue = number * 37 % 360,
    )
}

/// An HTML page of `LONG_ARTIFACT_LINES` lines: a style, many rows of text, and a script.
fn long_html() -> String {
    let head = [
        "<!doctype html>",
        "<html lang=\"en\">",
        "<head>",
        "<meta charset=\"utf-8\">",
        "<title>The long artifact</title>",
        "<style>",
        "  body { font: 15px/1.5 -apple-system, sans-serif; margin: 24px; color: #222; }",
        "  .row { display: flex; gap: 12px; padding: 4px 0; border-bottom: 1px solid #eee; }",
        "  .name { width: 120px; font-weight: 600; }",
        "</style>",
        "</head>",
        "<body>",
        "<h1>The long artifact</h1>",
    ];
    let tail = [
        "<script>",
        "  document.querySelectorAll('.row').forEach((row, index) => {",
        "    if (index % 2 === 1) row.style.background = '#fafafa';",
        "  });",
        "</script>",
        "</body>",
        "</html>",
    ];
    let rows = LONG_ARTIFACT_LINES - head.len() - tail.len();
    let mut lines: Vec<String> = head.iter().map(|&line| line.to_owned()).collect();
    lines.extend((1..=rows).map(|row| {
        let text = paragraph(row);
        let words: Vec<&str> = text.split(' ').skip(1).take(10).collect();
        format!(
            "<div class=\"row\" data-row=\"{row}\"><span class=\"name\">Row {row}</span><span>{}</span></div>",
            words.join(" ")
        )
    }));
    lines.extend(tail.iter().map(|&line| line.to_owned()));
    lines.join("\n")
}

/// The CRC-32 of `bytes`, which each chunk of a PNG ends with.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// A PNG of `w` by `h` pixels in one colour, which differs for each `number`. Its data is in
/// stored deflate blocks, thus the example needs no encoder.
fn png(w: u32, h: u32, number: usize) -> Vec<u8> {
    let pixel = [
        (40 + number * 50 % 200) as u8,
        (60 + number * 90 % 180) as u8,
        160,
        255,
    ];
    let row = 1 + w as usize * 4;
    let raw: Vec<u8> = (0..h as usize * row)
        .map(|at| match at % row {
            0 => 0,
            x => pixel[(x - 1) % 4],
        })
        .collect();
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<_> = raw.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        let len = block.len() as u16;
        zlib.push(u8::from(index + 1 == blocks.len()));
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        file.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = file.len();
        file.extend_from_slice(name);
        file.extend_from_slice(data);
        let crc = crc32(&file[start..]);
        file.extend_from_slice(&crc.to_be_bytes());
    };
    let mut header = w.to_be_bytes().to_vec();
    header.extend_from_slice(&h.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    file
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
