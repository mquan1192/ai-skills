//! Optional plugins: lab, video, motion, research. Frame by RS-04: every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file (04-crate-contracts.md § 1).
#![forbid(unsafe_code)]

pub mod lab;
pub mod motion;
pub mod research;
pub mod video;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("lab import-source", lab::import_source::main),
    ("lab new-skill", lab::new_skill::main),
    ("lab pack-plugin", lab::pack_plugin::main),
    ("lab skill-lint", lab::skill_lint::main),
    ("lab trigger-eval", lab::trigger_eval::main),
    ("motion gsap-lint", motion::gsap_lint::main),
    ("research brief-check", research::brief_check::main),
    ("video cut-commands", video::cut_commands::main),
    ("video cutlist-check", video::cutlist_check::main),
    ("video render-plan", video::render_plan::main),
    ("video srt-check", video::srt_check::main),
    ("video storyboard-check", video::storyboard_check::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("lab import-source", "lab::import_source"),
    ("lab new-skill", "lab::new_skill"),
    ("lab pack-plugin", "lab::pack_plugin"),
    ("lab skill-lint", "lab::skill_lint"),
    ("lab trigger-eval", "lab::trigger_eval"),
    ("motion gsap-lint", "motion::gsap_lint"),
    ("research brief-check", "research::brief_check"),
    ("video cut-commands", "video::cut_commands"),
    ("video cutlist-check", "video::cutlist_check"),
    ("video render-plan", "video::render_plan"),
    ("video srt-check", "video::srt_check"),
    ("video storyboard-check", "video::storyboard_check"),
];

/// argv = the words after `q`, group word included (RS-04 CHOICE-3). Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
