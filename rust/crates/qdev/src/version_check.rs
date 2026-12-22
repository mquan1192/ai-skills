//! Port of tools/version_check.py @d2967116c2ef (RS-16): one version for the whole bundle, the same in every place.
//!
//! The bundle version is `metadata.version` of .claude-plugin/marketplace.json. Every plugin carries it in
//! plugin.json, MANIFEST.json and the first version heading of its CHANGELOG.md; the root CHANGELOG.md starts with it
//! too. The plugin entries of marketplace.json carry no `version`.

use crate::repo_lib::{self, Report};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use std::path::{Path, PathBuf};

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::flag("quiet").short('q').help("print the verdict line only"),
];
static SPEC: Spec = Spec::new("qdev version-check", OPTS, &[]);

/// `%r` of a value that may be missing (`dict.get`).
pub(crate) fn repr(v: Option<&Value>) -> String {
    v.map_or_else(|| "None".to_owned(), pyjson::repr)
}

/// `%s` of a value that may be missing.
pub(crate) fn string(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        other => repr(other),
    }
}

pub(crate) fn marketplace(root: &Path) -> PathBuf {
    root.join(".claude-plugin").join("marketplace.json")
}

/// The bundle version of marketplace.json, or the error line.
pub fn bundle_version(root: &Path) -> Result<String, String> {
    let path = marketplace(root);
    if !path.is_file() {
        return Err("marketplace.json missing: .claude-plugin/marketplace.json holds the bundle version".to_owned());
    }
    let Ok(data) = repo_lib::read_json(&path) else {
        return Err("marketplace.json is not valid JSON".to_owned());
    };
    let version = data.get("metadata").and_then(|m| m.get("version"));
    match version.and_then(Value::as_str).filter(|v| repo_lib::semver_tuple(v).is_some()) {
        Some(v) => Ok(v.to_owned()),
        None => Err(format!(
            "marketplace.json: metadata.version {} is not SemVer; set it to the bundle version, for example \"2.2.0\"",
            repr(version)
        )),
    }
}

fn check_plugin(rep: &mut Report, bundle: Option<&str>, name: &str, folder: &Path) -> Result<(), QErr> {
    let plugin_json = repo_lib::read_json(&folder.join(".claude-plugin").join("plugin.json"))?;
    let pj = plugin_json.get("version").filter(|v| !v.is_null());
    let mpath = folder.join("MANIFEST.json");
    let manifest = if mpath.is_file() { Some(repo_lib::read_json(&mpath)?) } else { None };
    let mj = manifest.as_ref().and_then(|m| m.get("version")).filter(|v| !v.is_null());
    let cl = repo_lib::changelog_version(&folder.join("CHANGELOG.md")).map(Value::String);
    match pj.and_then(Value::as_str).filter(|v| repo_lib::semver_tuple(v).is_some()) {
        None => rep.error(format!("{name}: plugin.json version {} is not SemVer", repr(pj))),
        Some(v) => {
            if let Some(b) = bundle.filter(|b| *b != v) {
                rep.error(format!(
                    "{name}: plugin.json version {v} != bundle {b} (marketplace.json metadata.version); one version \
                     for every plugin: set plugin.json, add the CHANGELOG.md heading, then build_manifest.py --write"
                ));
            }
        }
    }
    if mj != pj {
        rep.error(format!(
            "{name}: MANIFEST.json version {} != plugin.json {}; run python tools/build_manifest.py --write",
            repr(mj),
            repr(pj)
        ));
    }
    if cl.as_ref() != pj {
        rep.error(format!(
            "{name}: CHANGELOG.md version {} != plugin.json {}; the first '## [x.y.z]' heading must be the plugin \
             version",
            repr(cl.as_ref()),
            repr(pj)
        ));
    }
    Ok(())
}

pub fn run(root: &Path, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("versions");
    let bundle = match bundle_version(root) {
        Ok(v) => Some(v),
        Err(problem) => {
            rep.error(problem);
            None
        }
    };
    let bundle = bundle.as_deref();
    let mut seen = Vec::new();
    for (name, folder) in repo_lib::plugin_dirs(root) {
        check_plugin(&mut rep, bundle, &name, &folder)?;
        seen.push(name);
    }
    let root_cl = root.join("CHANGELOG.md");
    if !root_cl.is_file() {
        rep.error(format!(
            "CHANGELOG.md missing at the repository root: add it with a '## [{}]' heading and one line per plugin \
             CHANGELOG",
            bundle.unwrap_or("x.y.z")
        ));
    } else if let Some(b) = bundle {
        let first = repo_lib::changelog_version(&root_cl).map(Value::String);
        if first.as_ref().and_then(Value::as_str) != Some(b) {
            rep.error(format!(
                "CHANGELOG.md (root): first version heading {} != bundle {b}; add a '## [{b}]' section at the top",
                repr(first.as_ref())
            ));
        }
    }
    // an unreadable marketplace.json is already an error above
    let market = repo_lib::read_json(&marketplace(root)).unwrap_or(Value::Null);
    for entry in market.get("plugins").and_then(Value::as_array).into_iter().flatten() {
        if entry.get("version").is_some() {
            rep.error(format!(
                "marketplace.json: entry {} has a version; keep it only in plugin.json",
                repr(entry.get("name"))
            ));
        }
    }
    let names = if seen.is_empty() { "no plugin".to_owned() } else { seen.join(", ") };
    Ok(rep.finish(quiet, &format!("bundle {}: {names}", bundle.unwrap_or("?"))))
}

/// `qdev version-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.flag("quiet"))
}
