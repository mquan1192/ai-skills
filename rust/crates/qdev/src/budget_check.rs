//! Port of tools/budget_check.py @c9cbdbbc4b7c: static token budget of every plugin (limits in budget.json).
//!
//! Measured layers (characters = code points, bytes = UTF-8 bytes):
//! - `description`: target / max per skill; the sums per plugin and over all plugins count only the skills the model
//!   may call (a skill with `disable-model-invocation: true` is listed as "manual"), `when_to_use` included
//! - `rules`: text that is always loaded, per plugin and over all; a line that pulls in a file with `@path` is an error
//! - `skill_body`: target / max lines and bytes of each SKILL.md below its frontmatter (what an open skill loads)
//! - `references`: max bytes, a table of contents over `toc_after_lines` lines, max depth; `exempt` folders have their
//!   own depth and need a reason
//! - `size`: number of plugins and skills; `paths`: byte sum of the named reading paths
//!
//! The limits are read from `--budget`, else `<root>/tools/budget.json`, else the tools/budget.json of the repository
//! around the current folder.

use crate::repo_lib::{self, Report, Scalar};
use crate::version_check::repr;
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::glob::fnmatch;
use qlib::pyjson::Value;
use qlib::re::{Re, flags};
use qlib::text;
use std::path::{Path, PathBuf};

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::value("budget").help("limits file; default: tools/budget.json"),
    Opt::append("plugin").help("plugin folder to check (repeatable); default: every plugin"),
    Opt::flag("quiet").short('q').help("print the verdict line only"),
];
static SPEC: Spec = Spec::new("qdev budget-check", OPTS, &[]);

fn lacks(at: &str) -> QErr {
    QErr::failed(format!("budget.json: {at} is missing or has the wrong type"))
}

/// The number `<group>.<key>` of budget.json.
fn limit(budget: &Value, group: &str, key: &str) -> Result<u64, QErr> {
    budget.get(group).and_then(|g| g.get(key)).and_then(Value::as_u64).ok_or_else(|| lacks(&format!("{group}.{key}")))
}

struct Exempt {
    folder: String,
    max_depth: u64,
}

struct Limits {
    desc_target: u64,
    desc_max: u64,
    desc_plugin: u64,
    rules_plugin: u64,
    rules_files: Vec<String>,
    body_target: (u64, u64),
    body_max: (u64, u64),
    ref_bytes: u64,
    ref_toc: u64,
    ref_depth: u64,
    exempt: Vec<Exempt>,
}

impl Limits {
    /// Read the limits; a bad `references.exempt` entry is an error line.
    fn read(b: &Value, rep: &mut Report) -> Result<Limits, QErr> {
        let files = b.get("rules").and_then(|r| r.get("files")).and_then(Value::as_array);
        let mut exempt = Vec::new();
        let entries = b.get("references").and_then(|r| r.get("exempt")).and_then(Value::as_array);
        for e in entries.into_iter().flatten() {
            let folder = e.get("folder").and_then(Value::as_str).unwrap_or("");
            let reason = e.get("reason").and_then(Value::as_str).unwrap_or("");
            let max_depth = e.get("max_depth").and_then(Value::as_u64);
            let place = folder.contains("/references/") && folder.ends_with('/');
            if !place || max_depth.is_none() || text::strip(reason).is_empty() {
                rep.error(format!(
                    "budget.json: references.exempt entry {} needs folder (…/references/<sub>/), max_depth and a reason",
                    repr(e.get("folder"))
                ));
            }
            if let Some(max_depth) = max_depth.filter(|_| place) {
                exempt.push(Exempt { folder: folder.to_owned(), max_depth });
            }
        }
        Ok(Limits {
            desc_target: limit(b, "description", "target_chars")?,
            desc_max: limit(b, "description", "max_chars")?,
            desc_plugin: limit(b, "description", "max_chars_per_plugin")?,
            rules_plugin: limit(b, "rules", "max_chars_per_plugin")?,
            rules_files: files
                .ok_or_else(|| lacks("rules.files"))?
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            body_target: (limit(b, "skill_body", "target_lines")?, limit(b, "skill_body", "target_bytes")?),
            body_max: (limit(b, "skill_body", "max_lines")?, limit(b, "skill_body", "max_bytes")?),
            ref_bytes: limit(b, "references", "max_bytes")?,
            ref_toc: limit(b, "references", "toc_after_lines")?,
            ref_depth: limit(b, "references", "max_depth")?,
            exempt,
        })
    }
}

struct Patterns {
    toc: Re,
    at_include: Re,
}

impl Patterns {
    fn new() -> Result<Patterns, QErr> {
        Ok(Patterns {
            toc: Re::new(r"^#+\s*(table of contents|contents|mục lục|目次)\s*$", flags::I | flags::M)?,
            at_include: Re::new(r"^\s*@[\w./\\-]+\s*$", flags::M)?,
        })
    }
    fn has_toc(&self, doc: &str) -> bool {
        let head: Vec<&str> = text::splitlines(doc, false).into_iter().take(60).collect();
        let head = head.join("\n");
        self.toc.is_match(&head) || head.matches("](#").count() >= 3
    }
}

