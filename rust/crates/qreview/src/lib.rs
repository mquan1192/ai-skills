//! q-review tools. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod change_set;
pub mod code_report;
pub mod design_report;
pub mod doc_report;
pub mod doc_scan;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("review change-set", change_set::main),
    ("review code-check-report", code_report::main),
    ("review design-check-report", design_report::main),
    ("review doc-check-report", doc_report::main),
    ("review doc-scan", doc_scan::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("review change-set", "change_set"),
    ("review code-check-report", "code_report"),
    ("review design-check-report", "design_report"),
    ("review doc-check-report", "doc_report"),
    ("review doc-scan", "doc_scan"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
