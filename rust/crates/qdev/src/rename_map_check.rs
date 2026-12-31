//! Port of tools/rename_map_check.py @03ec61a5b666: check shared/rename-map.json (old name -> new name).
//!
//! schema 1, "since" SemVer, "entries" list; each row: known kind and package, old, new or null with a note,
//! redirect only for skills, remove_in later than since; one row per (kind, package, old); a skill row leads,
//! through later rows, to a skill folder that exists, and its old name is gone; a row that is due gives a warning.
//! New in 4.0: the copy built into `q` (`COPY`) is the same file.

use crate::repo_lib::{self, Report};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Value};
use std::path::{Path, PathBuf};

const KINDS: [&str; 9] = ["plugin", "skill", "hook", "command", "script", "tool", "config", "marker", "doc"];
const PACKAGES: [&str; 19] = [
    "kb", "flow", "writing-style", "design", "review", "code",
    // the plugins since 3.0 (Q Kit)
    "q-core", "q-kb", "q-flow", "q-write", "q-design", "q-review", "q-code", "q-lab", "q-motion", "q-video", "q-research",
    "q-lang", "q-stack",
];

/// The copy that `q` holds; a tree without it is not asked for one.
const COPY: &str = "rust/crates/qhook/src/data/rename-map.json";

const SPEC: Spec = Spec::new(
    "qdev rename-map-check",
    &[
        Opt::value("root").help("repository (default: the one around the current folder)"),
        Opt::value("map").help("rename map (default: <root>/shared/rename-map.json)"),
        Opt::flag("quiet").short('q'),
    ],
    &[],
);

/// `str(value)`.
fn show(v: &Value) -> String {
    v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned)
}

/// Why a file cannot be read, by the name of the 3.x message.
fn reason(path: &Path, e: &QErr) -> String {
    for name in ["JSONDecodeError", "UnicodeDecodeError"] {
        if e.msg.starts_with(name) {
            return name.to_owned();
        }
    }
    if !path.exists() { "FileNotFoundError" } else if path.is_dir() { "IsADirectoryError" } else { "OSError" }.to_owned()
}

/// The skill name a skill row leads to at last: follows rows of `pkg` whose old name is the current name.
/// `None` when the chain loops.
fn final_skill(rows: &[Value], pkg: &str, new: &str) -> Option<String> {
    let next = |skill: &str| {
        rows.iter().rev().filter_map(Value::as_object).find_map(|r| {
            let is = |key: &str, want: &str| r.get(key).and_then(Value::as_str) == Some(want);
            (is("kind", "skill") && is("package", pkg) && is("old", skill)).then(|| r.get("new")?.as_str()).flatten()
        })
    };
    let own = format!("{pkg}:");
    let mut seen: Vec<String> = Vec::new();
    let mut name = new;
    loop {
        let skill = name.strip_prefix(&own).unwrap_or(name);
        if seen.iter().any(|s| s == skill) {
            return None;
        }
        seen.push(skill.to_owned());
        match next(skill) {
            Some(n) if n != name => name = n,
            _ => return Some(skill.to_owned()),
        }
    }
}

type Version = (u64, u64, u64);

fn semver(v: Option<&Value>) -> Option<Version> {
    v.and_then(Value::as_str).and_then(repo_lib::semver_tuple)
}

/// kind, package, old and the plain fields of one row; the parsed `remove_in`.
fn check_fields(rep: &mut Report, at: &str, row: &Map<String, Value>, since: Option<Version>) -> Option<Version> {
    let field = |key: &str| row.get(key).unwrap_or(&Value::Null);
    let (kind, pkg) = (field("kind"), field("package"));
    if !kind.as_str().is_some_and(|k| KINDS.contains(&k)) {
        rep.error(format!("{at}: unknown kind {}", pyjson::repr(kind)));
    }
    if !pkg.as_str().is_some_and(|p| p == "*" || PACKAGES.contains(&p)) {
        rep.error(format!("{at}: unknown package {}", pyjson::repr(pkg)));
    }
    if field("old").as_str().is_none_or(str::is_empty) {
        rep.error(format!("{at}: old missing"));
    }
    // q core doctor puts the plugin in front of it: with the prefix the old name is never found
    if let (Some("skill"), Some(p), Some(old)) = (kind.as_str(), pkg.as_str(), field("old").as_str())
        && old.strip_prefix(p).is_some_and(|rest| rest.starts_with(':'))
    {
        rep.error(format!("{at}: old {} must not hold the plugin name {p}:", show(field("old"))));
    }
    match row.get("new") {
        Some(Value::Null) => {
            if !pyjson::truthy(field("note")) {
                rep.error(format!("{at}: new is null without a note"));
            }
        }
        Some(Value::String(s)) if !s.is_empty() => {}
        _ => rep.error(format!("{at}: new must be a name or null")),
    }
    match field("redirect").as_bool() {
        None => rep.error(format!("{at}: redirect must be true or false")),
        Some(true) if kind.as_str() != Some("skill") => {
            rep.error(format!("{at}: only skill rows can have a redirect"));
        }
        Some(_) => {}
    }
    let gone = semver(row.get("remove_in"));
    match (gone, since) {
        (None, _) => rep.error(format!("{at}: remove_in must be SemVer")),
        (Some(r), Some(s)) if r <= s => rep.error(format!("{at}: remove_in must be later than since")),
        _ => {}
    }
    gone
}

