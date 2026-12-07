//! What: fills a database with test notes, and one note with 10,000 paragraphs.
//! Why: the sidebar, the page view, and the speed check need notes before the app can make them.
//! How: `cargo run -p mind-core --example seed -- <database path>`. It adds each note in one
//! transaction through the notes API. It stops if the database already has notes, thus it does
//! not add a second copy.

use std::{env, error::Error, path::Path, process, time::Instant};

use futures_executor::block_on;
use mind_core::{Store, notes};

/// The number of paragraphs in the long note.
const LONG_NOTE_PARAGRAPHS: usize = 10_000;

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
    let store = Store::open(path)?;
    let found = block_on(notes::list(&store))?.len();
    if found > 0 {
        return Err(format!("{} already has {found} notes", path.display()).into());
    }

    let lines = |items: &[&str]| items.iter().map(|&item| item.to_owned()).collect();
    block_on(notes::add(
        &store,
        "Welcome to Mind",
        lines(&[
            "This note comes from the seed example.",
            "Each line here is one paragraph.",
        ]),
    ))?;
    block_on(notes::add(
        &store,
        "Groceries",
        lines(&["Milk", "Eggs", "Bread", "Coffee"]),
    ))?;
    block_on(notes::add(
        &store,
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
    block_on(notes::add(&store, "Emoji test 😀", emoji))?;
    block_on(notes::add(
        &store,
        "🎉",
        lines(&["The title is only one emoji."]),
    ))?;
    block_on(notes::add(
        &store,
        "👨‍👩‍👧‍👦 Title that starts with a joined emoji",
        lines(&["A caret at the start of the title must not stop inside the family."]),
    ))?;
    block_on(notes::add(&store, "Empty note", Vec::new()))?;
    block_on(notes::add(&store, "", lines(&["This note has no title."])))?;
    block_on(notes::add(
        &store,
        "A note with a very long title that does not fit in the width of the sidebar",
        lines(&["The sidebar must cut this title."]),
    ))?;
    for number in 1..=NUMBERED_NOTES {
        block_on(notes::add(
            &store,
            &format!("Test note {number}"),
            vec![format!("The text of test note {number}.")],
        ))?;
    }
    block_on(notes::add(
        &store,
        "10,000 paragraphs",
        (1..=LONG_NOTE_PARAGRAPHS).map(paragraph).collect(),
    ))?;

    let total = block_on(notes::list(&store))?.len();
    println!(
        "Added {total} notes to {} in {:.0?}.",
        path.display(),
        started.elapsed()
    );
    Ok(())
}

/// Paragraph `number` of the long note: 8 to 67 words, thus the lines wrap to different heights.
/// The same number always gives the same text.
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
