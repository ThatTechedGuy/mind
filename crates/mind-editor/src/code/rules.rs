//! What: This file is responsible for the rules of the words and the signs of each language. The
//! rules give its keywords, its comments, and its strings.
//! Why: one scanner colours all the languages. Each language gives only its data, thus a new
//! language is one new `static`, not new code.
//! How: one `Rules` value for each language, and `of` gives it. The lists are short, thus the
//! scanner looks a word up in them in order.

use super::Language;

/// The rules of one language for the scanner.
pub(super) struct Rules {
    /// The words of the language, such as `fn` and `return`.
    pub keywords: &'static [&'static str],
    /// The names of the built-in types, such as `i32` and `String`.
    pub types: &'static [&'static str],
    /// The words that are values, such as `true` and `null`.
    pub constants: &'static [&'static str],
    /// The signs that start a comment to the end of the line.
    pub line_comments: &'static [&'static str],
    /// The signs at the start and the end of a comment that can have many lines.
    pub block_comment: Option<(&'static str, &'static str)>,
    /// The quote marks of a string.
    pub quotes: &'static [u8],
    /// The quote marks of a string that can have many lines, such as the back quote of a
    /// JavaScript template.
    pub multiline_quotes: &'static [u8],
    /// True when three quote marks start a string that can have many lines, as in Python.
    pub triple_quotes: bool,
    /// True when `'` starts only a character, such as `'a'`, and else is a sign, such as the
    /// lifetime `'a` of Rust.
    pub char_quote: bool,
    /// True when a word with a capital first letter is the name of a type.
    pub capital_types: bool,
    /// True when the keywords have no capitals of their own, as in SQL.
    pub ignore_case: bool,
    /// True when `#` and a word, such as `#include`, are a keyword.
    pub hash_directives: bool,
    /// True when a word or a string before `:` is the name of a property, as in CSS and JSON.
    pub properties: bool,
    /// True for a markup language: tags, attributes, and text.
    pub markup: bool,
    /// True when `-` can be in a word, as in the CSS property `font-size`.
    pub dash_words: bool,
}

/// The rules of a language with no special signs. Each `static` below starts from it.
const NONE: Rules = Rules {
    keywords: &[],
    types: &[],
    constants: &[],
    line_comments: &[],
    block_comment: None,
    quotes: &[],
    multiline_quotes: &[],
    triple_quotes: false,
    char_quote: false,
    capital_types: false,
    ignore_case: false,
    hash_directives: false,
    properties: false,
    markup: false,
    dash_words: false,
};

/// The rules of the languages with C signs: `//` and `/* */` comments, and both quote marks.
const C_LIKE: Rules = Rules {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: b"\"'",
    ..NONE
};

/// The keywords of JavaScript.
const JS_KEYWORDS: &[&str] = &[
    "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete",
    "do", "else", "export", "extends", "finally", "for", "from", "function", "if", "import", "in",
    "instanceof", "let", "new", "of", "return", "static", "super", "switch", "this", "throw", "try",
    "typeof", "var", "void", "while", "yield",
];

/// The constants of JavaScript and TypeScript.
const JS_CONSTANTS: &[&str] = &["false", "null", "true", "undefined", "NaN", "Infinity"];

/// The rules of `language`.
pub(super) fn of(language: Language) -> &'static Rules {
    match language {
        Language::PlainText => &NONE,
        Language::Shell => &SHELL,
        Language::C => &C,
        Language::Cpp => &CPP,
        Language::CSharp => &CSHARP,
        Language::Css => &CSS,
        Language::Go => &GO,
        Language::Html => &HTML,
        Language::Java => &JAVA,
        Language::JavaScript => &JAVASCRIPT,
        Language::Json => &JSON,
        Language::Kotlin => &KOTLIN,
        Language::Python => &PYTHON,
        Language::Ruby => &RUBY,
        Language::Rust => &RUST,
        Language::Sql => &SQL,
        Language::Swift => &SWIFT,
        Language::TypeScript => &TYPESCRIPT,
        Language::Yaml => &YAML,
    }
}

