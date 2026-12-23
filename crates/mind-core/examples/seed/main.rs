//! What: This file is responsible for filling a database with test notes. It makes short notes, and
//! notes with accents and emoji. `long_note.rs` makes the note of 10,000 blocks, and `tree.rs` a tree
//! of 50,000 pages.
//! Why: the sidebar, the page view, and the speed check need notes before the app can make them.
//! How: `cargo run -p mind-core --example seed -- <database path>`. It adds each note in one
//! transaction through the notes API, and the long note in two. It stops if the database already has
//! notes, thus it does not add a second copy. With the word `tree` after the path, it also adds the
//! tree, and writes the file `preferences` next to the database, thus the pages of the tree are open
//! in the app. It never changes a `preferences` file that is there. Use a new folder for them.

mod long_note;
mod tree;

use std::{env, error::Error, path::Path, process, time::Instant};

use futures_executor::block_on;
use mind_core::{Database, PagesService};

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
    long_note::add(&db, &pages)?;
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
