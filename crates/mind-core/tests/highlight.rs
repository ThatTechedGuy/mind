//! Tests of the code colours: each language gives the correct token kinds to a sample.

use std::thread;

use mind_core::contract::code_colours::{CodeColourRange, CodeHighlighter, CodeTokenKind};
use mind_core::highlight::TreeSitterHighlighter;

/// Highlights `code` and checks that each expected text has its token kind.
///
/// Each expected text is found after the previous one, thus a text can occur more than once.
/// A range of the expected kind must cover all of the text.
fn assert_token_kinds(language_name: &str, code: &str, expected: &[(&str, CodeTokenKind)]) {
    let colour_ranges = TreeSitterHighlighter.highlight_code(language_name, code);
    assert_ranges_are_ordered(&colour_ranges);
    let mut search_start = 0;
    for &(text, token_kind) in expected {
        let text_start = search_start
            + code[search_start..]
                .find(text)
                .unwrap_or_else(|| panic!("{text:?} is not in the {language_name} sample"));
        let text_end = text_start + text.len();
        let covering_range = colour_ranges.iter().find(|colour_range| {
            let byte_range = colour_range.byte_range();
            byte_range.start <= text_start && text_end <= byte_range.end
        });
        assert_eq!(
            covering_range.map(CodeColourRange::token_kind),
            Some(token_kind),
            "{language_name}: {text:?} at {text_start}; ranges: {}",
            describe_ranges(code, &colour_ranges),
        );
        search_start = text_end;
    }
}

#[test]
fn typescript_sample_gets_token_kinds() {
    let code = r#"// Load one user from the server.
interface User {
  name: string;
  age: number;
}

const MAX_RETRIES = 3;

export async function loadUser(id: number): Promise<User> {
  const response = await fetch(`/users/${id}`);
  if (!response.ok) return { name: "unknown", age: 0 };
  return response.json();
}
"#;
    assert_token_kinds(
        "typescript",
        code,
        &[
            ("// Load one user from the server.", CodeTokenKind::Comment),
            ("interface", CodeTokenKind::Keyword),
            ("User", CodeTokenKind::Type),
            ("name", CodeTokenKind::Property),
            ("string", CodeTokenKind::Type),
            ("const", CodeTokenKind::Keyword),
            ("MAX_RETRIES", CodeTokenKind::Constant),
            ("3", CodeTokenKind::Number),
            ("export", CodeTokenKind::Keyword),
            ("async", CodeTokenKind::Keyword),
            ("function", CodeTokenKind::Keyword),
            ("loadUser", CodeTokenKind::Function),
            ("id", CodeTokenKind::Variable),
            ("Promise", CodeTokenKind::Type),
            ("await", CodeTokenKind::Keyword),
            ("fetch", CodeTokenKind::Function),
            ("`/users/", CodeTokenKind::String),
            ("if", CodeTokenKind::Keyword),
            ("ok", CodeTokenKind::Property),
            ("return", CodeTokenKind::Keyword),
            ("\"unknown\"", CodeTokenKind::String),
            ("0", CodeTokenKind::Number),
            ("json", CodeTokenKind::Function),
        ],
    );
}

#[test]
fn tsx_sample_gets_token_kinds() {
    let code = r#"// Show the name of one user.
type Props = { name: string; count: number };

export function Greeting({ name, count }: Props) {
  const label: string = "Hello";
  return (
    <div className="greeting" hidden={false}>
      {label}, {name}: {count + 1}
    </div>
  );
}
"#;
    assert_token_kinds(
        "tsx",
        code,
        &[
            ("// Show the name of one user.", CodeTokenKind::Comment),
            ("type", CodeTokenKind::Keyword),
            ("Props", CodeTokenKind::Type),
            ("name", CodeTokenKind::Property),
            ("string", CodeTokenKind::Type),
            ("export", CodeTokenKind::Keyword),
            ("function", CodeTokenKind::Keyword),
            ("Props", CodeTokenKind::Type),
            ("const", CodeTokenKind::Keyword),
            ("\"Hello\"", CodeTokenKind::String),
            ("return", CodeTokenKind::Keyword),
            ("\"greeting\"", CodeTokenKind::String),
            ("false", CodeTokenKind::Constant),
            ("1", CodeTokenKind::Number),
        ],
    );
    assert_token_kinds(
        "tsx",
        code,
        &[
            ("Greeting", CodeTokenKind::Function),
            ("div", CodeTokenKind::Tag),
            ("className", CodeTokenKind::Attribute),
            ("hidden", CodeTokenKind::Attribute),
            ("div", CodeTokenKind::Tag),
        ],
    );
}

