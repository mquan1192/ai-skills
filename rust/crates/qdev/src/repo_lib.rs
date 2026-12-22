//! Port of tools/repo_lib.py (RS-16): helpers shared by the maintainer commands.

use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use std::path::{Path, PathBuf};

const SKIP_DIRS: [&str; 2] = ["__pycache__", ".git"];

/// The variables `git rev-parse --local-env-vars` lists, and `GIT_NAMESPACE`. A git hook sets some (`GIT_DIR` in a
/// worktree); a test, or `git init` in a temporary folder, that inherits them writes into the repository of the hook.
pub const GIT_LOCAL_VARS: [&str; 16] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
];

/// For `proc::Opts::env`: `GIT_LOCAL_VARS`, removed.
pub fn no_git_vars() -> Vec<(String, Option<String>)> {
    GIT_LOCAL_VARS.iter().map(|k| ((*k).to_owned(), None)).collect()
}

/// The repository root: `--root` when given, else the nearest folder at or above the current one that holds
/// `.claude-plugin/marketplace.json` (Python: the parent of `tools/`), else the current folder.
pub fn repo_root(arg: Option<&str>) -> PathBuf {
    match arg {
        Some(a) if !a.is_empty() => qlib::fs::abspath(Path::new(a)),
        _ => {
            let here = qlib::fs::abspath(Path::new("."));
            let mut cur = Some(here.as_path());
            while let Some(d) = cur {
                if d.join(".claude-plugin").join("marketplace.json").is_file() {
                    return d.to_path_buf();
                }
                cur = d.parent();
            }
            here
        }
    }
}

/// UTF-8 text without its BOM; line ends are kept as they are.
pub fn read_text(path: &Path) -> Result<String, QErr> {
    let s = qlib::fs::decode(qlib::fs::read_bytes(path)?)?;
    Ok(s.strip_prefix('\u{feff}').map_or_else(|| s.clone(), str::to_owned))
}

pub fn read_json(path: &Path) -> Result<Value, QErr> {
    pyjson::loads(&read_text(path)?)
}

/// Name from `<folder>/.claude-plugin/plugin.json`, else the folder name.
pub fn plugin_name(folder: &Path) -> String {
    let named = read_json(&folder.join(".claude-plugin").join("plugin.json"))
        .ok()
        .and_then(|v| v.get("name").and_then(Value::as_str).map(str::to_owned))
        .filter(|n| !n.is_empty());
    named.unwrap_or_else(|| base_name(&qlib::fs::abspath(folder)))
}

/// `os.path.basename`, lossy.
pub fn base_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Sorted names of the entries of a folder; empty when it cannot be read.
pub fn list_dir(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// `(name, folder)` of every `plugins/<name>/` that holds `.claude-plugin/plugin.json`, sorted by name.
pub fn plugin_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let base = root.join("plugins");
    list_dir(&base)
        .into_iter()
        .map(|n| (n.clone(), base.join(n)))
        .filter(|(_, f)| f.join(".claude-plugin").join("plugin.json").is_file())
        .collect()
}

/// `(skill folder name, folder)` of every `skills/<name>/SKILL.md`, sorted.
pub fn skill_dirs(plugin_folder: &Path) -> Vec<(String, PathBuf)> {
    let base = plugin_folder.join("skills");
    list_dir(&base)
        .into_iter()
        .map(|n| (n.clone(), base.join(n)))
        .filter(|(_, f)| f.join("SKILL.md").is_file())
        .collect()
}

/// Relative paths (`/` separators) of every file under `folder`, sorted; skips `__pycache__`, `.git`, `*.pyc`.
/// As `os.walk`: a link to a folder is not entered, a link to a file is listed.
pub fn walk_files(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    qlib::fs::walk(folder, &mut |w| {
        w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
        let rel = w.dir.strip_prefix(folder).map(qlib::fs::as_posix).unwrap_or_default();
        for name in w.files.iter().filter(|n| !n.ends_with(".pyc")) {
            out.push(if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") });
        }
    });
    out.sort();
    out
}

/// One value of the frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scalar {
    Str(String),
    Bool(bool),
}

