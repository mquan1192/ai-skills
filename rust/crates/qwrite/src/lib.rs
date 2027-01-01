//! q-write checks. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod fact_check;
pub mod glossary_check;
pub mod ja;
pub mod length_check;
pub mod lint_text;
pub mod mail_lint;
pub mod pptx_check;
pub mod report_lint;
pub mod source;
pub mod storyline_check;
pub mod transcript_check;
pub mod translate_check;
pub mod word;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("write fact-check", fact_check::main),
    ("write glossary-check", glossary_check::main),
    ("write length-check", length_check::main),
    ("write lint-text", lint_text::main),
    ("write mail-lint", mail_lint::main),
    ("write pptx-check", pptx_check::main),
    ("write report-lint", report_lint::main),
    ("write storyline-check", storyline_check::main),
    ("write transcript-check", transcript_check::main),
    ("write translate-check", translate_check::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("write fact-check", "fact_check"),
    ("write glossary-check", "glossary_check"),
    ("write length-check", "length_check"),
    ("write lint-text", "lint_text"),
    ("write mail-lint", "mail_lint"),
    ("write pptx-check", "pptx_check"),
    ("write report-lint", "report_lint"),
    ("write storyline-check", "storyline_check"),
    ("write transcript-check", "transcript_check"),
    ("write translate-check", "translate_check"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