#[test]
fn javascript_sample_gets_token_kinds() {
    let code = r#"// Count the words in a text.
const MAX_WORDS = 100;

class WordCounter {
  constructor(text) {
    this.text = text;
  }

  countWords() {
    const words = this.text.split(/\s+/);
    return words.length > MAX_WORDS ? null : words.length;
  }
}

console.log(new WordCounter("one two").countWords(), true);
"#;
    assert_token_kinds(
        "javascript",
        code,
        &[
            ("// Count the words in a text.", CodeTokenKind::Comment),
            ("const", CodeTokenKind::Keyword),
            ("MAX_WORDS", CodeTokenKind::Constant),
            ("100", CodeTokenKind::Number),
            ("class", CodeTokenKind::Keyword),
            ("WordCounter", CodeTokenKind::Type),
            ("text", CodeTokenKind::Variable),
            ("text", CodeTokenKind::Property),
            ("countWords", CodeTokenKind::Function),
            ("split", CodeTokenKind::Function),
            ("\\s+", CodeTokenKind::String),
            ("return", CodeTokenKind::Keyword),
            ("length", CodeTokenKind::Property),
            ("null", CodeTokenKind::Constant),
            ("new", CodeTokenKind::Keyword),
            ("WordCounter", CodeTokenKind::Type),
            ("\"one two\"", CodeTokenKind::String),
            ("countWords", CodeTokenKind::Function),
            ("true", CodeTokenKind::Constant),
        ],
    );
}

#[test]
fn jsx_sample_gets_token_kinds() {
    let code = r#"// Show a list of tasks.
export default function TaskList({ tasks }) {
  const total = tasks.length;
  return (
    <ul className="tasks">
      {tasks.map((task) => (
        <li key={task.id}>{task.title}</li>
      ))}
      <p>Total: {total * 2}</p>
    </ul>
  );
}
"#;
    assert_token_kinds(
        "jsx",
        code,
        &[
            ("// Show a list of tasks.", CodeTokenKind::Comment),
            ("export", CodeTokenKind::Keyword),
            ("default", CodeTokenKind::Keyword),
            ("function", CodeTokenKind::Keyword),
            ("const", CodeTokenKind::Keyword),
            ("length", CodeTokenKind::Property),
            ("return", CodeTokenKind::Keyword),
            ("\"tasks\"", CodeTokenKind::String),
            ("map", CodeTokenKind::Function),
            ("=>", CodeTokenKind::Operator),
            ("id", CodeTokenKind::Property),
            ("2", CodeTokenKind::Number),
        ],
    );
    assert_token_kinds(
        "jsx",
        code,
        &[
            ("TaskList", CodeTokenKind::Function),
            ("ul", CodeTokenKind::Tag),
            ("className", CodeTokenKind::Attribute),
            ("li", CodeTokenKind::Tag),
            ("key", CodeTokenKind::Attribute),
            ("p", CodeTokenKind::Tag),
            ("ul", CodeTokenKind::Tag),
        ],
    );
}

#[test]
fn html_sample_gets_token_kinds() {
    let code = r#"<!DOCTYPE html>
<html lang="en">
  <!-- The page header. -->
  <head>
    <title>Mind</title>
  </head>
  <body>
    <a href="https://example.com" class="link">Open</a>
  </body>
</html>
"#;
    assert_token_kinds(
        "html",
        code,
        &[
            ("<!DOCTYPE html", CodeTokenKind::Constant),
            ("html", CodeTokenKind::Tag),
            ("lang", CodeTokenKind::Attribute),
            ("en", CodeTokenKind::String),
            ("<!-- The page header. -->", CodeTokenKind::Comment),
            ("head", CodeTokenKind::Tag),
            ("title", CodeTokenKind::Tag),
            ("href", CodeTokenKind::Attribute),
            ("https://example.com", CodeTokenKind::String),
            ("class", CodeTokenKind::Attribute),
            ("body", CodeTokenKind::Tag),
        ],
    );
}

#[test]
fn css_sample_gets_token_kinds() {
    let code = r#"/* The card of a page. */
@media (max-width: 600px) {
  .card > h1 {
    color: #333;
    font-family: "Inter", sans-serif;
    margin: 0 auto !important;
    width: calc(100% - 2rem);
  }
}
"#;
    assert_token_kinds(
        "css",
        code,
        &[
            ("/* The card of a page. */", CodeTokenKind::Comment),
            ("@media", CodeTokenKind::Keyword),
            ("max-width", CodeTokenKind::Property),
            ("600", CodeTokenKind::Number),
            ("h1", CodeTokenKind::Tag),
            ("color", CodeTokenKind::Property),
            ("font-family", CodeTokenKind::Property),
            ("\"Inter\"", CodeTokenKind::String),
            ("margin", CodeTokenKind::Property),
            ("0", CodeTokenKind::Number),
            ("!important", CodeTokenKind::Keyword),
            ("calc", CodeTokenKind::Function),
            ("100", CodeTokenKind::Number),
        ],
    );
}

