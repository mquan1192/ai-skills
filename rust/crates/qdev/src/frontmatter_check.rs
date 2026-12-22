//! Port of tools/frontmatter_check.py @9a737da35277 (RS-16): the frontmatter of every SKILL.md in plugins/*/skills/*/.
//!
//! - `name`: required, equals the folder name, lower case letters + digits + hyphens, <= 64 characters (over 20 is
//!   a warning), no "claude" / "anthropic". A plugin in `SHORT_NAMES` uses short names (`q-kb:search`), so the name
//!   must not start with `<plugin>-`; any other plugin needs that prefix, or one skill named as the plugin.
//! - `description`: required, <= 1,024 characters, no `<` or `>`, a Vietnamese and an English part split by ` | `;
//!   no "only use in the ... session".
//! - `disable-model-invocation`, `user-invocable`, `background`: true / false. A key outside `KNOWN` is a warning.

use crate::repo_lib::{self, Report, Scalar};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::re::{Re, flags};
use qlib::text;
use std::path::{Path, PathBuf};

/// The fields of the frontmatter table in the Claude Code skills reference (read 2026-12-22).
const KNOWN: [&str; 20] = [
    "name", "description", "when_to_use", "argument-hint", "arguments", "disable-model-invocation", "user-invocable",
    "allowed-tools", "disallowed-tools", "model", "effort", "context", "agent", "background", "hooks", "paths", "shell",
    "metadata", "license", "compatibility",
];
const BOOLEAN: [&str; 3] = ["disable-model-invocation", "user-invocable", "background"];
const SHORT_NAMES: [&str; 13] = [
    "q-design", "q-write", "q-review", "q-code", "q-kb", "q-flow", "q-core", "q-lab", "q-motion", "q-research",
    "q-video", "q-lang", "q-stack",
];
/// Short-name plugins whose main skill may keep the plugin name.
const MAIN_SKILL: [&str; 1] = ["q-write"];

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::append("plugin").help("plugin folder to check (repeatable); default: every plugin"),
    Opt::flag("quiet").short('q').help("print the verdict line only"),
];
static SPEC: Spec = Spec::new("qdev frontmatter-check", OPTS, &[]);

struct Patterns {
    name: Re,
    vi_letter: Re,
    session_only: Re,
}

impl Patterns {
    fn new() -> Result<Patterns, QErr> {
        Ok(Patterns {
            // Python `$`: also before a final newline
            name: Re::new(r"^[a-z0-9]+(-[a-z0-9]+)*$", flags::PY_DOLLAR)?,
            vi_letter: Re::new("[ăâđêôơưẠ-ỹ]", flags::I)?,
            session_only: Re::new(r"chỉ dùng trong phiên|only (use|for) (it )?in (the|a) .*session", flags::I)?,
        })
    }
}

fn check_name(rep: &mut Report, pat: &Patterns, at: &str, plugin: &str, skill_count: usize, folder: &str, name: &str) {
    if name != folder {
        rep.error(format!("{at}: name {} differs from the folder name", text::repr(name)));
    }
    if pat.name.match_start(name).is_none() || text::len(name) > 64 {
        rep.error(format!("{at}: name must be lower case letters, digits and hyphens, <= 64 characters"));
    } else if text::len(name) > 20 {
        rep.warn(format!("{at}: name longer than 20 characters"));
    }
    if name.contains("claude") || name.contains("anthropic") {
        rep.error(format!("{at}: name must not contain claude / anthropic"));
    }
    let prefixed = name.strip_prefix(plugin).is_some_and(|r| r.starts_with('-'));
    if SHORT_NAMES.contains(&plugin) {
        if prefixed || (name == plugin && !MAIN_SKILL.contains(&plugin)) {
            rep.error(format!(
                "{at}: plugin {plugin} uses short skill names: {} must not repeat the plugin name",
                text::repr(name)
            ));
        }
    } else if !(prefixed || (skill_count == 1 && name == plugin)) {
        rep.error(format!("{at}: name must start with {plugin}- (or be the plugin name for a one-skill plugin)"));
    }
}

fn check_description(rep: &mut Report, pat: &Patterns, at: &str, desc: &str) {
    if text::len(desc) > 1024 {
        rep.error(format!("{at}: description longer than 1,024 characters"));
    }
    if desc.contains(['<', '>']) {
        rep.error(format!("{at}: description contains < or >"));
    }
    let mut parts = desc.split(" | ").map(text::strip);
    match (parts.next().filter(|p| !p.is_empty()), parts.next().filter(|p| !p.is_empty())) {
        (Some(vi), Some(en)) => {
            if !pat.vi_letter.is_match(vi) {
                rep.error(format!("{at}: the first part of description must be Vietnamese"));
            }
            if pat.vi_letter.is_match(en) {
                rep.error(format!("{at}: the second part of description must be English"));
            }
        }
        _ => rep.error(format!("{at}: description needs a Vietnamese part and an English part split by ' | '")),
    }
    if pat.session_only.is_match(desc) {
        rep.error(format!("{at}: description must not limit the skill to a session or a team role"));
    }
}

fn check_skill(
    rep: &mut Report,
    pat: &Patterns,
    plugin: &str,
    skill_count: usize,
    folder: &str,
    path: &Path,
) -> Result<(), QErr> {
    let at = format!("{plugin}/skills/{folder}/SKILL.md");
    let data = match repo_lib::split_frontmatter(&repo_lib::read_text(path)?) {
        Ok((data, _)) => data,
        Err(why) => {
            rep.error(format!("{at}: {why}"));
            return Ok(());
        }
    };
    let get = |key: &str| {
        data.iter().find(|(k, _)| k == key).and_then(|(_, v)| match v {
            Scalar::Str(s) => Some(s.as_str()),
            Scalar::Bool(_) => None,
        })
    };
    match get("name").filter(|n| !n.is_empty()) {
        Some(name) => check_name(rep, pat, &at, plugin, skill_count, folder, name),
        None => rep.error(format!("{at}: name missing")),
    }
    match get("description").filter(|d| !text::strip(d).is_empty()) {
        Some(desc) => check_description(rep, pat, &at, desc),
        None => rep.error(format!("{at}: description missing")),
    }
    for key in BOOLEAN {
        if data.iter().any(|(k, v)| k == key && !matches!(v, Scalar::Bool(_))) {
            rep.error(format!("{at}: {key} must be true or false"));
        }
    }
    for (key, _) in data.iter().filter(|(k, _)| !KNOWN.contains(&k.as_str())) {
        rep.warn(format!("{at}: unknown frontmatter key {key}"));
    }
    Ok(())
}

pub fn run(root: &Path, plugin_folders: &[String], quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("frontmatter");
    let pat = Patterns::new()?;
    let plugins: Vec<(String, PathBuf)> = if plugin_folders.is_empty() {
        repo_lib::plugin_dirs(root)
    } else {
        let abs = |p: &String| qlib::fs::abspath(Path::new(p));
        plugin_folders.iter().map(|p| (repo_lib::plugin_name(Path::new(p)), abs(p))).collect()
    };
    let mut count = 0;
    for (plugin, folder) in &plugins {
        let skills = repo_lib::skill_dirs(folder);
        for (name, skill) in &skills {
            check_skill(&mut rep, &pat, plugin, skills.len(), name, &skill.join("SKILL.md"))?;
            count += 1;
        }
    }
    Ok(rep.finish(quiet, &format!("{count} SKILL.md in {} plugin(s)", plugins.len())))
}

/// `qdev frontmatter-check [--root <repo>] [--plugin <plugin folder> ...] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.values("plugin"), a.flag("quiet"))
}
