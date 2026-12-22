//! Port of tools/tag_check.py @c3706fba0507 (RS-16): a release tag names the version the repository holds.
//!
//! Tags read: every `--tag`; else, in a CI tag build, `$GITHUB_REF_NAME`; else, in a git clone, the tags on HEAD.
//! - `v<x.y.z>`: the bundle, equals `metadata.version` of marketplace.json
//! - `<plugin>--v<x.y.z>`: one plugin (`claude plugin tag`), equals its plugin.json version and the bundle version
//! - `<plugin>-v<x.y.z>`: the form before 2.2.0; an error for 2.2.0 and later, else a warning
//!
//! Any other tag is a warning. No tag: OK, or an error with `--require`.

use crate::repo_lib::{self, Report};
use crate::version_check::{marketplace, string};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::proc;
use qlib::pyjson::Value;
use qlib::re::{Re, flags};
use qlib::text;
use std::path::Path;

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::append("tag").help("tag to check (repeatable); default: the tags on HEAD"),
    Opt::flag("require").help("no release tag is an error (release)"),
    Opt::flag("quiet").short('q').help("print the verdict line only"),
];
static SPEC: Spec = Spec::new("qdev tag-check", OPTS, &[]);

/// The tags from the CI environment or git, and where they come from (or why there is none).
fn head_tags(root: &Path) -> Result<(Vec<String>, &'static str), QErr> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    if env("GITHUB_REF_TYPE").as_deref() == Some("tag")
        && let Some(name) = env("GITHUB_REF_NAME")
    {
        return Ok((vec![name], "GITHUB_REF_NAME"));
    }
    let Some(git) = proc::which("git") else { return Ok((Vec::new(), "git not found")) };
    let root_arg = root.to_string_lossy();
    let call = |rest: [&str; 2], last: Option<&str>| {
        let args: Vec<&str> = ["-C", root_arg.as_ref()].into_iter().chain(rest).chain(last).collect();
        proc::run(&git, &args, &proc::Opts::default())
    };
    let top = call(["rev-parse", "--show-toplevel"], None)?;
    let top_dir = String::from_utf8_lossy(&top.stdout).into_owned();
    // realpath, not the abspath of the Python: git names the real folder, also when the root is a link or a Windows
    // short name (8.3, as the temp folder of a CI runner)
    let norm = |p: &Path| qlib::fs::normcase(&qlib::fs::realpath(p).to_string_lossy());
    if top.code != Some(0) || norm(Path::new(text::strip(&top_dir))) != norm(root) {
        return Ok((Vec::new(), "not a git clone")); // a folder inside another repository is not this repository
    }
    let out = call(["tag", "--points-at"], Some("HEAD"))?;
    if out.code != Some(0) {
        return Ok((Vec::new(), "no HEAD"));
    }
    let list = String::from_utf8_lossy(&out.stdout).into_owned();
    let tags = text::splitlines(&list, false).into_iter().map(text::strip).filter(|t| !t.is_empty());
    Ok((tags.map(str::to_owned).collect(), "git tags on HEAD"))
}

struct Versions {
    bundle: Option<Value>,
    plugins: Vec<(String, Option<Value>)>,
}

fn versions(root: &Path) -> Result<Versions, QErr> {
    let data = repo_lib::read_json(&marketplace(root))?;
    let mut plugins = Vec::new();
    for (name, folder) in repo_lib::plugin_dirs(root) {
        let pj = repo_lib::read_json(&folder.join(".claude-plugin").join("plugin.json"))?;
        plugins.push((name, pj.get("version").cloned()));
    }
    Ok(Versions { bundle: data.get("metadata").and_then(|m| m.get("version")).cloned(), plugins })
}

struct Forms {
    bundle: Re,
    plugin: Re,
    old: Re,
}

impl Forms {
    fn new() -> Result<Forms, QErr> {
        const VER: &str = r"v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$";
        // Python `$`: also before a final newline
        let re = |head: &str| Re::new(&format!("{head}{VER}"), flags::PY_DOLLAR);
        Ok(Forms { bundle: re("^")?, plugin: re("^([a-z0-9][a-z0-9-]*?)--")?, old: re("^([a-z0-9][a-z0-9-]*?)-")? })
    }
}

/// `true` when the tag is a release tag (any form).
fn check_tag(rep: &mut Report, forms: &Forms, tag: &str, v: &Versions) -> bool {
    let bundle = string(v.bundle.as_ref());
    let is = |have: Option<&Value>, ver: &str| have.and_then(Value::as_str) == Some(ver);
    if let Some(m) = forms.bundle.match_start(tag) {
        if !is(v.bundle.as_ref(), m.group_str(1)) {
            rep.error(format!(
                "tag {tag}: the bundle version is {bundle} (marketplace.json metadata.version); tag v{bundle} or \
                 change the version"
            ));
        }
        return true;
    }
    if let Some(m) = forms.plugin.match_start(tag) {
        let (name, ver) = (m.group_str(1), m.group_str(2));
        match v.plugins.iter().find(|(n, _)| n == name) {
            None => rep.error(format!("tag {tag}: no plugin {} in plugins/", text::repr(name))),
            Some((_, have)) if !is(have.as_ref(), ver) => rep.error(format!(
                "tag {tag}: plugins/{name}/.claude-plugin/plugin.json says {}",
                string(have.as_ref())
            )),
            Some(_) if !is(v.bundle.as_ref(), ver) => rep.error(format!(
                "tag {tag}: the bundle version is {bundle}; every plugin takes it (tools/version_check.py)"
            )),
            Some(_) => {}
        }
        return true;
    }
    if let Some(m) = forms.old.match_start(tag) {
        let (name, ver) = (m.group_str(1), m.group_str(2));
        if v.plugins.iter().any(|(n, _)| n == name) {
            if repo_lib::semver_tuple(ver).unwrap_or((0, 0, 0)) >= (2, 2, 0) {
                rep.error(format!(
                    "tag {tag}: old form; from 2.2.0 a plugin tag is {name}--v{ver} (claude plugin tag)"
                ));
            } else {
                rep.warn(format!("tag {tag}: old form of a release before 2.2.0, not compared"));
            }
            return true;
        }
    }
    rep.warn(format!("tag {tag}: not a release tag (v<x.y.z> or <plugin>--v<x.y.z>), not compared"));
    false
}

pub fn run(root: &Path, tags: &[String], require: bool, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("tag");
    let (tags, origin) = if tags.is_empty() { head_tags(root)? } else { (tags.to_vec(), "--tag") };
    let v = match versions(root) {
        Ok(v) => v,
        Err(e) => {
            rep.error(format!("marketplace.json or a plugin.json not readable: {}", e.msg));
            return Ok(rep.finish(quiet, ""));
        }
    };
    let forms = Forms::new()?;
    let found = tags.iter().filter(|t| check_tag(&mut rep, &forms, t, &v)).count();
    let bundle = string(v.bundle.as_ref());
    if found == 0 && require {
        rep.error(format!("no release tag ({origin}); a release needs v{bundle} on the release commit"));
    }
    let summary = if found > 0 {
        format!("{found} release tag(s) from {origin}, version {bundle}")
    } else {
        format!("no release tag ({origin})")
    };
    Ok(rep.finish(quiet, &summary))
}

/// `qdev tag-check [--root <repo>] [--tag <tag> ...] [--require] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.values("tag"), a.flag("require"), a.flag("quiet"))
}
