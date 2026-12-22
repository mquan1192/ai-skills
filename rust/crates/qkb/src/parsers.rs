//! Port of plugins/q-kb/engine/scripts/parsers.py @538e04d14af9 (RS-09).
//!
//! Parser interface: one module per language, one function each. Parsers are pure functions of the text: they never read
//! other files, never infer calls and never guess a target; candidates are checked against the index by the caller.

use crate::{parser_cpp, parser_python, rx};
use qlib::pyjson::{Map, Value};

/// A definition: `name` is qualified, `parent` is the qualified name of the enclosing one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub start: usize,
    pub end: usize,
    pub parent: Option<String>,
}

/// An import or an include; `include`: only the first candidate in the index counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub include: bool,
    pub candidates: Vec<String>,
    pub start: usize,
    pub end: usize,
    pub evidence: String,
    pub written: String,
}

/// What a parser found. `coverage`: "FULL" | "PARTIAL" | "FILE_ONLY".
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub language: &'static str,
    pub coverage: &'static str,
    pub parser: &'static str,
    pub symbols: Vec<Symbol>,
    pub references: Vec<Reference>,
    pub meta: Map<String, Value>,
}

/// Folders the import / include candidates are built from.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    pub source_paths: &'a [&'a str],
    pub include_paths: &'a [&'a str],
}

pub fn language(path: &str) -> &'static str {
    match rx::suffix_fold(path).as_str() {
        ".py" => "python",
        ".js" | ".jsx" => "javascript",
        ".ts" | ".tsx" => "typescript",
        ".c" | ".cpp" | ".cc" | ".cxx" | ".h" | ".hpp" | ".hh" | ".hxx" | ".inl" => "cpp",
        _ => "other",
    }
}

pub fn parse(path: &str, text: &str, options: Options<'_>) -> Parsed {
    match language(path) {
        "python" => parser_python::parse(path, text, options),
        "cpp" => parser_cpp::parse(path, text, options),
        // languages without a parser yet
        language => Parsed {
            language,
            coverage: "FILE_ONLY",
            parser: "file-only",
            symbols: Vec::new(),
            references: Vec::new(),
            meta: Map::new(),
        },
    }
}