#[test]
fn rust_sample_gets_token_kinds() {
    let code = r#"// The largest size of a page.
const MAX_SIZE: usize = 4096;
static VERBOSE: bool = false;

struct Page {
    title: String,
}

fn read_title(page: &Page) -> Option<&str> {
    let is_empty = page.title.is_empty();
    if is_empty { return None; }
    println!("title: {}", page.title);
    Some(&page.title)
}
"#;
    assert_token_kinds(
        "rust",
        code,
        &[
            ("// The largest size of a page.", CodeTokenKind::Comment),
            ("const", CodeTokenKind::Keyword),
            ("usize", CodeTokenKind::Type),
            ("static", CodeTokenKind::Keyword),
            ("bool", CodeTokenKind::Type),
            ("false", CodeTokenKind::Constant),
            ("struct", CodeTokenKind::Keyword),
            ("Page", CodeTokenKind::Type),
            ("title", CodeTokenKind::Property),
            ("String", CodeTokenKind::Type),
            ("fn", CodeTokenKind::Keyword),
            ("read_title", CodeTokenKind::Function),
            ("Page", CodeTokenKind::Type),
            ("Option", CodeTokenKind::Type),
            ("let", CodeTokenKind::Keyword),
            ("title", CodeTokenKind::Property),
            ("is_empty", CodeTokenKind::Function),
            ("if", CodeTokenKind::Keyword),
            ("return", CodeTokenKind::Keyword),
            ("println!", CodeTokenKind::Function),
            ("\"title: {}\"", CodeTokenKind::String),
        ],
    );
    assert_token_kinds(
        "rust",
        code,
        &[
            ("MAX_SIZE", CodeTokenKind::Constant),
            ("4096", CodeTokenKind::Number),
            ("VERBOSE", CodeTokenKind::Constant),
        ],
    );
}

#[test]
fn c_sample_gets_token_kinds() {
    let code = r#"#include <stdio.h>

/* The number of pages in a vault. */
#define PAGE_COUNT 12

static int verbose = false;

struct page {
    int size;
};

static int count_pages(const char *name) {
    for (int index = 0; index < PAGE_COUNT; index++) {
        printf("%s\n", name);
    }
    return NULL == name;
}
"#;
    assert_token_kinds(
        "c",
        code,
        &[
            ("#include", CodeTokenKind::Keyword),
            ("<stdio.h>", CodeTokenKind::String),
            (
                "/* The number of pages in a vault. */",
                CodeTokenKind::Comment,
            ),
            ("#define", CodeTokenKind::Keyword),
            ("PAGE_COUNT", CodeTokenKind::Constant),
            ("struct", CodeTokenKind::Keyword),
            ("page", CodeTokenKind::Type),
            ("int", CodeTokenKind::Type),
            ("size", CodeTokenKind::Property),
            ("static", CodeTokenKind::Keyword),
            ("int", CodeTokenKind::Type),
            ("count_pages", CodeTokenKind::Function),
            ("const", CodeTokenKind::Keyword),
            ("char", CodeTokenKind::Type),
            ("for", CodeTokenKind::Keyword),
            ("0", CodeTokenKind::Number),
            ("PAGE_COUNT", CodeTokenKind::Constant),
            ("printf", CodeTokenKind::Function),
            ("\"%s\\n\"", CodeTokenKind::String),
            ("return", CodeTokenKind::Keyword),
            ("NULL", CodeTokenKind::Constant),
        ],
    );
    assert_token_kinds("c", code, &[("false", CodeTokenKind::Constant)]);
}

#[test]
fn cpp_sample_gets_token_kinds() {
    let code = r#"#include <string>

// A page of the vault.
namespace vault {
class Page {
public:
    std::string title;
    bool is_open() const { return true; }
};
}

int main() {
    auto page = new vault::Page();
    page->title = "Notes";
    return page->is_open() ? 0 : 1;
}
"#;
    assert_token_kinds(
        "cpp",
        code,
        &[
            ("#include", CodeTokenKind::Keyword),
            ("// A page of the vault.", CodeTokenKind::Comment),
            ("namespace", CodeTokenKind::Keyword),
            ("class", CodeTokenKind::Keyword),
            ("Page", CodeTokenKind::Type),
            ("public", CodeTokenKind::Keyword),
            ("string", CodeTokenKind::Type),
            ("title", CodeTokenKind::Property),
            ("bool", CodeTokenKind::Type),
            ("is_open", CodeTokenKind::Function),
            ("return", CodeTokenKind::Keyword),
            ("int", CodeTokenKind::Type),
            ("main", CodeTokenKind::Function),
            ("auto", CodeTokenKind::Type),
            ("new", CodeTokenKind::Keyword),
            ("Page", CodeTokenKind::Type),
            ("title", CodeTokenKind::Property),
            ("\"Notes\"", CodeTokenKind::String),
            ("is_open", CodeTokenKind::Function),
            ("0", CodeTokenKind::Number),
        ],
    );
    assert_token_kinds(
        "cpp",
        code,
        &[
            ("namespace", CodeTokenKind::Keyword),
            ("vault", CodeTokenKind::Type),
            ("true", CodeTokenKind::Constant),
            ("new", CodeTokenKind::Keyword),
            ("vault", CodeTokenKind::Type),
        ],
    );
}

