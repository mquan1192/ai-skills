//! Port of tools/layout_check.py @0d5abbe2fc87 (RS-16): marketplace, plugin manifests, required files, README pairs.
//!
//! - .claude-plugin/marketplace.json: name "qkit", owner, one entry per plugins/<name>/ with its source and a
//!   description; no entry without a folder.
//! - plugin.json: name equals the folder; description, version, license; CHANGELOG.md present.
//! - README.md (Vietnamese) and README.en.md (English) come in pairs, link to each other on the first line and have
//!   the same number of headings (code blocks not counted): root, every plugin, tools/templates/readme/.
//! - UPGRADE-WITH-CLAUDE.md and its English page at the root: required, same pair rules.

use crate::repo_lib::{self, Report};
use crate::version_check::{marketplace, repr, string};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{Value, truthy};
use qlib::re::Re;
use qlib::text;
use std::path::Path;

const MARKETPLACE: &str = "qkit";
const README: (&str, &str) = ("README.md", "README.en.md");
const UPGRADE: (&str, &str) = ("UPGRADE-WITH-CLAUDE.md", "UPGRADE-WITH-CLAUDE.en.md");

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::flag("quiet").short('q').help("print the verdict line only"),
];
static SPEC: Spec = Spec::new("qdev layout-check", OPTS, &[]);

/// Number of Markdown headings outside fenced code blocks.
pub fn headings(doc: &str) -> Result<usize, QErr> {
    let fence_line = Re::new(r"^\s*(```+|~~~+)", 0)?;
    let heading = Re::new(r"^#{1,6}\s", 0)?;
    let (mut count, mut fence) = (0, None);
    for line in text::splitlines(doc, false) {
        if let Some(m) = fence_line.match_start(line) {
            let mark = m.group_str(1).chars().next();
            fence = if fence == mark { None } else { fence.or(mark) };
        } else if fence.is_none() && heading.match_start(line).is_some() {
            count += 1;
        }
    }
    Ok(count)
}

/// Check one Vietnamese / English pair; `false` when neither file exists.
fn check_pair(rep: &mut Report, folder: &Path, label: &str, (vi, en): (&str, &str)) -> Result<bool, QErr> {
    let (a, b) = (folder.join(vi), folder.join(en));
    match (a.is_file(), b.is_file()) {
        (false, false) => return Ok(false),
        (true, true) => {}
        _ => {
            rep.error(format!("{label}: {vi} and {en} must both exist"));
            return Ok(true);
        }
    }
    let (ta, tb) = (repo_lib::read_text(&a)?, repo_lib::read_text(&b)?);
    for (doc, this, other) in [(&ta, vi, en), (&tb, en, vi)] {
        let first = text::splitlines(doc, false).first().copied().unwrap_or("");
        if !first.contains(&format!("({other})")) {
            rep.error(format!("{label}: the first line of {this} must link to {other}"));
        }
    }
    let (ha, hb) = (headings(&ta)?, headings(&tb)?);
    if ha != hb {
        rep.error(format!("{label}: {vi} has {ha} headings, {en} has {hb}"));
    }
    Ok(true)
}

fn check_marketplace(rep: &mut Report, m: &Value, names: &[&str]) {
    if m.get("name").and_then(Value::as_str) != Some(MARKETPLACE) {
        rep.error(format!("marketplace.json: name must be '{MARKETPLACE}'"));
    }
    if !m.get("owner").and_then(|o| o.get("name")).is_some_and(truthy) {
        rep.error("marketplace.json: owner.name missing");
    }
    let mut listed: Vec<Option<&Value>> = Vec::new();
    for entry in m.get("plugins").and_then(Value::as_array).into_iter().flatten() {
        let name = entry.get("name").filter(|n| !n.is_null());
        listed.push(name);
        let (shown, plain) = (repr(name), string(name));
        if !name.and_then(Value::as_str).is_some_and(|n| names.contains(&n)) {
            rep.error(format!("marketplace.json: entry {shown} has no plugins/{plain}/ folder"));
            continue;
        }
        if entry.get("source").and_then(Value::as_str) != Some(format!("./plugins/{plain}").as_str()) {
            rep.error(format!("marketplace.json: entry {shown} source must be ./plugins/{plain}"));
        }
        if !entry.get("description").is_some_and(truthy) {
            rep.error(format!("marketplace.json: entry {shown} has no description"));
        }
    }
    for name in names {
        if !listed.iter().any(|l| l.and_then(Value::as_str) == Some(*name)) {
            rep.error(format!("marketplace.json: plugins/{name}/ is not listed"));
        }
    }
    if listed.iter().enumerate().any(|(i, l)| listed.iter().take(i).any(|k| k == l)) {
        rep.error("marketplace.json: a plugin is listed twice");
    }
}

pub fn run(root: &Path, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("layout");
    let plugins = repo_lib::plugin_dirs(root);
    let mpath = marketplace(root);
    if mpath.is_file() {
        let names: Vec<&str> = plugins.iter().map(|(n, _)| n.as_str()).collect();
        check_marketplace(&mut rep, &repo_lib::read_json(&mpath)?, &names);
    } else {
        rep.error(".claude-plugin/marketplace.json missing");
    }
    for (name, folder) in &plugins {
        let pj = repo_lib::read_json(&folder.join(".claude-plugin").join("plugin.json"))?;
        if pj.get("name").and_then(Value::as_str) != Some(name) {
            rep.error(format!("plugins/{name}: plugin.json name {} differs from the folder", repr(pj.get("name"))));
        }
        for key in ["description", "version", "license"] {
            if !pj.get(key).is_some_and(truthy) {
                rep.error(format!("plugins/{name}: plugin.json {key} missing"));
            }
        }
        if !folder.join("CHANGELOG.md").is_file() {
            rep.error(format!("plugins/{name}: CHANGELOG.md missing"));
        }
        check_pair(&mut rep, folder, &format!("plugins/{name}"), README)?;
    }
    if !check_pair(&mut rep, root, "root", README)? {
        rep.error("root: README.md and README.en.md missing");
    }
    if !check_pair(&mut rep, root, "root upgrade page", UPGRADE)? {
        rep.error("root: UPGRADE-WITH-CLAUDE.md and UPGRADE-WITH-CLAUDE.en.md missing");
    }
    // a missing folder is a pair of missing files: nothing to check
    check_pair(&mut rep, &root.join("tools").join("templates").join("readme"), "tools/templates/readme", README)?;
    Ok(rep.finish(quiet, &format!("{} plugin(s)", plugins.len())))
}

/// `qdev layout-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.flag("quiet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_skip_code_blocks() -> Result<(), QErr> {
        assert_eq!(headings("# a\n```\n# no\n~~~\n# no\n```\n## b\n#no\n####### no\n")?, 2);
        Ok(())
    }
}