/// Character sums of one plugin.
struct Total {
    plugin: String,
    desc: u64,
    rules: u64,
    manual: u64,
}

struct Check<'a> {
    rep: &'a mut Report,
    lim: &'a Limits,
    pat: &'a Patterns,
}

fn chars(s: &str) -> u64 {
    text::len(s) as u64
}

fn count(s: &str, c: char) -> u64 {
    s.matches(c).count() as u64
}

impl Check<'_> {
    /// `(loaded characters, manual)` of one SKILL.md, after its own limits are checked.
    fn skill(&mut self, at: &str, path: &Path) -> Result<(u64, bool), QErr> {
        let raw = qlib::fs::read_bytes(path)?;
        let whole = qlib::fs::decode(raw)?;
        let doc = whole.strip_prefix('\u{feff}').unwrap_or(&whole);
        let (mut loaded, mut manual) = (0, false);
        let mut body = doc.to_owned();
        if let Ok((data, text)) = repo_lib::split_frontmatter(doc) {
            body = text;
            let get = |key: &str| data.iter().find(|(k, _)| k == key).map(|(_, v)| v);
            if let Some(Scalar::Str(desc)) = get("description") {
                let n = chars(desc);
                loaded = n;
                if let Some(Scalar::Str(when)) = get("when_to_use") {
                    loaded += chars(when); // Claude Code adds it after the description in the skill listing
                }
                manual = get("disable-model-invocation") == Some(&Scalar::Bool(true));
                if n > self.lim.desc_max {
                    self.rep.error(format!("{at}: description {n} characters > max {}", self.lim.desc_max));
                } else if n > self.lim.desc_target {
                    self.rep.warn(format!("{at}: description {n} characters > target {}", self.lim.desc_target));
                }
            }
        }
        let size = body.len() as u64;
        let lines = count(&body, '\n') + u64::from(!body.ends_with('\n'));
        let over = |(l, b): (u64, u64)| lines > l || size > b;
        let say = |word: &str, (l, b): (u64, u64)| {
            format!("{at}: {lines} lines / {size} bytes > {word} {l} lines / {b} bytes")
        };
        if over(self.lim.body_max) {
            self.rep.error(say("max", self.lim.body_max));
        } else if over(self.lim.body_target) {
            self.rep.warn(say("target", self.lim.body_target));
        }
        Ok((loaded, manual))
    }

    fn reference(&mut self, at: &str, rel: &str, path: &Path) -> Result<(), QErr> {
        let exempt = self.lim.exempt.iter().find(|e| at.starts_with(&e.folder));
        let depth = exempt.map_or(self.lim.ref_depth, |e| e.max_depth);
        if count(rel, '/') >= depth {
            self.rep.error(format!("{at}: references deeper than {depth} level"));
        }
        if exempt.is_some() {
            return Ok(());
        }
        let raw = qlib::fs::read_bytes(path)?;
        if raw.len() as u64 > self.lim.ref_bytes {
            self.rep.error(format!("{at}: {} bytes > max {}", raw.len(), self.lim.ref_bytes));
        }
        if rel.ends_with(".md") {
            let doc = String::from_utf8_lossy(&raw);
            if count(&doc, '\n') > self.lim.ref_toc && !self.pat.has_toc(doc.trim_start_matches('\u{feff}')) {
                self.rep.error(format!("{at}: over {} lines without a table of contents", self.lim.ref_toc));
            }
        }
        Ok(())
    }

    /// The named reading paths of budget.json ("paths").
    fn paths(&mut self, budget: &Value, plugin: &str, folder: &Path) -> Result<(), QErr> {
        let items = budget.get("paths").and_then(|p| p.get(plugin)).and_then(Value::as_array);
        for item in items.into_iter().flatten() {
            let name = repr(item.get("name"));
            let mut size = 0;
            let files = item.get("files").and_then(Value::as_array);
            for rel in files.into_iter().flatten().filter_map(Value::as_str) {
                let p = folder.join(rel);
                if p.is_file() {
                    size += std::fs::metadata(&p)?.len();
                } else {
                    self.rep.error(format!("{plugin}: path {name} lists a missing file {rel}"));
                }
            }
            let max = limit(budget, "path", "max_bytes")?;
            if size > max {
                self.rep.error(format!("{plugin}: path {name} {size} bytes > max {max}"));
            }
        }
        Ok(())
    }

    fn plugin(&mut self, budget: &Value, plugin: &str, folder: &Path) -> Result<Total, QErr> {
        let mut total = Total { plugin: plugin.to_owned(), desc: 0, rules: 0, manual: 0 };
        for (name, skill) in repo_lib::skill_dirs(folder) {
            let (loaded, manual) =
                self.skill(&format!("{plugin}/skills/{name}/SKILL.md"), &skill.join("SKILL.md"))?;
            // a manual skill is never loaded: not part of the always-on sums
            *(if manual { &mut total.manual } else { &mut total.desc }) += loaded;
            let refs = skill.join("references");
            for rel in repo_lib::walk_files(&refs) {
                self.reference(&format!("{plugin}/skills/{name}/references/{rel}"), &rel, &refs.join(&rel))?;
            }
        }
        if total.desc > self.lim.desc_plugin {
            self.rep.error(format!(
                "{plugin}: descriptions {} characters > max {} per plugin",
                total.desc, self.lim.desc_plugin
            ));
        }
        for rel in crate::build_manifest::plugin_files(folder) {
            if !self.lim.rules_files.iter().any(|p| fnmatch(&rel, p)) {
                continue;
            }
            let doc = repo_lib::read_text(&folder.join(&rel))?;
            total.rules += chars(&doc);
            if self.pat.at_include.is_match(&doc) {
                self.rep.error(format!("{plugin}/{rel}: always-loaded text pulls in a file with @"));
            }
        }
        if total.rules > self.lim.rules_plugin {
            self.rep.error(format!(
                "{plugin}: always-loaded rules {} characters > max {} per plugin",
                total.rules, self.lim.rules_plugin
            ));
        }
        self.paths(budget, plugin, folder)?;
        Ok(total)
    }
}