#[test]
fn java_sample_gets_token_kinds() {
    let code = r#"import java.util.List;

/** A page of the vault. */
public class Page {
    private static final int MAX_SIZE = 4096;
    private String title;

    @Override
    public String toString() {
        // Show the title when it is set.
        if (title == null) { return "untitled"; }
        return title.trim();
    }
}
"#;
    assert_token_kinds(
        "java",
        code,
        &[
            ("import", CodeTokenKind::Keyword),
            ("/** A page of the vault. */", CodeTokenKind::Comment),
            ("public", CodeTokenKind::Keyword),
            ("class", CodeTokenKind::Keyword),
            ("Page", CodeTokenKind::Type),
            ("static", CodeTokenKind::Keyword),
            ("int", CodeTokenKind::Type),
            ("MAX_SIZE", CodeTokenKind::Constant),
            ("4096", CodeTokenKind::Number),
            ("String", CodeTokenKind::Type),
            ("Override", CodeTokenKind::Attribute),
            ("String", CodeTokenKind::Type),
            ("toString", CodeTokenKind::Function),
            ("// Show the title when it is set.", CodeTokenKind::Comment),
            ("if", CodeTokenKind::Keyword),
            ("null", CodeTokenKind::Constant),
            ("return", CodeTokenKind::Keyword),
            ("\"untitled\"", CodeTokenKind::String),
            ("trim", CodeTokenKind::Function),
        ],
    );
    assert_token_kinds("java", code, &[("title", CodeTokenKind::Property)]);
}

const KOTLIN_SAMPLE: &str = r#"import kotlin.math.max

// Counts the words of a note.
data class Note(val title: String, val words: Int)

fun longestNote(notes: List<Note>): Note? {
    var best: Note? = null
    for (note in notes) {
        if (best == null || note.words > max(best.words, 10)) {
            best = note
        }
    }
    println("Found: ${best?.title}")
    return best
}
"#;

#[test]
fn kotlin_sample_gets_token_kinds() {
    assert_token_kinds(
        "kotlin",
        KOTLIN_SAMPLE,
        &[
            ("import", CodeTokenKind::Keyword),
            ("// Counts the words of a note.", CodeTokenKind::Comment),
            ("data", CodeTokenKind::Keyword),
            ("class", CodeTokenKind::Keyword),
            ("val", CodeTokenKind::Keyword),
            ("String", CodeTokenKind::Type),
            ("fun", CodeTokenKind::Keyword),
            ("longestNote", CodeTokenKind::Function),
            ("notes", CodeTokenKind::Variable),
            ("List", CodeTokenKind::Type),
            ("Note", CodeTokenKind::Type),
            ("var", CodeTokenKind::Keyword),
            ("null", CodeTokenKind::Constant),
            ("for", CodeTokenKind::Keyword),
            ("if", CodeTokenKind::Keyword),
            ("==", CodeTokenKind::Operator),
            ("words", CodeTokenKind::Property),
            ("max", CodeTokenKind::Function),
            ("10", CodeTokenKind::Number),
            ("println", CodeTokenKind::Function),
            ("\"Found: ", CodeTokenKind::String),
            ("return", CodeTokenKind::Keyword),
        ],
    );
}

const YAML_SAMPLE: &str = r#"# The settings of the vault.
version: 2
name: "Personal notes"
sync:
  enabled: true
  interval: 1.5
  server: null
folders:
  - daily
  - 'projects'
"#;

#[test]
fn yaml_sample_gets_token_kinds() {
    assert_token_kinds(
        "yaml",
        YAML_SAMPLE,
        &[
            ("# The settings of the vault.", CodeTokenKind::Comment),
            ("version", CodeTokenKind::Property),
            (":", CodeTokenKind::Punctuation),
            ("2", CodeTokenKind::Number),
            ("name", CodeTokenKind::Property),
            ("\"Personal notes\"", CodeTokenKind::String),
            ("sync", CodeTokenKind::Property),
            ("enabled", CodeTokenKind::Property),
            ("true", CodeTokenKind::Constant),
            ("interval", CodeTokenKind::Property),
            ("1.5", CodeTokenKind::Number),
            ("server", CodeTokenKind::Property),
            ("null", CodeTokenKind::Constant),
            ("folders", CodeTokenKind::Property),
            ("-", CodeTokenKind::Punctuation),
            ("daily", CodeTokenKind::String),
            ("'projects'", CodeTokenKind::String),
        ],
    );
}

const JSON_SAMPLE: &str = r#"{
  "name": "mind",
  "version": 3,
  "ratio": 0.75,
  "private": true,
  "owner": null,
  "tags": ["notes", "markdown"]
}
"#;

#[test]
fn json_sample_gets_token_kinds() {
    assert_token_kinds(
        "json",
        JSON_SAMPLE,
        &[
            ("\"mind\"", CodeTokenKind::String),
            ("3", CodeTokenKind::Number),
            ("0.75", CodeTokenKind::Number),
            ("true", CodeTokenKind::Constant),
            ("null", CodeTokenKind::Constant),
            ("\"notes\"", CodeTokenKind::String),
        ],
    );
    assert_token_kinds(
        "json",
        JSON_SAMPLE,
        &[
            ("\"name\"", CodeTokenKind::Property),
            ("\"version\"", CodeTokenKind::Property),
            ("\"tags\"", CodeTokenKind::Property),
        ],
    );
}

const BASH_SAMPLE: &str = r#"#!/bin/bash
# Copies the notes to the backup folder.
backup_notes() {
    local target="$HOME/backup"
    if [ ! -d "$target" ]; then
        mkdir -p "$target"
    fi
    for file in *.md; do
        cp "$file" "$target" 2>/dev/null
    done
}
backup_notes
echo 'Done' | tee log.txt
"#;