/// The new name of a skill row exists as a skill folder, the old one does not.
fn check_skill_row(rep: &mut Report, at: &str, rows: &[Value], row: &Map<String, Value>, pkg: &str, skills: &[String]) {
    let old = row.get("old").unwrap_or(&Value::Null);
    if let Some(new) = row.get("new").and_then(Value::as_str).filter(|n| !n.is_empty()) {
        match final_skill(rows, pkg, new) {
            None => rep.error(format!("{at}: the chain of skill names from {} loops", show(old))),
            Some(s) if !s.is_empty() && !skills.contains(&s) => {
                rep.error(format!("{at}: new skill {new} not found in plugins/{pkg}/skills/"));
            }
            Some(_) => {}
        }
    }
    if old.as_str().is_some_and(|o| skills.iter().any(|s| s == o)) {
        rep.error(format!("{at}: old skill {} still exists in plugins/{pkg}/skills/", show(old)));
    }
}

fn run(root: &Path, map_file: Option<&str>, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("rename-map");
    let path = match map_file {
        Some(m) if !m.is_empty() => PathBuf::from(m),
        _ => root.join("shared").join("rename-map.json"),
    };
    let data = match repo_lib::read_json(&path) {
        Ok(d) => d,
        Err(e) => {
            rep.error(format!("cannot read the rename map: {}", reason(&path, &e)));
            return Ok(rep.finish(quiet, ""));
        }
    };
    let copy = root.join(COPY);
    if map_file.is_none() && copy.is_file() && qlib::fs::read_bytes(&copy)? != qlib::fs::read_bytes(&path)? {
        rep.error(format!("{COPY} differs from shared/rename-map.json; copy the file in shared/ over it"));
    }
    let plugins = repo_lib::plugin_dirs(root);
    let schema = data.get("schema");
    if schema.and_then(Value::as_f64) != Some(1.0) {
        rep.error("schema must be 1");
    }
    let since = semver(data.get("since"));
    if since.is_none() {
        rep.error("since must be SemVer");
    }
    let Some(entries) = data.get("entries").and_then(Value::as_array).filter(|e| !e.is_empty()) else {
        rep.error("entries must be a non-empty list");
        return Ok(rep.finish(quiet, ""));
    };
    let mut seen: Vec<[&Value; 3]> = Vec::new();
    for (n, item) in entries.iter().enumerate() {
        let at = format!("row {}", n + 1);
        let Some(row) = item.as_object() else {
            rep.error(format!("{at}: not an object"));
            continue;
        };
        let gone = check_fields(&mut rep, &at, row, since);
        let field = |key: &str| row.get(key).unwrap_or(&Value::Null);
        let key = [field("kind"), field("package"), field("old")];
        let [kind, pkg, old] = key;
        if seen.contains(&key) {
            rep.error(format!("{at}: duplicate row {} {} {}", show(kind), show(pkg), show(old)));
        }
        seen.push(key);
        let Some((name, folder)) = plugins.iter().find(|(p, _)| pkg.as_str() == Some(p)) else { continue };
        if kind.as_str() == Some("skill") {
            let skills: Vec<String> = repo_lib::skill_dirs(folder).into_iter().map(|(s, _)| s).collect();
            if !skills.is_empty() {
                check_skill_row(&mut rep, &at, entries, row, name, &skills);
            }
        }
        if let Some(gone) = gone {
            let manifest = repo_lib::read_json(&folder.join(".claude-plugin").join("plugin.json"))?;
            if let Some(v) = semver(manifest.get("version")).filter(|v| *v >= gone) {
                rep.warn(format!(
                    "{at}: {} {} is due for removal in {} (plugin {name} is at {}.{}.{})",
                    show(kind),
                    show(old),
                    show(field("remove_in")),
                    v.0,
                    v.1,
                    v.2
                ));
            }
        }
    }
    Ok(rep.finish(quiet, &format!("{} row(s)", entries.len())))
}

/// `qdev rename-map-check [--root <repo>] [--map <file>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.value("map"), a.flag("quiet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(list: &[(&str, &str)]) -> Vec<Value> {
        list.iter().map(|(o, n)| qlib::obj! {"kind" => "skill", "package" => "q-kb", "old" => *o, "new" => *n}).collect()
    }

    #[test]
    fn chains_are_followed_and_loops_found() {
        let r = rows(&[("q-kb-search", "kb-search"), ("kb-search", "q-kb:search")]);
        assert_eq!(final_skill(&r, "q-kb", "kb-search").as_deref(), Some("search"));
        assert_eq!(final_skill(&r, "q-kb", "q-kb:index").as_deref(), Some("index"));
        let r = rows(&[("aa", "bb"), ("bb", "aa")]);
        assert_eq!(final_skill(&r, "q-kb", "bb"), None);
        // a row that names itself ends the chain
        assert_eq!(final_skill(&rows(&[("aa", "aa")]), "q-kb", "aa").as_deref(), Some("aa"));
    }
}
