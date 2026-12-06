//! Code colours: the token kinds of a code block, from the `tree-sitter` grammars (PRD E10).
//!
//! The highlight query of each grammar gives capture names, for example `keyword.return`.
//! [`CAPTURE_TOKEN_KINDS`] gives a token kind to each capture name that Mind colours.
//! `tree-sitter-highlight` gives nested events. This module changes them into ranges that do not
//! overlap. The innermost capture gives the kind of a range.

use std::sync::OnceLock;

use tree_sitter_highlight::{
    Highlight, HighlightConfiguration, HighlightEvent, Highlighter as EventHighlighter,
};

use crate::contract::code_colours::{CodeColourRange, CodeHighlighter, CodeTokenKind};

/// The capture names that Mind colours, and the token kind of each.
///
/// A capture name gets the kind of the longest name in this list whose parts it contains.
/// Thus `keyword.operator` is a keyword, and `operator` is an operator.
/// A capture name that has no part in this list gets no colour.
const CAPTURE_TOKEN_KINDS: [(&str, CodeTokenKind); 40] = [
    ("comment", CodeTokenKind::Comment),
    ("keyword", CodeTokenKind::Keyword),
    ("conditional", CodeTokenKind::Keyword),
    ("repeat", CodeTokenKind::Keyword),
    ("include", CodeTokenKind::Keyword),
    ("exception", CodeTokenKind::Keyword),
    ("storageclass", CodeTokenKind::Keyword),
    ("type.qualifier", CodeTokenKind::Keyword),
    ("string", CodeTokenKind::String),
    ("character", CodeTokenKind::String),
    ("number", CodeTokenKind::Number),
    ("float", CodeTokenKind::Number),
    ("boolean", CodeTokenKind::Constant),
    ("string.special.symbol", CodeTokenKind::Constant),
    ("constant", CodeTokenKind::Constant),
    ("function", CodeTokenKind::Function),
    ("method", CodeTokenKind::Function),
    ("type", CodeTokenKind::Type),
    ("constructor", CodeTokenKind::Type),
    ("namespace", CodeTokenKind::Type),
    ("module", CodeTokenKind::Type),
    ("variable", CodeTokenKind::Variable),
    ("parameter", CodeTokenKind::Variable),
    ("variable.member", CodeTokenKind::Property),
    ("string.special.key", CodeTokenKind::Property),
    ("property", CodeTokenKind::Property),
    ("field", CodeTokenKind::Property),
    ("operator", CodeTokenKind::Operator),
    ("punctuation", CodeTokenKind::Punctuation),
    ("tag", CodeTokenKind::Tag),
    ("attribute", CodeTokenKind::Attribute),
    // The Markdown grammars use the names of the `text` group and of the `markup` group.
    ("text.title", CodeTokenKind::Keyword),
    ("markup.heading", CodeTokenKind::Keyword),
    ("text.literal", CodeTokenKind::String),
    ("markup.raw", CodeTokenKind::String),
    ("text.uri", CodeTokenKind::String),
    ("markup.link", CodeTokenKind::String),
    ("text.reference", CodeTokenKind::Constant),
    // Only the diff query of this module uses these two names.
    ("diff.addition", CodeTokenKind::DiffAddition),
    ("diff.deletion", CodeTokenKind::DiffDeletion),
];

/// The highlight query for diff.
///
/// The query of `tree-sitter-diff` captures added lines as `string` and removed lines as
/// `keyword`. Mind gives them their own kinds.
const DIFF_HIGHLIGHTS_QUERY: &str = "
(addition) @diff.addition
(deletion) @diff.deletion
[(old_file) (new_file)] @keyword
(commit) @constant
(location) @attribute
(command) @function
";