/// The kinds that the Bash sample and the zsh sample must get.
const BASH_EXPECTED_KINDS: [(&str, CodeTokenKind); 14] = [
    (
        "# Copies the notes to the backup folder.",
        CodeTokenKind::Comment,
    ),
    ("backup_notes", CodeTokenKind::Function),
    ("/backup\"", CodeTokenKind::String),
    ("if", CodeTokenKind::Keyword),
    ("then", CodeTokenKind::Keyword),
    ("mkdir", CodeTokenKind::Function),
    ("-p", CodeTokenKind::Constant),
    ("fi", CodeTokenKind::Keyword),
    ("for", CodeTokenKind::Keyword),
    ("do", CodeTokenKind::Keyword),
    ("cp", CodeTokenKind::Function),
    ("done", CodeTokenKind::Keyword),
    ("echo", CodeTokenKind::Function),
    ("'Done'", CodeTokenKind::String),
];

#[test]
fn bash_sample_gets_token_kinds() {
    assert_token_kinds("bash", BASH_SAMPLE, &BASH_EXPECTED_KINDS);
    assert_token_kinds(
        "bash",
        BASH_SAMPLE,
        &[
            ("target", CodeTokenKind::Variable),
            ("HOME", CodeTokenKind::Variable),
            ("target", CodeTokenKind::Variable),
            ("file", CodeTokenKind::Variable),
        ],
    );
    assert_token_kinds(
        "bash",
        BASH_SAMPLE,
        &[("2", CodeTokenKind::Number), ("|", CodeTokenKind::Operator)],
    );
}

#[test]
fn zsh_uses_the_bash_grammar() {
    assert_token_kinds("zsh", BASH_SAMPLE, &BASH_EXPECTED_KINDS);
    assert_eq!(
        TreeSitterHighlighter.highlight_code("zsh", BASH_SAMPLE),
        TreeSitterHighlighter.highlight_code("bash", BASH_SAMPLE),
    );
}

const PYTHON_SAMPLE: &str = r#"import os

MAX_NOTES = 100


class NoteIndex:
    """Keeps the titles of the notes."""

    def add_note(self, title: str, size: int = 0) -> bool:
        # Ignore an empty title.
        if not title or size > MAX_NOTES:
            return False
        self.titles.append(title)
        print(f"Added {title}")
        return True
"#;

/// The kinds that each name of Python must get, in upper case or in lower case.
const PYTHON_EXPECTED_KINDS: [(&str, CodeTokenKind); 21] = [
    ("import", CodeTokenKind::Keyword),
    ("MAX_NOTES", CodeTokenKind::Constant),
    ("=", CodeTokenKind::Operator),
    ("100", CodeTokenKind::Number),
    ("class", CodeTokenKind::Keyword),
    ("NoteIndex", CodeTokenKind::Type),
    (
        "\"\"\"Keeps the titles of the notes.\"\"\"",
        CodeTokenKind::String,
    ),
    ("def", CodeTokenKind::Keyword),
    ("add_note", CodeTokenKind::Function),
    ("title", CodeTokenKind::Variable),
    ("str", CodeTokenKind::Type),
    ("int", CodeTokenKind::Type),
    ("0", CodeTokenKind::Number),
    ("bool", CodeTokenKind::Type),
    ("# Ignore an empty title.", CodeTokenKind::Comment),
    ("if", CodeTokenKind::Keyword),
    ("not", CodeTokenKind::Operator),
    ("False", CodeTokenKind::Constant),
    ("titles", CodeTokenKind::Property),
    ("print", CodeTokenKind::Function),
    ("True", CodeTokenKind::Constant),
];

#[test]
fn python_sample_gets_token_kinds() {
    assert_token_kinds("python", PYTHON_SAMPLE, &PYTHON_EXPECTED_KINDS);
    assert_token_kinds(
        "python",
        PYTHON_SAMPLE,
        &[("append", CodeTokenKind::Function)],
    );
}

#[test]
fn upper_case_language_name_gets_token_kinds() {
    assert_token_kinds("Python", PYTHON_SAMPLE, &PYTHON_EXPECTED_KINDS);
    assert_token_kinds("PYTHON", PYTHON_SAMPLE, &PYTHON_EXPECTED_KINDS);
}

#[test]
fn go_sample_gets_token_kinds() {
    let code = r#"// Package shapes measures shapes.
package shapes

import "fmt"

type Point struct {
	X int
}

func Describe(point Point) string {
	visible := true
	return fmt.Sprintf("x=%d", point.X+10)
}
"#;
    assert_token_kinds(
        "go",
        code,
        &[
            ("// Package shapes measures shapes.", CodeTokenKind::Comment),
            ("package", CodeTokenKind::Keyword),
            ("\"fmt\"", CodeTokenKind::String),
            ("type", CodeTokenKind::Keyword),
            ("Point", CodeTokenKind::Type),
            ("struct", CodeTokenKind::Keyword),
            ("X", CodeTokenKind::Property),
            ("int", CodeTokenKind::Type),
            ("func", CodeTokenKind::Keyword),
            ("point", CodeTokenKind::Variable),
            ("Point", CodeTokenKind::Type),
            ("string", CodeTokenKind::Type),
            (":=", CodeTokenKind::Operator),
            ("true", CodeTokenKind::Constant),
            ("return", CodeTokenKind::Keyword),
            ("\"x=%d\"", CodeTokenKind::String),
            ("X", CodeTokenKind::Property),
            ("10", CodeTokenKind::Number),
        ],
    );
    assert_token_kinds(
        "go",
        code,
        &[
            ("Describe", CodeTokenKind::Function),
            ("Sprintf", CodeTokenKind::Function),
        ],
    );
}

