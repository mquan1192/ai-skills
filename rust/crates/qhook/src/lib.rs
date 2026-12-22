//! Router, hooks, auto, selftest, doctor. Frame by RS-04: every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file (04-crate-contracts.md § 1).
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, clippy::todo)]

pub mod chain;
pub mod core_cmd;
pub mod doctor;
pub mod flow;
pub mod kb;
pub mod router;
pub mod write;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("auto", cmd_auto),
    ("core", core_cmd::main),
    ("doctor", doctor::main),
    ("hook", cmd_hook),
    ("hook flow-agentlog", cmd_hook_flow_agentlog),
    ("hook flow-clearguard", cmd_hook_flow_clearguard),
    ("hook flow-context", cmd_hook_flow_context),
    ("hook flow-donewatch", cmd_hook_flow_donewatch),
    ("hook flow-turnlog", cmd_hook_flow_turnlog),
    ("hook kb-guard", cmd_hook_kb_guard),
    ("hook kb-route", cmd_hook_kb_route),
    ("hook kb-session", cmd_hook_kb_session),
    ("hook write-style-remind", write::main),
    ("selftest", cmd_selftest),
];

fn cmd_auto(a: &[String]) -> Result<i32, qlib::err::QErr> {
    router::run("auto", a)
}

fn cmd_hook(a: &[String]) -> Result<i32, qlib::err::QErr> {
    router::run("hook", a)
}

fn cmd_hook_flow_agentlog(a: &[String]) -> Result<i32, qlib::err::QErr> {
    flow::run("hook flow-agentlog", a)
}

fn cmd_hook_flow_clearguard(a: &[String]) -> Result<i32, qlib::err::QErr> {
    flow::run("hook flow-clearguard", a)
}

fn cmd_hook_flow_context(a: &[String]) -> Result<i32, qlib::err::QErr> {
    flow::run("hook flow-context", a)
}

fn cmd_hook_flow_donewatch(a: &[String]) -> Result<i32, qlib::err::QErr> {
    flow::run("hook flow-donewatch", a)
}

fn cmd_hook_flow_turnlog(a: &[String]) -> Result<i32, qlib::err::QErr> {
    flow::run("hook flow-turnlog", a)
}

fn cmd_hook_kb_guard(a: &[String]) -> Result<i32, qlib::err::QErr> {
    kb::run("hook kb-guard", a)
}

fn cmd_hook_kb_route(a: &[String]) -> Result<i32, qlib::err::QErr> {
    kb::run("hook kb-route", a)
}

fn cmd_hook_kb_session(a: &[String]) -> Result<i32, qlib::err::QErr> {
    kb::run("hook kb-session", a)
}

fn cmd_selftest(a: &[String]) -> Result<i32, qlib::err::QErr> {
    router::run("selftest", a)
}

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("auto", "router"),
    ("core", "core_cmd"),
    ("doctor", "doctor"),
    ("hook", "router"),
    ("hook flow-agentlog", "flow"),
    ("hook flow-clearguard", "flow"),
    ("hook flow-context", "flow"),
    ("hook flow-donewatch", "flow"),
    ("hook flow-turnlog", "flow"),
    ("hook kb-guard", "kb"),
    ("hook kb-route", "kb"),
    ("hook kb-session", "kb"),
    ("hook write-style-remind", "write"),
    ("selftest", "router"),
];

/// argv = the words after `q`, group word included (RS-04 CHOICE-3). Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
