//! q-code tools: every `pub mod` line and the dispatch table are here.
#![forbid(unsafe_code)]

pub mod bench;
pub mod check_report;
pub mod cpp_check;
pub mod go_check;
pub mod golden_diff;
pub mod lang_detect;
pub mod lang_scan;
pub mod lint;
pub mod log_tags;
pub mod mask;
pub mod mask_lang;
pub mod mutate;
pub mod pack;
pub mod patch;
pub mod rules;
pub mod rust_check;
pub mod script_skeleton;
pub mod shortcuts;
#[cfg(test)]
mod testing;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("code bench", bench::main),
    ("code check-report", check_report::main),
    ("code cpp-check", cpp_check::main),
    ("code go-check", go_check::main),
    ("code golden-diff", golden_diff::main),
    ("code lang-detect", lang_detect::main),
    ("code lang-scan", lang_scan::main),
    ("code log-tags", log_tags::main),
    ("code mutate", mutate::main),
    ("code rules", rules::main),
    ("code rust-check", rust_check::main),
    ("code script-skeleton", script_skeleton::main),
    ("code shortcuts", shortcuts::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("code bench", "bench"),
    ("code check-report", "check_report"),
    ("code cpp-check", "compile C++ with warnings, run clang-tidy"),
    ("code go-check", "go_check"),
    ("code golden-diff", "golden_diff"),
    ("code lang-detect", "languages, versions and tools of a project"),
    ("code lang-scan", "rule candidates in files or in a patch"),
    ("code log-tags", "log_tags"),
    ("code mutate", "changes the code in a copy and lists what the tests do not notice"),
    ("code rules", "rows of a rule pack"),
    ("code rust-check", "rust_check"),
    ("code script-skeleton", "script_skeleton"),
    ("code shortcuts", "shortcuts"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_tables_name_the_same_commands() {
        let a: Vec<&str> = TABLE.iter().map(|t| t.0).collect();
        let b: Vec<&str> = COMMANDS.iter().map(|t| t.0).collect();
        assert_eq!(a, b);
    }
}