#[test]
fn swift_sample_gets_token_kinds() {
    let code = r#"import Foundation

// A shape with a name and a number of sides.
struct Shape {
    let name: String
    var sides = 4

    func describe() -> String {
        return "A shape"
    }
}

let square = Shape(name: "square", sides: 4)
print(square.describe(), true)
"#;
    assert_token_kinds(
        "swift",
        code,
        &[
            ("import", CodeTokenKind::Keyword),
            ("struct", CodeTokenKind::Keyword),
            ("Shape", CodeTokenKind::Type),
            ("let", CodeTokenKind::Keyword),
            ("String", CodeTokenKind::Type),
            ("var", CodeTokenKind::Keyword),
            ("4", CodeTokenKind::Number),
            ("func", CodeTokenKind::Keyword),
            ("describe", CodeTokenKind::Function),
            ("String", CodeTokenKind::Type),
            ("return", CodeTokenKind::Keyword),
            ("\"A shape\"", CodeTokenKind::String),
            ("\"square\"", CodeTokenKind::String),
            ("print", CodeTokenKind::Function),
            ("describe", CodeTokenKind::Function),
            ("true", CodeTokenKind::Constant),
        ],
    );
    assert_token_kinds(
        "swift",
        code,
        &[(
            "// A shape with a name and a number of sides.",
            CodeTokenKind::Comment,
        )],
    );
}

#[test]
fn sql_sample_gets_token_kinds() {
    let code = "-- Find the active users and the number of their orders.
CREATE TABLE users (
    id INT PRIMARY KEY,
    name VARCHAR(40) NOT NULL
);

SELECT u.name, COUNT(o.id) AS order_count
FROM users AS u
JOIN orders AS o ON o.user_id = u.id
WHERE u.active = TRUE AND u.role = 'admin' AND u.age > 18
GROUP BY u.name;
";
    assert_token_kinds(
        "sql",
        code,
        &[
            ("CREATE", CodeTokenKind::Keyword),
            ("TABLE", CodeTokenKind::Keyword),
            ("INT", CodeTokenKind::Type),
            ("PRIMARY", CodeTokenKind::Keyword),
            ("VARCHAR", CodeTokenKind::Type),
            ("SELECT", CodeTokenKind::Keyword),
            ("name", CodeTokenKind::Property),
            ("COUNT", CodeTokenKind::Function),
            ("id", CodeTokenKind::Property),
            ("FROM", CodeTokenKind::Keyword),
            ("WHERE", CodeTokenKind::Keyword),
            ("active", CodeTokenKind::Property),
            ("TRUE", CodeTokenKind::Constant),
            ("'admin'", CodeTokenKind::String),
            ("18", CodeTokenKind::Number),
        ],
    );
    assert_token_kinds(
        "sql",
        code,
        &[
            (
                "-- Find the active users and the number of their orders.",
                CodeTokenKind::Comment,
            ),
            ("NULL", CodeTokenKind::Constant),
        ],
    );
}

#[test]
fn toml_sample_gets_token_kinds() {
    let code = r#"# The settings of the package.
[package]
name = "mind"
version = "0.1.0"
edition = 2024
publish = false

[dependencies]
serde = { version = "1.0", features = ["derive"] }
"#;
    assert_token_kinds(
        "toml",
        code,
        &[
            ("# The settings of the package.", CodeTokenKind::Comment),
            ("[", CodeTokenKind::Punctuation),
            ("name", CodeTokenKind::Property),
            ("=", CodeTokenKind::Operator),
            ("\"mind\"", CodeTokenKind::String),
            ("edition", CodeTokenKind::Property),
            ("2024", CodeTokenKind::Number),
            ("false", CodeTokenKind::Constant),
            ("serde", CodeTokenKind::Property),
            ("{", CodeTokenKind::Punctuation),
            ("features", CodeTokenKind::Property),
            ("\"derive\"", CodeTokenKind::String),
        ],
    );
}