const SHELL: Rules = Rules {
    dash_words: true,
    keywords: &[
        "case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if",
        "in", "local", "return", "then", "until", "while",
    ],
    line_comments: &["#"],
    quotes: b"\"'",
    multiline_quotes: b"\"'",
    ..NONE
};

const C: Rules = Rules {
    keywords: &[
        "break", "case", "const", "continue", "default", "do", "else", "enum", "extern", "for",
        "goto", "if", "inline", "register", "return", "sizeof", "static", "struct", "switch",
        "typedef", "union", "volatile", "while",
    ],
    types: &[
        "bool", "char", "double", "float", "int", "long", "short", "signed", "size_t", "unsigned",
        "void", "uint8_t", "uint16_t", "uint32_t", "uint64_t", "int8_t", "int16_t", "int32_t",
        "int64_t",
    ],
    constants: &["NULL", "true", "false"],
    hash_directives: true,
    ..C_LIKE
};

const CPP: Rules = Rules {
    keywords: &[
        "auto", "break", "case", "catch", "class", "const", "constexpr", "continue", "default",
        "delete", "do", "else", "enum", "explicit", "for", "friend", "if", "inline", "namespace",
        "new", "operator", "override", "private", "protected", "public", "return", "sizeof",
        "static", "struct", "switch", "template", "this", "throw", "try", "typedef", "typename",
        "using", "virtual", "while",
    ],
    types: &[
        "bool", "char", "double", "float", "int", "long", "short", "signed", "size_t", "unsigned",
        "void", "string", "vector",
    ],
    constants: &["nullptr", "NULL", "true", "false"],
    hash_directives: true,
    capital_types: true,
    ..C_LIKE
};

const CSHARP: Rules = Rules {
    keywords: &[
        "abstract", "async", "await", "base", "break", "case", "catch", "class", "const",
        "continue", "default", "do", "else", "enum", "foreach", "for", "get", "if", "in",
        "interface", "internal", "is", "namespace", "new", "out", "override", "private",
        "protected", "public", "readonly", "ref", "return", "sealed", "set", "static", "struct",
        "switch", "this", "throw", "try", "using", "var", "virtual", "while",
    ],
    types: &[
        "bool", "byte", "char", "decimal", "double", "float", "int", "long", "object", "string",
        "void",
    ],
    constants: &["null", "true", "false"],
    hash_directives: true,
    capital_types: true,
    ..C_LIKE
};

const CSS: Rules = Rules {
    dash_words: true,
    keywords: &["important"],
    block_comment: Some(("/*", "*/")),
    quotes: b"\"'",
    properties: true,
    ..NONE
};

const GO: Rules = Rules {
    keywords: &[
        "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough",
        "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range",
        "return", "select", "struct", "switch", "type", "var",
    ],
    types: &[
        "bool", "byte", "error", "float32", "float64", "int", "int8", "int16", "int32", "int64",
        "rune", "string", "uint", "uint8", "uint16", "uint32", "uint64",
    ],
    constants: &["nil", "true", "false", "iota"],
    multiline_quotes: b"`",
    quotes: b"\"'`",
    capital_types: true,
    ..C_LIKE
};

const HTML: Rules = Rules {
    dash_words: true,
    block_comment: Some(("<!--", "-->")),
    quotes: b"\"'",
    markup: true,
    ..NONE
};

const JAVA: Rules = Rules {
    keywords: &[
        "abstract", "break", "case", "catch", "class", "continue", "default", "do", "else", "enum",
        "extends", "final", "finally", "for", "if", "implements", "import", "instanceof",
        "interface", "new", "package", "private", "protected", "public", "return", "static",
        "super", "switch", "synchronized", "this", "throw", "throws", "try", "var", "void", "while",
    ],
    types: &[
        "boolean", "byte", "char", "double", "float", "int", "long", "short",
    ],
    constants: &["null", "true", "false"],
    capital_types: true,
    ..C_LIKE
};

const JAVASCRIPT: Rules = Rules {
    keywords: JS_KEYWORDS,
    constants: JS_CONSTANTS,
    quotes: b"\"'`",
    multiline_quotes: b"`",
    capital_types: true,
    ..C_LIKE
};

const JSON: Rules = Rules {
    constants: &["true", "false", "null"],
    quotes: b"\"",
    properties: true,
    ..NONE
};

