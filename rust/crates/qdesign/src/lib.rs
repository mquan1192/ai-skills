//! q-design checks and renderers. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod chart;
mod compare;
pub mod contrast_gate;
pub mod deck_check;
pub mod deck_pdf;
pub mod diagram;
mod firefox;
pub mod html_to_pdf;
pub mod page_look;
mod png;
pub mod render_check;
pub mod report_check;
pub mod shot;
pub mod svg_chart;
mod svg_id;
mod theme;
pub mod ui_lint;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("design chart", chart::main),
    ("design contrast-gate", contrast_gate::main),
    ("design deck-check", deck_check::main),
    ("design deck-pdf", deck_pdf::main),
    ("design diagram", diagram::main),
    ("design html-to-pdf", html_to_pdf::main),
    ("design render-check", render_check::main),
    ("design report-check", report_check::main),
    ("design shot", shot::main),
    ("design svg-chart", svg_chart::main),
    ("design ui-lint", ui_lint::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("design chart", "chart"),
    ("design contrast-gate", "contrast_gate"),
    ("design deck-check", "deck_check"),
    ("design deck-pdf", "deck_pdf"),
    ("design diagram", "diagram"),
    ("design html-to-pdf", "html_to_pdf"),
    ("design render-check", "render_check"),
    ("design report-check", "report_check"),
    ("design shot", "shot"),
    ("design svg-chart", "svg_chart"),
    ("design ui-lint", "ui_lint"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}