#[test]
fn markdown_sample_gets_token_kinds() {
    let code = r#"# Install Mind

Read the [guide](https://example.com/guide) and run `cargo build`.

```rust
// Print the count.
fn main() {
    let count = 42;
    println!("{count}");
}
```
"#;
    assert_token_kinds(
        "markdown",
        code,
        &[
            ("#", CodeTokenKind::Punctuation),
            ("Install Mind", CodeTokenKind::Keyword),
            ("```", CodeTokenKind::Punctuation),
            ("fn", CodeTokenKind::Keyword),
            ("```", CodeTokenKind::Punctuation),
        ],
    );
    assert_token_kinds(
        "markdown",
        code,
        &[
            ("guide", CodeTokenKind::Constant),
            ("https://example.com/guide", CodeTokenKind::String),
            ("cargo build", CodeTokenKind::String),
            ("// Print the count.", CodeTokenKind::Comment),
            ("fn", CodeTokenKind::Keyword),
            ("main", CodeTokenKind::Function),
            ("let", CodeTokenKind::Keyword),
            ("42", CodeTokenKind::Number),
            ("println!", CodeTokenKind::Function),
            ("\"{count}\"", CodeTokenKind::String),
        ],
    );
}

#[test]
fn ruby_sample_gets_token_kinds() {
    let code = r#"# Greets each user.
class Greeter < Base
  MAX_COUNT = 3

  def greet(name)
    return nil if name.empty?
    puts "Hello, #{name}"
    @count = 42
    :done
  end
end
"#;
    assert_token_kinds(
        "ruby",
        code,
        &[
            ("# Greets each user.", CodeTokenKind::Comment),
            ("class", CodeTokenKind::Keyword),
            ("Greeter", CodeTokenKind::Type),
            ("Base", CodeTokenKind::Type),
            ("MAX_COUNT", CodeTokenKind::Constant),
            ("3", CodeTokenKind::Number),
            ("def", CodeTokenKind::Keyword),
            ("greet", CodeTokenKind::Function),
            ("name", CodeTokenKind::Variable),
            ("return", CodeTokenKind::Keyword),
            ("nil", CodeTokenKind::Constant),
            ("if", CodeTokenKind::Keyword),
            ("empty?", CodeTokenKind::Function),
            ("\"Hello, ", CodeTokenKind::String),
            ("@count", CodeTokenKind::Property),
            ("42", CodeTokenKind::Number),
            ("end", CodeTokenKind::Keyword),
        ],
    );
    assert_token_kinds("ruby", code, &[(":done", CodeTokenKind::Constant)]);
}

#[test]
fn php_sample_with_php_tag_gets_token_kinds() {
    let code = r#"<?php
// Finds a user by its number.
namespace App\Models;

class UserRepository extends Repository
{
    public function findUser(int $id): ?User
    {
        $limit = 10;
        return $this->query("users", $id, true);
    }
}
"#;
    assert_token_kinds(
        "php",
        code,
        &[
            ("<?php", CodeTokenKind::Tag),
            ("// Finds a user by its number.", CodeTokenKind::Comment),
            ("namespace", CodeTokenKind::Keyword),
            ("class", CodeTokenKind::Keyword),
            ("extends", CodeTokenKind::Keyword),
            ("public", CodeTokenKind::Keyword),
            ("function", CodeTokenKind::Keyword),
            ("findUser", CodeTokenKind::Function),
            ("int", CodeTokenKind::Type),
            ("User", CodeTokenKind::Type),
            ("10", CodeTokenKind::Number),
            ("return", CodeTokenKind::Keyword),
            ("query", CodeTokenKind::Function),
            ("\"users\"", CodeTokenKind::String),
            ("true", CodeTokenKind::Constant),
        ],
    );
    assert_token_kinds(
        "php",
        code,
        &[
            ("UserRepository", CodeTokenKind::Type),
            ("Repository", CodeTokenKind::Type),
            ("$id", CodeTokenKind::Variable),
            ("$limit", CodeTokenKind::Variable),
        ],
    );
}

#[test]
fn php_sample_without_php_tag_gets_token_kinds() {
    let code = r#"// Adds the tax to a price.
const TAX_RATE = 0.2;

function addTax(float $price): float
{
    if ($price < 0) {
        throw new InvalidArgumentException('negative price');
    }
    echo "Price: $price";
    return $price * (1 + TAX_RATE);
}
"#;
    assert_token_kinds(
        "php",
        code,
        &[
            ("// Adds the tax to a price.", CodeTokenKind::Comment),
            ("const", CodeTokenKind::Keyword),
            ("TAX_RATE", CodeTokenKind::Constant),
            ("0.2", CodeTokenKind::Number),
            ("function", CodeTokenKind::Keyword),
            ("addTax", CodeTokenKind::Function),
            ("float", CodeTokenKind::Type),
            ("if", CodeTokenKind::Keyword),
            ("throw", CodeTokenKind::Keyword),
            ("new", CodeTokenKind::Keyword),
            ("InvalidArgumentException", CodeTokenKind::Type),
            ("'negative price'", CodeTokenKind::String),
            ("echo", CodeTokenKind::Keyword),
            ("\"Price: ", CodeTokenKind::String),
            ("return", CodeTokenKind::Keyword),
            ("1", CodeTokenKind::Number),
            ("TAX_RATE", CodeTokenKind::Constant),
        ],
    );
    assert_token_kinds(
        "php",
        code,
        &[
            ("$price", CodeTokenKind::Variable),
            ("$price", CodeTokenKind::Variable),
        ],
    );
}

#[test]
fn csharp_sample_gets_token_kinds() {
    let code = r#"// Counts the orders of a customer.
using System.Linq;

public class OrderService
{
    private const int MaxOrders = 100;

    public int CountOrders(string customerId)
    {
        var name = "orders";
        return orders.Count(order => order.IsOpen == true);
    }
}
"#;
    assert_token_kinds(
        "csharp",
        code,
        &[
            (
                "// Counts the orders of a customer.",
                CodeTokenKind::Comment,
            ),
            ("using", CodeTokenKind::Keyword),
            ("public", CodeTokenKind::Keyword),
            ("class", CodeTokenKind::Keyword),
            ("OrderService", CodeTokenKind::Type),
            ("private", CodeTokenKind::Keyword),
            ("const", CodeTokenKind::Keyword),
            ("int", CodeTokenKind::Type),
            ("100", CodeTokenKind::Number),
            ("CountOrders", CodeTokenKind::Function),
            ("string", CodeTokenKind::Type),
            ("customerId", CodeTokenKind::Variable),
            ("var", CodeTokenKind::Keyword),
            ("\"orders\"", CodeTokenKind::String),
            ("return", CodeTokenKind::Keyword),
            ("Count", CodeTokenKind::Function),
            ("true", CodeTokenKind::Constant),
        ],
    );
}

#[test]
fn dockerfile_sample_gets_token_kinds() {
    let code = r#"# Builds the web server.
FROM rust:1.85 AS build
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
ENV PORT=8080
EXPOSE 8080
CMD ["/app/server", "--verbose"]
"#;
    assert_token_kinds(
        "dockerfile",
        code,
        &[
            ("FROM", CodeTokenKind::Keyword),
            ("AS", CodeTokenKind::Keyword),
            ("WORKDIR", CodeTokenKind::Keyword),
            ("COPY", CodeTokenKind::Keyword),
            ("RUN", CodeTokenKind::Keyword),
            ("FROM", CodeTokenKind::Keyword),
            ("ENV", CodeTokenKind::Keyword),
            ("EXPOSE", CodeTokenKind::Keyword),
            ("8080", CodeTokenKind::Number),
            ("CMD", CodeTokenKind::Keyword),
            ("\"/app/server\"", CodeTokenKind::String),
        ],
    );
    assert_token_kinds(
        "dockerfile",
        code,
        &[("# Builds the web server.", CodeTokenKind::Comment)],
    );
}

#[test]
fn diff_sample_gets_token_kinds() {
    let code = "diff --git a/src/main.rs b/src/main.rs
index 3b18e51..a9c2f4d 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,4 +1,4 @@
 fn main() {
-    println!(\"Hello\");
+    println!(\"Hello, world\");
 }
";
    assert_token_kinds(
        "diff",
        code,
        &[
            ("--- a/src/main.rs", CodeTokenKind::Keyword),
            ("+++ b/src/main.rs", CodeTokenKind::Keyword),
            ("@@ -1,4 +1,4 @@", CodeTokenKind::Attribute),
            ("-    println!(\"Hello\");", CodeTokenKind::DiffDeletion),
            (
                "+    println!(\"Hello, world\");",
                CodeTokenKind::DiffAddition,
            ),
        ],
    );
}

#[test]
fn xml_sample_gets_token_kinds() {
    let code = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- The settings of the app -->
<settings theme="dark">
  <font size="14">Inter</font>
</settings>
"#;
    assert_token_kinds(
        "xml",
        code,
        &[
            ("<!-- The settings of the app -->", CodeTokenKind::Comment),
            ("settings", CodeTokenKind::Tag),
            ("theme", CodeTokenKind::Attribute),
            ("dark", CodeTokenKind::String),
            ("font", CodeTokenKind::Tag),
            ("size", CodeTokenKind::Attribute),
        ],
    );
}

#[test]
fn unknown_language_gets_no_ranges() {
    let colour_ranges = TreeSitterHighlighter.highlight_code("cobol", "DISPLAY 'HELLO'.");
    assert!(colour_ranges.is_empty());
}

#[test]
fn worker_threads_get_the_same_ranges_as_the_calling_thread() {
    let code = "fn main() {\n    let count = 42; // A comment\n}\n";
    let expected = TreeSitterHighlighter.highlight_code("rust", code);
    assert!(!expected.is_empty());
    let workers: Vec<_> = (0..4)
        .map(|_| thread::spawn(move || TreeSitterHighlighter.highlight_code("rust", code)))
        .collect();
    for worker in workers {
        assert_eq!(worker.join().unwrap(), expected);
    }
}

/// Checks the promise of the contract: the ranges are in the order of the code, with no overlap.
fn assert_ranges_are_ordered(colour_ranges: &[CodeColourRange]) {
    for pair in colour_ranges.windows(2) {
        assert!(
            pair[0].byte_range().end <= pair[1].byte_range().start,
            "{pair:?}"
        );
    }
}

/// Writes each range with its text, thus a failed test shows what the highlighter found.
fn describe_ranges(code: &str, colour_ranges: &[CodeColourRange]) -> String {
    colour_ranges
        .iter()
        .map(|colour_range| {
            format!(
                "{:?}={:?}",
                &code[colour_range.byte_range()],
                colour_range.token_kind()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}
