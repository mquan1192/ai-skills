//! q-flow commands. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod autonomy;
pub mod baseline;
pub mod board;
pub mod cards;
pub mod cicheck;
pub mod cli;
pub mod core;
pub mod daily;
pub mod decisions;
pub mod gate;
pub mod ma_run;
pub mod outscan;
pub mod plan_check;
pub mod preload;
pub mod raid_check;
pub mod release;
pub mod repocheck;
pub mod report;
pub mod review;
pub mod scope;
mod sheet;
pub mod skills;
pub mod steplog;
pub mod tasks;
pub mod testcount;
pub mod ticket;
pub mod tiers;
pub mod trash;

#[cfg(test)]
mod cardtests;
#[cfg(test)]
pub mod testkit;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("flow", cli::main),
    ("flow autonomy", autonomy::main),
    ("flow ci-check", cicheck::main),
    ("flow daily", daily::main),
    ("flow ma-run", ma_run::main),
    ("flow outscan", outscan::main),
    ("flow plan-check", plan_check::main),
    ("flow raid-check", raid_check::main),
    ("flow repo-check", repocheck::main),
    ("flow scope-check", scope::main),
    ("flow skills", skills::main),
    ("flow task", tasks::main),
    ("flow task tier", tiers::main),
    ("flow trash", trash::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("flow", "cli"),
    ("flow autonomy", "autonomy"),
    ("flow ci-check", "cicheck"),
    ("flow daily", "daily"),
    ("flow ma-run", "ma_run"),
    ("flow outscan", "outscan"),
    ("flow plan-check", "plan_check"),
    ("flow raid-check", "raid_check"),
    ("flow repo-check", "repocheck"),
    ("flow scope-check", "scope"),
    ("flow skills", "skills"),
    ("flow task", "tasks"),
    ("flow task tier", "tiers"),
    ("flow trash", "trash"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