/// The limits file when `--budget` is not given.
fn default_budget(root: &Path) -> PathBuf {
    let of = |r: &Path| r.join("tools").join("budget.json");
    let own = of(root);
    if own.is_file() { own } else { of(&repo_lib::repo_root(None)) }
}

pub fn run(root: &Path, budget_file: Option<&str>, plugin_folders: &[String], quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("budget");
    let path = budget_file.filter(|b| !b.is_empty()).map_or_else(|| default_budget(root), PathBuf::from);
    let budget =
        repo_lib::read_json(&path).map_err(|e| QErr::failed(format!("{}: {}", qlib::fs::as_posix(&path), e.msg)))?;
    let plugins: Vec<(String, PathBuf)> = if plugin_folders.is_empty() {
        repo_lib::plugin_dirs(root)
    } else {
        let abs = plugin_folders.iter().map(|p| qlib::fs::abspath(Path::new(p)));
        abs.map(|p| (repo_lib::base_name(&p), p)).collect()
    };
    let lim = Limits::read(&budget, &mut rep)?;
    let pat = Patterns::new()?;
    let mut totals = Vec::new();
    for (plugin, folder) in &plugins {
        totals.push(Check { rep: &mut rep, lim: &lim, pat: &pat }.plugin(&budget, plugin, folder)?);
    }
    let sum = |f: fn(&Total) -> u64| totals.iter().map(f).sum::<u64>();
    let (all_desc, all_rule, all_manual) = (sum(|t| t.desc), sum(|t| t.rules), sum(|t| t.manual));
    let max_desc = limit(&budget, "always_on_all", "max_description_chars")?;
    let max_rule = limit(&budget, "always_on_all", "max_rule_chars")?;
    if all_desc > max_desc {
        rep.error(format!("all plugins: descriptions {all_desc} characters > max {max_desc}"));
    }
    if all_rule > max_rule {
        rep.error(format!("all plugins: always-loaded rules {all_rule} characters > max {max_rule}"));
    }
    let skills: usize = plugins.iter().map(|(_, f)| repo_lib::skill_dirs(f).len()).sum();
    let size = |key: &str| budget.get("size").and_then(|s| s.get(key)).and_then(Value::as_u64);
    if let Some(max) = size("max_plugins").filter(|m| plugins.len() as u64 > *m) {
        rep.error(format!("all plugins: {} plugins > max {max}; merge or drop one before adding one", plugins.len()));
    }
    if let Some(max) = size("max_skills").filter(|m| skills as u64 > *m) {
        rep.error(format!("all plugins: {skills} skills > max {max}; a new skill must replace or merge one"));
    }
    let detail: Vec<String> = totals.iter().map(|t| format!("{} {}+{}", t.plugin, t.desc, t.rules)).collect();
    let detail = if detail.is_empty() { "no plugin".to_owned() } else { detail.join(", ") };
    let summary = format!(
        "always on: {all_desc} description + {all_rule} rule characters ({detail}); manual skills, not counted: \
         {all_manual} characters; {} plugin(s), {skills} skill(s)",
        plugins.len()
    );
    Ok(rep.finish(quiet, &summary))
}

/// `qdev budget-check [--root <repo>] [--budget <file>] [--plugin <plugin folder> ...] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.value("budget"), a.values("plugin"), a.flag("quiet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_of_contents() -> Result<(), QErr> {
        let pat = Patterns::new()?;
        assert!(pat.has_toc("# x\n\n## Mục lục\n"));
        assert!(pat.has_toc("[a](#a) [b](#b) [c](#c)"));
        assert!(!pat.has_toc("[a](#a) [b](#b)\n## Contents of the box\n"));
        assert!(!pat.has_toc(&format!("{}## Contents\n", "x\n".repeat(60))));
        Ok(())
    }
}
