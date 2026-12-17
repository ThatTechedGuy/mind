//! What: This file is responsible for the languages of a code block. It gives each language a name
//! and a code.
//! Why: the picker of a code block, the save, and the colours must use the same list. A new
//! language is then one new variant, and the compiler shows each `match` that must change.
//! How: one enum. `Language::ALL` is the list that the picker shows. `code` and `from_code`
//! give the number that the kind of a code block keeps in the database. A code never changes
//! after a release, because the files of older versions keep it.

/// The language of the text of a code block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// Text with no colours.
    PlainText,
    /// Bash and the other Unix shells.
    Shell,
    /// C.
    C,
    /// C++.
    Cpp,
    /// C#.
    CSharp,
    /// CSS.
    Css,
    /// Go.
    Go,
    /// HTML and XML.
    Html,
    /// Java.
    Java,
    /// JavaScript.
    JavaScript,
    /// JSON.
    Json,
    /// Kotlin.
    Kotlin,
    /// Python.
    Python,
    /// Ruby.
    Ruby,
    /// Rust.
    Rust,
    /// SQL.
    Sql,
    /// Swift.
    Swift,
    /// TypeScript.
    TypeScript,
    /// YAML.
    Yaml,
}

impl Language {
    /// All the languages, in the order of the picker: plain text, then by name.
    pub const ALL: [Self; 19] = [
        Self::PlainText,
        Self::Shell,
        Self::C,
        Self::Cpp,
        Self::CSharp,
        Self::Css,
        Self::Go,
        Self::Html,
        Self::Java,
        Self::JavaScript,
        Self::Json,
        Self::Kotlin,
        Self::Python,
        Self::Ruby,
        Self::Rust,
        Self::Sql,
        Self::Swift,
        Self::TypeScript,
        Self::Yaml,
    ];

    /// The name of the language in the picker and on the button of the block.
    pub fn name(self) -> &'static str {
        match self {
            Self::PlainText => "Plain text",
            Self::Shell => "Shell",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::CSharp => "C#",
            Self::Css => "CSS",
            Self::Go => "Go",
            Self::Html => "HTML",
            Self::Java => "Java",
            Self::JavaScript => "JavaScript",
            Self::Json => "JSON",
            Self::Kotlin => "Kotlin",
            Self::Python => "Python",
            Self::Ruby => "Ruby",
            Self::Rust => "Rust",
            Self::Sql => "SQL",
            Self::Swift => "Swift",
            Self::TypeScript => "TypeScript",
            Self::Yaml => "YAML",
        }
    }

    /// The number that the database keeps for this language.
    pub fn code(self) -> u8 {
        match self {
            Self::PlainText => 0,
            Self::Shell => 1,
            Self::C => 2,
            Self::Cpp => 3,
            Self::CSharp => 4,
            Self::Css => 5,
            Self::Go => 6,
            Self::Html => 7,
            Self::Java => 8,
            Self::JavaScript => 9,
            Self::Json => 10,
            Self::Kotlin => 11,
            Self::Python => 12,
            Self::Ruby => 13,
            Self::Rust => 14,
            Self::Sql => 15,
            Self::Swift => 16,
            Self::TypeScript => 17,
            Self::Yaml => 18,
        }
    }

    /// The language with this code, or `None` for a code that this version does not know.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }
}