const KOTLIN: Rules = Rules {
    keywords: &[
        "as", "break", "class", "companion", "continue", "data", "do", "else", "enum", "for", "fun",
        "if", "import", "in", "interface", "is", "object", "override", "package", "private",
        "public", "return", "sealed", "suspend", "this", "throw", "try", "val", "var", "when",
        "while",
    ],
    constants: &["null", "true", "false"],
    triple_quotes: true,
    capital_types: true,
    ..C_LIKE
};

const PYTHON: Rules = Rules {
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "self", "try", "while",
        "with", "yield",
    ],
    types: &[
        "bool", "bytes", "dict", "float", "int", "list", "object", "set", "str", "tuple",
    ],
    constants: &["None", "True", "False"],
    line_comments: &["#"],
    quotes: b"\"'",
    triple_quotes: true,
    capital_types: true,
    ..NONE
};

const RUBY: Rules = Rules {
    keywords: &[
        "alias", "and", "begin", "break", "case", "class", "def", "do", "else", "elsif", "end",
        "ensure", "for", "if", "in", "module", "next", "not", "or", "puts", "raise", "require",
        "rescue", "return", "self", "super", "then", "unless", "until", "when", "while", "yield",
    ],
    constants: &["nil", "true", "false"],
    line_comments: &["#"],
    quotes: b"\"'",
    capital_types: true,
    ..NONE
};

const RUST: Rules = Rules {
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
        "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "type",
        "unsafe", "use", "where", "while",
    ],
    types: &[
        "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8",
        "u16", "u32", "u64", "u128", "usize",
    ],
    constants: &["true", "false", "None"],
    quotes: b"\"'",
    multiline_quotes: b"\"",
    char_quote: true,
    capital_types: true,
    ..C_LIKE
};

const SQL: Rules = Rules {
    keywords: &[
        "add", "alter", "and", "as", "asc", "begin", "by", "case", "commit", "create", "delete",
        "desc", "distinct", "drop", "else", "end", "exists", "from", "group", "having", "in",
        "index", "inner", "insert", "into", "is", "join", "key", "left", "like", "limit", "not",
        "on", "or", "order", "primary", "references", "right", "select", "set", "table", "then",
        "union", "update", "values", "when", "where", "with",
    ],
    types: &[
        "bigint", "blob", "boolean", "char", "date", "decimal", "float", "int", "integer", "real",
        "text", "timestamp", "varchar",
    ],
    constants: &["null", "true", "false"],
    line_comments: &["--"],
    block_comment: Some(("/*", "*/")),
    quotes: b"'\"",
    ignore_case: true,
    ..NONE
};

const SWIFT: Rules = Rules {
    keywords: &[
        "as", "async", "await", "break", "case", "catch", "class", "continue", "default", "defer",
        "do", "else", "enum", "extension", "fileprivate", "for", "func", "guard", "if", "import",
        "in", "init", "inout", "internal", "is", "let", "private", "protocol", "public", "repeat",
        "return", "self", "Self", "some", "static", "struct", "switch", "throw", "throws", "try",
        "var", "where", "while",
    ],
    constants: &["nil", "true", "false"],
    quotes: b"\"",
    triple_quotes: true,
    capital_types: true,
    ..C_LIKE
};

const TYPESCRIPT: Rules = Rules {
    keywords: &[
        "abstract", "as", "async", "await", "break", "case", "catch", "class", "const", "continue",
        "declare", "default", "delete", "do", "else", "enum", "export", "extends", "finally", "for",
        "from", "function", "if", "implements", "import", "in", "instanceof", "interface", "keyof",
        "let", "namespace", "new", "of", "private", "protected", "public", "readonly", "return",
        "static", "super", "switch", "this", "throw", "try", "type", "typeof", "var", "void",
        "while", "yield",
    ],
    types: &[
        "any", "boolean", "never", "number", "object", "string", "symbol", "unknown",
    ],
    ..JAVASCRIPT
};

const YAML: Rules = Rules {
    dash_words: true,
    constants: &["true", "false", "null", "yes", "no", "on", "off"],
    line_comments: &["#"],
    quotes: b"\"'",
    properties: true,
    ..NONE
};