/// The injections query for Markdown.
///
/// The query of `tree-sitter-md` injects code without the child nodes of the block grammar.
/// Then the injected parser gets code with holes, and most tokens get a wrong kind.
const MARKDOWN_INJECTIONS_QUERY: &str = r#"
(fenced_code_block
  (info_string (language) @injection.language)
  (code_fence_content) @injection.content
  (#set! injection.include-children))

((inline) @injection.content
  (#set! injection.language "markdown_inline")
  (#set! injection.include-children))

((html_block) @injection.content
  (#set! injection.language "html"))

((minus_metadata) @injection.content
  (#set! injection.language "yaml"))

((plus_metadata) @injection.content
  (#set! injection.language "toml"))
"#;

/// Corrects the JavaScript query, also for TypeScript and TSX.
///
/// A later pattern of the crate query gives a function name with a capital letter the type kind,
/// as for each React component. The TypeScript query comes after the constant pattern of the
/// JavaScript query and gives each name with a capital letter the type kind, also `MAX_COUNT`.
const JAVASCRIPT_CORRECTION_QUERY: &str = r#"
(function_declaration name: (identifier) @function)
(function_expression name: (identifier) @function)
([(identifier) (shorthand_property_identifier) (shorthand_property_identifier_pattern)] @constant
  (#match? @constant "^[A-Z_][A-Z\\d_]+$"))
[(this) (super)] @keyword
(regex "/" @string)
"#;

/// Gives `true` and `false` the constant kind. The C query has no pattern for them.
const C_CORRECTION_QUERY: &str = "[(true) (false)] @boolean\n";

/// Corrects the C++ query as for C. Also gives a colour to each namespace name, because the crate
/// query colours only a name with a capital letter.
const CPP_CORRECTION_QUERY: &str = "[(true) (false)] @boolean\n(namespace_identifier) @namespace\n";

/// Corrects the Rust query.
///
/// The crate query gives numbers the constant kind. Its regular expression for constant names
/// has an error, and a later pattern gives them the type kind.
const RUST_CORRECTION_QUERY: &str = r#"
[(integer_literal) (float_literal)] @number
((identifier) @constant (#match? @constant "^[A-Z][A-Z0-9_]+$"))
"#;

/// Gives fields the property kind. The crate query has no property pattern.
///
/// The last pattern gives a constant field, for example `MAX_SIZE`, the constant kind again.
const JAVA_CORRECTION_QUERY: &str = r#"
(field_declaration declarator: (variable_declarator name: (identifier) @property))
(field_access field: (identifier) @property)
((identifier) @constant (#match? @constant "^_*[A-Z][A-Z\\d_]+$"))
"#;

/// Gives a function name the function kind. A later pattern of the crate query gives it the
/// variable kind or the property kind.
const GO_CORRECTION_QUERY: &str = "
(function_declaration name: (identifier) @function)
(method_declaration name: (field_identifier) @function.method)
(call_expression function: (identifier) @function)
(call_expression function: (selector_expression field: (field_identifier) @function.method))
";

/// Gives a method call the function kind. A later pattern of the crate query gives it the
/// property kind.
const PYTHON_CORRECTION_QUERY: &str =
    "(call function: (attribute attribute: (identifier) @function.method))\n";

/// Gives a variable name the variable kind. The crate query gives it the property kind.
const BASH_CORRECTION_QUERY: &str = "(variable_name) @variable\n";

/// Corrects the PHP query.
///
/// The crate query gives the `$` of a variable the operator kind. It gives no colour to the name
/// of a declared class.
const PHP_CORRECTION_QUERY: &str = "
(variable_name \"$\" @variable)
(class_declaration name: (name) @type)
(interface_declaration name: (name) @type)
(trait_declaration name: (name) @type)
(enum_declaration name: (name) @type)
(base_clause (name) @type)
(class_interface_clause (name) @type)
";

/// Gives comments their colour again.
///
/// The crate query captures a comment as `@comment @spell`. The `spell` capture has no kind, and
/// it removes the comment colour.
const SWIFT_CORRECTION_QUERY: &str = "[(comment) (multiline_comment)] @comment\n";

/// Corrects the SQL query: the `spell` capture of comments, and `NULL`, which the crate query
/// gives the type kind.
const SQL_CORRECTION_QUERY: &str = "(comment) @comment\n(keyword_null) @constant\n";

/// Gives comments their colour again, as for Swift.
const DOCKERFILE_CORRECTION_QUERY: &str = "(comment) @comment\n";

/// Gives each key the property kind. A later pattern of the crate query gives it the string kind.
const JSON_CORRECTION_QUERY: &str = "(pair key: (_) @string.special.key)\n";

/// Gives XML attribute names the attribute kind, as in HTML. The crate query gives them the
/// property kind.
const XML_CORRECTION_QUERY: &str = "(Attribute (Name) @attribute)\n";

/// Finds the tokens of code with the `tree-sitter` grammar of its language.
///
/// The first call for a language compiles its queries, then all threads use them again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TreeSitterHighlighter;

impl CodeHighlighter for TreeSitterHighlighter {
    /// A failure of `tree-sitter` stops the work, and the code keeps the ranges found before it.
    fn highlight_code(&self, language_name: &str, code: &str) -> Vec<CodeColourRange> {
        let Some(language) = CodeLanguage::from_fence_name(language_name) else {
            return Vec::new();
        };
        let language = language.for_code(code);
        let mut event_highlighter = EventHighlighter::new();
        let Ok(events) = event_highlighter.highlight(
            language.configuration(),
            code.as_bytes(),
            None,
            None,
            |injection_name| {
                CodeLanguage::from_injection_name(injection_name).map(CodeLanguage::configuration)
            },
        ) else {
            return Vec::new();
        };
        collect_colour_ranges(events)
    }
}

/// Changes the nested events into ranges that do not overlap, in the order of the code.
fn collect_colour_ranges(
    events: impl Iterator<Item = Result<HighlightEvent, tree_sitter_highlight::Error>>,
) -> Vec<CodeColourRange> {
    let mut open_token_kinds: Vec<CodeTokenKind> = Vec::new();
    let mut colour_ranges: Vec<CodeColourRange> = Vec::new();
    for event in events {
        let Ok(event) = event else {
            break;
        };
        match event {
            HighlightEvent::HighlightStart(Highlight(capture_index)) => {
                open_token_kinds.push(CAPTURE_TOKEN_KINDS[capture_index].1);
            }
            HighlightEvent::HighlightEnd => {
                open_token_kinds.pop();
            }
            HighlightEvent::Source { start, end } => {
                if let Some(&token_kind) = open_token_kinds.last() {
                    push_colour_range(
                        &mut colour_ranges,
                        CodeColourRange::new(start..end, token_kind),
                    );
                }
            }
        }
    }
    colour_ranges
}

/// Adds a range to the list. It joins the range to the last range when they touch and have the same
/// kind, thus the editor draws fewer runs.
fn push_colour_range(colour_ranges: &mut Vec<CodeColourRange>, colour_range: CodeColourRange) {
    if colour_range.byte_range().is_empty() {
        return;
    }
    if let Some(last_range) = colour_ranges.last_mut()
        && last_range.token_kind() == colour_range.token_kind()
        && last_range.byte_range().end == colour_range.byte_range().start
    {
        *last_range = CodeColourRange::new(
            last_range.byte_range().start..colour_range.byte_range().end,
            colour_range.token_kind(),
        );
        return;
    }
    colour_ranges.push(colour_range);
}

/// A grammar and its queries. JavaScript and JSX use one grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CodeLanguage {
    TypeScript,
    Tsx,
    JavaScript,
    Html,
    Css,
    Rust,
    C,
    Cpp,
    Java,
    Kotlin,
    Yaml,
    Json,
    Bash,
    Python,
    Go,
    Swift,
    Sql,
    Toml,
    Markdown,
    /// The inline grammar of Markdown. Only the Markdown block grammar injects it.
    MarkdownInline,
    Ruby,
    /// PHP code that starts with `<?php`. The text out of the PHP tags is HTML.
    Php,
    /// PHP code with no `<?php` tag, as in most short code blocks.
    PhpOnly,
    CSharp,
    Dockerfile,
    Diff,
    Xml,
}

/// The number of variants of [`CodeLanguage`].
const CODE_LANGUAGE_COUNT: usize = CodeLanguage::Xml as usize + 1;

/// The compiled queries of each language, in the order of [`CodeLanguage`].
static CONFIGURATIONS: [OnceLock<HighlightConfiguration>; CODE_LANGUAGE_COUNT] =
    [const { OnceLock::new() }; CODE_LANGUAGE_COUNT];

impl CodeLanguage {
    /// Finds the language of a name in `CODE_LANGUAGE_NAMES`, in upper case or lower case.
    fn from_fence_name(fence_name: &str) -> Option<Self> {
        let language = match fence_name.to_ascii_lowercase().as_str() {
            "typescript" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "javascript" | "jsx" => Self::JavaScript,
            "html" => Self::Html,
            "css" => Self::Css,
            "rust" => Self::Rust,
            "c" => Self::C,
            "cpp" => Self::Cpp,
            "java" => Self::Java,
            "kotlin" => Self::Kotlin,
            "yaml" => Self::Yaml,
            "json" => Self::Json,
            "bash" | "zsh" => Self::Bash,
            "python" => Self::Python,
            "go" => Self::Go,
            "swift" => Self::Swift,
            "sql" => Self::Sql,
            "toml" => Self::Toml,
            "markdown" => Self::Markdown,
            "ruby" => Self::Ruby,
            "php" => Self::Php,
            "csharp" => Self::CSharp,
            "dockerfile" => Self::Dockerfile,
            "diff" => Self::Diff,
            "xml" => Self::Xml,
            _ => return None,
        };
        Some(language)
    }

    /// Finds the language that an injection query names, for example the code in a Markdown fence.
    fn from_injection_name(injection_name: &str) -> Option<Self> {
        match injection_name {
            "markdown_inline" => Some(Self::MarkdownInline),
            "php" => Some(Self::PhpOnly),
            _ => Self::from_fence_name(injection_name),
        }
    }

    /// Selects the PHP grammar with no HTML when the code has no PHP tag.
    fn for_code(self, code: &str) -> Self {
        if self == Self::Php && !code.contains("<?") {
            return Self::PhpOnly;
        }
        self
    }

    /// Returns the compiled queries. The first call compiles them.
    fn configuration(self) -> &'static HighlightConfiguration {
        CONFIGURATIONS[self as usize].get_or_init(|| self.new_configuration())
    }

    /// Compiles the queries of the grammar crate and selects the capture names that Mind colours.
    fn new_configuration(self) -> HighlightConfiguration {
        let (grammar, mut highlights_query, injections_query, locals_query) =
            self.grammar_queries();
        highlights_query.push_str(self.correction_query());
        let mut configuration = HighlightConfiguration::new(
            grammar,
            self.injection_name(),
            &highlights_query,
            injections_query,
            &locals_query,
        )
        .expect("the queries of each grammar crate compile");
        configuration.configure(&CAPTURE_TOKEN_KINDS.map(|(capture_name, _)| capture_name));
        configuration
    }

    /// Returns the patterns that come after the highlight query of the grammar crate.
    ///
    /// The last pattern that captures a node gives its kind. Thus these patterns correct the
    /// kinds where the crate query does not agree with the contract.
    fn correction_query(self) -> &'static str {
        match self {
            Self::TypeScript | Self::Tsx | Self::JavaScript => JAVASCRIPT_CORRECTION_QUERY,
            Self::C => C_CORRECTION_QUERY,
            Self::Cpp => CPP_CORRECTION_QUERY,
            Self::Rust => RUST_CORRECTION_QUERY,
            Self::Java => JAVA_CORRECTION_QUERY,
            Self::Go => GO_CORRECTION_QUERY,
            Self::Python => PYTHON_CORRECTION_QUERY,
            Self::Bash => BASH_CORRECTION_QUERY,
            Self::Php | Self::PhpOnly => PHP_CORRECTION_QUERY,
            Self::Swift => SWIFT_CORRECTION_QUERY,
            Self::Sql => SQL_CORRECTION_QUERY,
            Self::Dockerfile => DOCKERFILE_CORRECTION_QUERY,
            Self::Xml => XML_CORRECTION_QUERY,
            Self::Json => JSON_CORRECTION_QUERY,
            Self::Html
            | Self::Css
            | Self::Kotlin
            | Self::Yaml
            | Self::Toml
            | Self::Markdown
            | Self::MarkdownInline
            | Self::Ruby
            | Self::CSharp
            | Self::Diff => "",
        }
    }

    /// Returns the name that the injection queries of other languages use for this language.
    fn injection_name(self) -> &'static str {
        match self {
            Self::TypeScript => "typescript",
            Self::Tsx => "tsx",
            Self::JavaScript => "javascript",
            Self::Html => "html",
            Self::Css => "css",
            Self::Rust => "rust",
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::Yaml => "yaml",
            Self::Json => "json",
            Self::Bash => "bash",
            Self::Python => "python",
            Self::Go => "go",
            Self::Swift => "swift",
            Self::Sql => "sql",
            Self::Toml => "toml",
            Self::Markdown => "markdown",
            Self::MarkdownInline => "markdown_inline",
            Self::Ruby => "ruby",
            Self::Php | Self::PhpOnly => "php",
            Self::CSharp => "csharp",
            Self::Dockerfile => "dockerfile",
            Self::Diff => "diff",
            Self::Xml => "xml",
        }
    }

    /// Returns the grammar, the highlights query, the injections query, and the locals query.
    ///
    /// Where a grammar extends a different grammar, the query of the base grammar comes first.
    /// The last pattern that captures a node gives its kind, thus the extension wins.
    fn grammar_queries(self) -> (tree_sitter::Language, String, &'static str, String) {
        match self {
            Self::TypeScript => (
                tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
                [
                    tree_sitter_javascript::HIGHLIGHT_QUERY,
                    tree_sitter_typescript::HIGHLIGHTS_QUERY,
                ]
                .concat(),
                "",
                [
                    tree_sitter_typescript::LOCALS_QUERY,
                    tree_sitter_javascript::LOCALS_QUERY,
                ]
                .concat(),
            ),
            Self::Tsx => (
                tree_sitter_typescript::LANGUAGE_TSX.into(),
                [
                    tree_sitter_javascript::HIGHLIGHT_QUERY,
                    tree_sitter_typescript::HIGHLIGHTS_QUERY,
                    tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
                ]
                .concat(),
                "",
                tree_sitter_javascript::LOCALS_QUERY.to_owned(),
            ),
            Self::JavaScript => (
                tree_sitter_javascript::LANGUAGE.into(),
                [
                    tree_sitter_javascript::HIGHLIGHT_QUERY,
                    tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
                ]
                .concat(),
                tree_sitter_javascript::INJECTIONS_QUERY,
                tree_sitter_javascript::LOCALS_QUERY.to_owned(),
            ),
            Self::Html => (
                tree_sitter_html::LANGUAGE.into(),
                tree_sitter_html::HIGHLIGHTS_QUERY.to_owned(),
                tree_sitter_html::INJECTIONS_QUERY,
                String::new(),
            ),
            Self::Css => (
                tree_sitter_css::LANGUAGE.into(),
                tree_sitter_css::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Rust => (
                tree_sitter_rust::LANGUAGE.into(),
                tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned(),
                tree_sitter_rust::INJECTIONS_QUERY,
                String::new(),
            ),
            Self::C => (
                tree_sitter_c::LANGUAGE.into(),
                tree_sitter_c::HIGHLIGHT_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Cpp => (
                tree_sitter_cpp::LANGUAGE.into(),
                [
                    tree_sitter_c::HIGHLIGHT_QUERY,
                    tree_sitter_cpp::HIGHLIGHT_QUERY,
                ]
                .concat(),
                "",
                String::new(),
            ),
            Self::Java => (
                tree_sitter_java::LANGUAGE.into(),
                tree_sitter_java::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Kotlin => (
                tree_sitter_kotlin_sg::LANGUAGE.into(),
                tree_sitter_kotlin_sg::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Yaml => (
                tree_sitter_yaml::LANGUAGE.into(),
                tree_sitter_yaml::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Json => (
                tree_sitter_json::LANGUAGE.into(),
                tree_sitter_json::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Bash => (
                tree_sitter_bash::LANGUAGE.into(),
                tree_sitter_bash::HIGHLIGHT_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Python => (
                tree_sitter_python::LANGUAGE.into(),
                tree_sitter_python::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Go => (
                tree_sitter_go::LANGUAGE.into(),
                tree_sitter_go::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Swift => (
                tree_sitter_swift::LANGUAGE.into(),
                tree_sitter_swift::HIGHLIGHTS_QUERY.to_owned(),
                tree_sitter_swift::INJECTIONS_QUERY,
                tree_sitter_swift::LOCALS_QUERY.to_owned(),
            ),
            Self::Sql => (
                tree_sitter_sequel::LANGUAGE.into(),
                tree_sitter_sequel::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Toml => (
                tree_sitter_toml_ng::LANGUAGE.into(),
                tree_sitter_toml_ng::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Markdown => (
                tree_sitter_md::LANGUAGE.into(),
                tree_sitter_md::HIGHLIGHT_QUERY_BLOCK.to_owned(),
                MARKDOWN_INJECTIONS_QUERY,
                String::new(),
            ),
            Self::MarkdownInline => (
                tree_sitter_md::INLINE_LANGUAGE.into(),
                tree_sitter_md::HIGHLIGHT_QUERY_INLINE.to_owned(),
                tree_sitter_md::INJECTION_QUERY_INLINE,
                String::new(),
            ),
            Self::Ruby => (
                tree_sitter_ruby::LANGUAGE.into(),
                tree_sitter_ruby::HIGHLIGHTS_QUERY.to_owned(),
                "",
                tree_sitter_ruby::LOCALS_QUERY.to_owned(),
            ),
            Self::Php => (
                tree_sitter_php::LANGUAGE_PHP.into(),
                tree_sitter_php::HIGHLIGHTS_QUERY.to_owned(),
                tree_sitter_php::INJECTIONS_QUERY,
                String::new(),
            ),
            Self::PhpOnly => (
                tree_sitter_php::LANGUAGE_PHP_ONLY.into(),
                tree_sitter_php::HIGHLIGHTS_QUERY.to_owned(),
                tree_sitter_php::INJECTIONS_QUERY,
                String::new(),
            ),
            Self::CSharp => (
                tree_sitter_c_sharp::LANGUAGE.into(),
                tree_sitter_c_sharp::HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Dockerfile => (
                tree_sitter_containerfile::LANGUAGE.into(),
                tree_sitter_containerfile::HIGHLIGHTS_QUERY.to_owned(),
                tree_sitter_containerfile::INJECTIONS_QUERY,
                String::new(),
            ),
            Self::Diff => (
                tree_sitter_diff::LANGUAGE.into(),
                DIFF_HIGHLIGHTS_QUERY.to_owned(),
                "",
                String::new(),
            ),
            Self::Xml => (
                tree_sitter_xml::LANGUAGE_XML.into(),
                tree_sitter_xml::XML_HIGHLIGHT_QUERY.to_owned(),
                "",
                String::new(),
            ),
        }
    }
}
