//! Installer, migrate. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod all;
pub mod cli;
pub mod core;
pub mod design;
pub mod env;
pub mod fetch;
pub mod flow;
pub mod guide;
pub mod kb;
pub mod migrate;
pub mod migrate_v3;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("setup", cli::main),
    ("setup all", all::main),
    ("setup env", env::main),
    ("setup fetch", fetch::main),
    ("setup migrate", migrate::main),
    ("setup plugin core", guide::main),
    ("setup plugin design", design::main),
    ("setup plugin flow", flow::main),
    ("setup plugin kb", kb::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("setup", "cli"),
    ("setup all", "all"),
    ("setup env", "env"),
    ("setup fetch", "fetch"),
    ("setup migrate", "migrate"),
    ("setup plugin core", "guide"),
    ("setup plugin design", "design"),
    ("setup plugin flow", "flow"),
    ("setup plugin kb", "kb"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
