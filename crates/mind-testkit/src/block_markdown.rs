//! The Markdown text of one block of each kind, in the forms of tech plan section 2.

use crate::block_sequence::{BlockKind, LinkTargets};
use crate::inline;
use crate::random::RandomSource;
use crate::words;

/// The empty name makes a code block with no language.
const CODE_LANGUAGES: &[&str] = &[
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
const CALLOUT_TYPES: &[&str] = &["note", "tip", "info", "warning", "important", "danger"];
const TABLE_COLUMN_ALIGNMENTS: &[&str] = &["---", ":---", ":---:", "---:"];

/// Returns ` ^id` for one block in 10, and an empty text for the other blocks.
fn random_block_id_suffix(random: &mut RandomSource) -> String {
    if random.succeeds_in_percent(10) {
        format!(" ^{}", words::random_block_id(random))
    } else {
        String::new()
    }
}

pub(crate) fn random_paragraph(random: &mut RandomSource, targets: LinkTargets<'_>) -> String {
    let line = inline::random_marked_line(random, targets.page_titles());
    let suffix = random_block_id_suffix(random);
    format!("{line}{suffix}")
}

/// Returns a heading of level 1–4.
pub(crate) fn random_heading(random: &mut RandomSource) -> String {
    let level = random.number_in(1..=4);
    let title = words::random_title(random);
    let suffix = random_block_id_suffix(random);
    format!("{} {title}{suffix}", "#".repeat(level))
}

pub(crate) fn random_quote(random: &mut RandomSource, targets: LinkTargets<'_>) -> String {
    format!(
        "> {}",
        inline::random_marked_line(random, targets.page_titles())
    )
}

pub(crate) fn random_callout(random: &mut RandomSource, targets: LinkTargets<'_>) -> String {
    let callout_type = random.pick_one(CALLOUT_TYPES);
    let title = words::random_title(random);
    let body = inline::random_marked_line(random, targets.page_titles());
    format!("> [!{callout_type}] {title}\n> {body}")
}

/// Returns an image with its caption in the alt text.
///
/// One image in 5 has no caption.
pub(crate) fn random_image(random: &mut RandomSource, targets: LinkTargets<'_>) -> String {
    let caption = if random.succeeds_in_percent(20) {
        String::new()
    } else {
        words::random_words(random, 1..=6)
    };
    let file = random.pick_one(targets.image_files());
    format!("![{caption}](_assets/{file})")
}

/// Returns a fenced code block of 1–8 lines.
pub(crate) fn random_code_block(random: &mut RandomSource) -> String {
    let language = *random.pick_one(CODE_LANGUAGES);
    let count = random.number_in(1..=8);
    let lines: Vec<String> = (0..count)
        .map(|_| random_code_line(random, language))
        .collect();
    format!("```{language}\n{}\n```", lines.join("\n"))
}

/// Returns one line of code in the syntax of `language`.
fn random_code_line(random: &mut RandomSource, language: &str) -> String {
    let name = words::random_block_id(random);
    let value = random.number_in(0..=999);
    match language {
        "rust" => format!("let {name} = {value}; // {}", words::random_word(random)),
        "python" => format!("{name} = {value}  # {}", words::random_word(random)),
        "typescript" => format!("const {name}: number = {value};"),
        "swift" => format!("let {name} = {value}"),
        "sql" => format!("SELECT {name} FROM pages WHERE id = {value};"),
        "bash" => format!("echo \"{name}\" > /tmp/{value}.txt"),
        "json" => format!("{{\"{name}\": {value}}}"),
        "yaml" => format!("{name}: {value}"),
        "go" => format!("{name} := {value}"),
        _ => words::random_words(random, 4..=4),
    }
}

/// Returns a table of 2–4 columns and 1–6 rows, with a mix of column alignments.
pub(crate) fn random_table(random: &mut RandomSource) -> String {
    let columns = random.number_in(2..=4);
    let header: Vec<String> = (0..columns)
        .map(|_| words::capitalize_first_letter(words::random_word(random)))
        .collect();
    let alignments: Vec<String> = (0..columns)
        .map(|_| String::from(*random.pick_one(TABLE_COLUMN_ALIGNMENTS)))
        .collect();
    let mut rows = vec![format_table_row(&header), format_table_row(&alignments)];
    for _ in 0..random.number_in(1..=6) {
        let cells: Vec<String> = (0..columns)
            .map(|_| words::random_words(random, 1..=3))
            .collect();
        rows.push(format_table_row(&cells));
    }
    rows.join("\n")
}

fn format_table_row(cells: &[String]) -> String {
    format!("| {} |", cells.join(" | "))
}

/// Returns a Heading 5, a Heading 6, or an HTML block.
pub(crate) fn random_raw_block(random: &mut RandomSource) -> String {
    match random.number_in(0..=2) {
        0 => format!("##### {}", words::random_title(random)),
        1 => format!("###### {}", words::random_title(random)),
        _ => {
            let note = words::random_word(random);
            let text = words::random_words(random, 2..=8);
            format!("<div data-note=\"{note}\">\n{text}\n</div>")
        }
    }
}

/// Returns one list item with the indent for its `depth`.
///
/// The item starts with a bullet, with `number`, or with a to-do box.
pub(crate) fn random_list_item(
    random: &mut RandomSource,
    targets: LinkTargets<'_>,
    kind: BlockKind,
    depth: usize,
    number: usize,
) -> String {
    let (indent, marker) = match kind {
        BlockKind::NumberedItem => ("   ", format!("{number}.")),
        BlockKind::ToDoItem if random.succeeds_in_percent(40) => ("  ", String::from("- [x]")),
        BlockKind::ToDoItem => ("  ", String::from("- [ ]")),
        _ => ("  ", String::from("-")),
    };
    let text = random_paragraph(random, targets);
    format!("{}{marker} {text}", indent.repeat(depth))
}

/// Returns the first line of a toggle or of a toggle heading.
///
/// `-` shows a closed toggle and `+` shows an open toggle.
pub(crate) fn random_toggle_first_line(random: &mut RandomSource, kind: BlockKind) -> String {
    let callout_type = match kind {
        BlockKind::ToggleHeading => format!("toggle-h{}", random.number_in(1..=4)),
        _ => String::from("toggle"),
    };
    let state = if random.succeeds_in_percent(70) {
        '-'
    } else {
        '+'
    };
    let title = words::random_title(random);
    format!("> [!{callout_type}]{state} {title}")
}

/// Puts one line in a callout body.
pub(crate) fn add_quote_marker(line: &str) -> String {
    if line.is_empty() {
        String::from(">")
    } else {
        format!("> {line}")
    }
}
