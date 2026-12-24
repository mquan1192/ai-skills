//! Maintainer tools (never shipped). Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod baseline;
pub mod budget_check;
pub mod build_manifest;
pub mod check;
pub mod docs_check;
pub mod eol_check;
pub mod evals;
pub mod frontmatter_check;
pub mod githooks;
pub mod layout_check;
pub mod licenses;
pub mod package;
pub mod readme_check;
pub mod refs_check;
pub mod rename_map_check;
pub mod repo_lib;
pub mod rules_check;
pub mod rules_pack;
pub mod scan_terms;
pub mod skill_table;
pub mod strings_check;
pub mod tag_check;
pub mod version_check;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("baseline", baseline::main),
    ("budget-check", budget_check::main),
    ("build-manifest", build_manifest::main),
    ("check", check::main),
    ("docs-check", docs_check::main),
    ("eol-check", eol_check::main),
    ("evals blind", evals::blind_eval::main),
    ("evals preload-measure", evals::preload_measure::main),
    ("evals smoke-run", evals::smoke_run::main),
    ("evals trigger", evals::trigger_eval::main),
    ("frontmatter-check", frontmatter_check::main),
    ("githook", githooks::main),
    ("layout-check", layout_check::main),
    ("licenses", licenses::main),
    ("package", package::main),
    ("program-check", check::program_main),
    ("readme-check", readme_check::main),
    ("refs-check", refs_check::main),
    ("rename-map-check", rename_map_check::main),
    ("rules-check", rules_check::main),
    ("rules-pack", rules_pack::main),
    ("scan-terms", scan_terms::main),
    ("skill-table", skill_table::main),
    ("strings-check", strings_check::main),
    ("tag-check", tag_check::main),
    ("version-check", version_check::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("baseline", "baseline"),
    ("budget-check", "budget_check"),
    ("build-manifest", "build_manifest"),
    ("check", "check"),
    ("docs-check", "docs_check"),
    ("eol-check", "eol_check"),
    ("evals blind", "evals::blind_eval"),
    ("evals preload-measure", "evals::preload_measure"),
    ("evals smoke-run", "evals::smoke_run"),
    ("evals trigger", "evals::trigger_eval"),
    ("frontmatter-check", "frontmatter_check"),
    ("githook", "githooks"),
    ("layout-check", "layout_check"),
    ("licenses", "licenses"),
    ("package", "package"),
    ("program-check", "check"),
    ("readme-check", "readme_check"),
    ("refs-check", "refs_check"),
    ("rename-map-check", "rename_map_check"),
    ("rules-check", "rules_check"),
    ("rules-pack", "rules_pack"),
    ("scan-terms", "scan_terms"),
    ("skill-table", "skill_table"),
    ("strings-check", "strings_check"),
    ("tag-check", "tag_check"),
    ("version-check", "version_check"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: qdev {}", argv.join(" "))))),
    }
}
