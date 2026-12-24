//! What: This file is responsible for the word of each language of a code block, such as "rust"
//! after the fence of the code.
//! Why: the words must be the ones that AI assistants and other apps write. The name that the
//! picker shows, such as "C++", is for a person.
//! How: `word` gives the one word that Mind writes. `from_word` also knows the usual other words,
//! such as "sh" and "js", in capital letters or not.

use mind_editor::code::Language;

/// The word of `language` after the fence of its code.
pub(super) fn word(language: Language) -> &'static str {
    match language {
        Language::PlainText => "text",
        Language::Shell => "bash",
        Language::C => "c",
        Language::Cpp => "cpp",
        Language::CSharp => "csharp",
        Language::Css => "css",
        Language::Go => "go",
        Language::Html => "html",
        Language::Java => "java",
        Language::JavaScript => "javascript",
        Language::Json => "json",
        Language::Kotlin => "kotlin",
        Language::Python => "python",
        Language::Ruby => "ruby",
        Language::Rust => "rust",
        Language::Sql => "sql",
        Language::Swift => "swift",
        Language::TypeScript => "typescript",
        Language::Yaml => "yaml",
    }
}

/// The language with the word `typed`, or `None` for a word that Mind does not know.
pub(super) fn from_word(typed: &str) -> Option<Language> {
    let typed = typed.to_ascii_lowercase();
    let known = Language::ALL.into_iter().find(|&it| word(it) == typed);
    known.or_else(|| {
        Some(match typed.as_str() {
            "plain" | "plaintext" | "txt" => Language::PlainText,
            "sh" | "zsh" | "shell" | "console" | "shellsession" => Language::Shell,
            "h" => Language::C,
            "c++" | "cc" | "cxx" | "hpp" => Language::Cpp,
            "c#" | "cs" => Language::CSharp,
            "golang" => Language::Go,
            "htm" | "xml" | "xhtml" | "svg" => Language::Html,
            "js" | "jsx" | "mjs" | "cjs" | "node" => Language::JavaScript,
            "jsonc" | "json5" => Language::Json,
            "kt" | "kts" => Language::Kotlin,
            "py" | "python3" => Language::Python,
            "rb" => Language::Ruby,
            "rs" => Language::Rust,
            "ts" | "tsx" => Language::TypeScript,
            "yml" => Language::Yaml,
            _ => return None,
        })
    })
}
