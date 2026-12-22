//! q-code tools. Frame by RS-04: every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file (04-crate-contracts.md § 1).
#![forbid(unsafe_code)]

pub mod bench;
pub mod check_report;
pub mod go_check;
pub mod golden_diff;
pub mod log_tags;
pub mod rust_check;
pub mod script_skeleton;
pub mod shortcuts;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("code bench", bench::main),
    ("code check-report", check_report::main),
    ("code go-check", go_check::main),
    ("code golden-diff", golden_diff::main),
    ("code log-tags", log_tags::main),
    ("code rust-check", rust_check::main),
    ("code script-skeleton", script_skeleton::main),
    ("code shortcuts", shortcuts::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("code bench", "bench"),
    ("code check-report", "check_report"),
    ("code go-check", "go_check"),
    ("code golden-diff", "golden_diff"),
    ("code log-tags", "log_tags"),
    ("code rust-check", "rust_check"),
    ("code script-skeleton", "script_skeleton"),
    ("code shortcuts", "shortcuts"),
];

/// argv = the words after `q`, group word included (RS-04 CHOICE-3). Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