/// `(key, value)` in file order, and the body text. `Err` = the message of the Python function.
pub fn split_frontmatter(text: &str) -> Result<(Vec<(String, Scalar)>, String), String> {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.first().is_none_or(|l| l.trim() != "---") {
        return Err("no frontmatter (first line must be ---)".to_owned());
    }
    let Some(end) = (1..lines.len()).find(|&i| lines.get(i).is_some_and(|l| l.trim() == "---")) else {
        return Err("frontmatter has no closing ---".to_owned());
    };
    let key_line = qlib::re::Re::new(r"^([A-Za-z][\w-]*):\s?(.*)$", 0).map_err(|e| e.msg)?;
    let mut data: Vec<(String, Scalar)> = Vec::new();
    for raw in lines.iter().take(end).skip(1) {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if line.starts_with([' ', '\t'])
            && let Some((_, value)) = data.last_mut()
        {
            // an indented block under a key is kept as raw text (a true / false before it becomes text too)
            let old = match value {
                Scalar::Str(s) => s.clone(),
                Scalar::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
            };
            let more = line.trim();
            *value = Scalar::Str(if old.is_empty() { more.to_owned() } else { format!("{old}\n{more}") });
            continue;
        }
        let Some(m) = key_line.match_start(line) else {
            return Err(format!("frontmatter line not understood: {}", line.chars().take(40).collect::<String>()));
        };
        let (key, value) = (m.group_str(1).to_owned(), m.group_str(2).trim().to_owned());
        if data.iter().any(|(k, _)| *k == key) {
            return Err(format!("frontmatter key twice: {key}"));
        }
        data.push((key, parse_scalar(&value)));
    }
    let body = lines.get(end + 1..).unwrap_or_default().join("\n");
    Ok((data, body))
}

fn parse_scalar(value: &str) -> Scalar {
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            let inner = value.get(1..value.len() - 1).unwrap_or_default();
            return Scalar::Str(if quote == '"' {
                inner.replace("\\\"", "\"").replace("\\\\", "\\")
            } else {
                inner.replace("''", "'")
            });
        }
    }
    match value {
        "true" => Scalar::Bool(true),
        "false" => Scalar::Bool(false),
        _ => Scalar::Str(value.to_owned()),
    }
}

/// First version heading of a CHANGELOG.md (`## [1.2.3]` or `## 1.2.3`); `None` when there is none.
pub fn changelog_version(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let head = qlib::re::Re::new(r"^##\s+\[?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\]?", 0).ok()?;
    let text = read_text(path).ok()?;
    text.lines().find_map(|l| head.match_start(l).map(|m| m.group_str(1).to_owned()))
}

/// Is `v` a version `x.y.z` or `x.y.z-pre`, numbers without leading zeros?
pub fn semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let semver = qlib::re::Re::new(
        r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$",
        qlib::re::flags::PY_DOLLAR,
    )
    .ok()?;
    let m = semver.match_start(v)?;
    let n = |i| m.group_str(i).parse().ok();
    Some((n(1)?, n(2)?, n(3)?))
}

/// Collects the ERROR / WARN lines of one check; prints them and a one-line verdict.
#[derive(Debug)]
pub struct Report {
    name: &'static str,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn new(name: &'static str) -> Report {
        Report { name, errors: Vec::new(), warnings: Vec::new() }
    }
    pub fn error(&mut self, text: impl Into<String>) {
        self.errors.push(text.into());
    }
    pub fn warn(&mut self, text: impl Into<String>) {
        self.warnings.push(text.into());
    }
    /// Print the lines and the verdict; the exit code (1 when there is an error).
    pub fn finish(&self, quiet: bool, summary: &str) -> i32 {
        if !quiet {
            for text in &self.errors {
                qlib::out::line(&format!("ERROR {text}"));
            }
            for text in &self.warnings {
                qlib::out::line(&format!("WARN  {text}"));
            }
        }
        let verdict = if self.errors.is_empty() { "OK" } else { "FAIL" };
        let tail = if summary.is_empty() { String::new() } else { format!(" - {summary}") };
        qlib::out::line(&format!(
            "{}: {verdict} ({} error(s), {} warning(s)){tail}",
            self.name,
            self.errors.len(),
            self.warnings.len()
        ));
        i32::from(!self.errors.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter() {
        let (data, body) = split_frontmatter("---\nname: a\n# c\nuser-invocable: false\nmetadata:\n  x: 1\n---\nbody\n").expect("ok");
        assert_eq!(data[0], ("name".to_owned(), Scalar::Str("a".to_owned())));
        assert_eq!(data[1], ("user-invocable".to_owned(), Scalar::Bool(false)));
        assert_eq!(data[2], ("metadata".to_owned(), Scalar::Str("x: 1".to_owned())));
        assert_eq!(body, "body\n");
        assert!(split_frontmatter("x").is_err());
        assert!(split_frontmatter("---\na: 1\n").is_err());
        assert!(split_frontmatter("---\na: 1\na: 2\n---\n").is_err());
    }

    #[test]
    fn semver() {
        assert_eq!(semver_tuple("1.2.3"), Some((1, 2, 3)));
        assert_eq!(semver_tuple("1.2.3-rc.1"), Some((1, 2, 3)));
        assert_eq!(semver_tuple("01.2.3"), None);
        assert_eq!(semver_tuple("1.2"), None);
    }
}
