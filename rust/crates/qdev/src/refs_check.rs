//! Port of tools/refs_check.py @03ec61a5b666: the files and commands a SKILL.md names exist.
//!
//! Read in every plugins/<name>/skills/<skill>/SKILL.md: inline code, fenced code lines, Markdown link targets and the
//! Bash(...) entries of allowed-tools. Checked:
//! - path: a path whose first folder exists in the skill or the plugin folder, a link target, or a path after a
//!   placeholder (<skill dir>, ${CLAUDE_PLUGIN_ROOT}, …) names an existing file or folder. A path under an install
//!   folder (.qkb/engine/, …) is looked up in the plugin folder it is copied from. A path of
//!   another skill of the plugin counts when that skill is named on the same line. Other paths are project files.
//! - q command (new in Rust): "q <group> <command>" is in a command table of rust/crates/*/src/lib.rs of the checked
//!   tree; without such tables it is not checked.

use crate::repo_lib::{self, Report};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::re::{Re, StaticRe};
use qlib::{re_static, text};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Install folder in a project -> (plugin it comes from, folder of that plugin it is copied from). 4.0 copies no script
/// and no hook: a path under the last three is an old one.
const INSTALLED: [(&str, &str, &str); 5] = [
    (".qkb/engine/references/", "q-kb", "engine/references/"),
    (".qkb/engine/templates/", "q-kb", "templates/"),
    (".qkb/engine/", "q-kb", "engine/"),
    (".workflow/scripts/", "q-flow", "scripts/"),
    (".workflow/hooks/", "q-flow", "hooks/"),
];
const PLACEHOLDERS: [(&str, &str); 6] = [
    ("\"<skill dir>\"", "@SKILL"),
    ("<skill dir>", "@SKILL"),
    ("<this skill's base directory>", "@SKILL"),
    ("${CLAUDE_PLUGIN_ROOT}", "@PLUGIN"),
    ("$CLAUDE_PLUGIN_ROOT", "@PLUGIN"),
    ("<plugin>", "@PLUGIN"),
];
const EXTS: [&str; 12] =
    [".py", ".md", ".json", ".sh", ".txt", ".yaml", ".yml", ".csv", ".html", ".svg", ".css", ".js"];
/// Words `q` answers itself, without a crate.
const Q_BUILT_IN: [&str; 2] = ["help", "version"];

re_static!(WORD, r"^[a-z][a-z0-9_-]*$");
re_static!(INLINE, r"(`+)(.+?)\1");
re_static!(LINK, r"\]\(([^)\s]+)\)");
re_static!(BASH, r"Bash\(([^)]*)\)");
re_static!(FENCE, r"^\s*(```+|~~~+)");
re_static!(TABLE_ROW, r#"^\s*\("([a-z][a-z0-9 -]*)", [A-Za-z_][\w:]*\),"#);

const SPEC: Spec = Spec::new(
    "qdev refs-check",
    &[
        Opt::value("root").help("repository (default: the one around the current folder)"),
        Opt::flag("quiet").short('q'),
    ],
    &[],
);

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(Clone::clone)
}

fn normalise(text: &str) -> String {
    PLACEHOLDERS.iter().fold(text.to_owned(), |t, (old, new)| t.replace(old, new))
}

fn tokens(text: &str) -> Vec<&str> {
    text.split(|c: char| text::is_space(c) || "\"'=,;|".contains(c))
        .map(|raw| raw.trim_start_matches(['(', '[', '`']).trim_end_matches([')', ']', '`', '.', ':', ',', ';']))
        .filter(|t| !t.is_empty())
        .collect()
}

fn is_path(tok: &str) -> bool {
    let plain = tok.replace("@SKILL", "").replace("@PLUGIN", "");
    if ["http:", "https:", "#", "-"].iter().any(|p| tok.starts_with(p))
        || plain.contains(['<', '>', '*', '{', '}', '$', '|'])
        || plain.contains("YYYY")
    {
        return false;
    }
    let low = tok.to_lowercase();
    tok.contains('/') || EXTS.iter().any(|e| low.ends_with(e))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Code,
    Link,
    Tool,
}

impl Place {
    fn word(self) -> &'static str {
        match self {
            Place::Code => "reference",
            Place::Link => "link",
            Place::Tool => "tool",
        }
    }
}

/// `(line number, text, kind)` of every place a reference can sit.
fn spans(source: &str) -> Result<Vec<(usize, String, Place)>, QErr> {
    let (bash, fence_line, inline, link) = (re(&BASH)?, re(&FENCE)?, re(&INLINE)?, re(&LINK)?);
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    let mut in_front = source.split('\n').next().is_some_and(|l| text::strip(l) == "---");
    for (i, line) in source.split('\n').enumerate() {
        let no = i + 1;
        if in_front {
            if no > 1 && text::strip(line) == "---" {
                in_front = false;
                continue;
            }
            out.extend(bash.find_iter(line).iter().map(|m| (no, m.group_str(1).to_owned(), Place::Tool)));
            continue;
        }
        if let Some(m) = fence_line.match_start(line) {
            let mark = m.group_str(1).chars().next();
            fence = if fence == mark { None } else { fence.or(mark) };
            continue;
        }
        if fence.is_some() {
            out.push((no, line.to_owned(), Place::Code));
            continue;
        }
        out.extend(inline.find_iter(line).iter().map(|m| (no, m.group_str(2).to_owned(), Place::Code)));
        let plain = inline.sub("", line, 0)?;
        out.extend(link.find_iter(&plain).iter().map(|m| (no, m.group_str(1).to_owned(), Place::Link)));
    }
    Ok(out)
}

/// `os.path.normpath(os.path.join(base, *parts))`.
fn joined(base: &Path, parts: &[&str]) -> PathBuf {
    let full = parts.iter().fold(base.to_path_buf(), |p, x| p.join(x));
    PathBuf::from(qlib::fs::normpath(&full.to_string_lossy()))
}

struct Plugins<'a> {
    root: &'a Path,
    folders: Vec<(String, PathBuf)>,
    /// Command words of `q`; empty = the tree has no command table.
    commands: BTreeSet<String>,
}

impl Plugins<'_> {
    fn label(&self, path: &Path) -> String {
        qlib::fs::relpath(path, self.root)
            .map(|r| qlib::fs::as_posix(Path::new(&r)))
            .unwrap_or_else(|_| qlib::fs::as_posix(path))
    }

    /// The file a reference names; `None` when it is a project path left alone.
    fn resolve(&self, tok: &str, skill: &Path, plugin: &Path, link: bool) -> Option<PathBuf> {
        let tok = tok.split('#').next().filter(|t| !t.is_empty())?;
        if let Some(rest) = tok.strip_prefix("@SKILL/") {
            return Some(joined(skill, &[rest]));
        }
        if let Some(rest) = tok.strip_prefix("@PLUGIN/") {
            return Some(joined(plugin, &[rest]));
        }
        for (prefix, owner, source) in INSTALLED {
            if let Some(rest) = tok.strip_prefix(prefix) {
                let (_, base) = self.folders.iter().find(|(n, _)| n == owner)?;
                return Some(joined(base, &[source, rest]));
            }
        }
        if link {
            return Some(joined(skill, &[tok]));
        }
        if tok.starts_with(['.', '/']) {
            return None;
        }
        let (first, _) = tok.split_once('/')?;
        // `bin/` is built at run time and never in git: it is there only when Q Kit runs from this clone
        let in_plugin = first != "bin" && plugin.join(first).is_dir();
        if skill.join(first).is_dir() {
            let path = joined(skill, &[tok]);
            if path.exists() || !in_plugin {
                return Some(path);
            }
        }
        in_plugin.then(|| joined(plugin, &[tok]))
    }

    /// `Some(words)` when "q <words>" is no command of the tables; `next` = the tokens after `q`.
    fn unknown_q_command(&self, next: &[&str], word: &Re) -> Option<String> {
        let words: Vec<&str> =
            next.iter().map(|t| t.strip_suffix(":*").unwrap_or(t)).take_while(|t| word.is_match(t)).take(3).collect();
        let first = *words.first()?;
        if self.commands.is_empty() || Q_BUILT_IN.contains(&first) {
            return None;
        }
        if (1..=words.len()).any(|n| words.get(..n).is_some_and(|w| self.commands.contains(&w.join(" ")))) {
            return None;
        }
        // a group named alone ("the `q write` checks") is no command line
        let group = self.commands.iter().any(|c| c.split(' ').next() == Some(first));
        if group && words.len() == 1 {
            return None;
        }
        Some(words.get(..if group { 2 } else { 1 }).unwrap_or(&words).join(" "))
    }
}

/// The command words of the `TABLE` of every shipped crate of the tree (`qdev` is not `q`).
fn q_commands(root: &Path) -> Result<BTreeSet<String>, QErr> {
    let row = re(&TABLE_ROW)?;
    let crates = root.join("rust").join("crates");
    let mut out = BTreeSet::new();
    for name in repo_lib::list_dir(&crates).iter().filter(|n| *n != "qdev") {
        let Ok(source) = repo_lib::read_text(&crates.join(name).join("src").join("lib.rs")) else { continue };
        out.extend(text::splitlines(&source, false).iter().filter_map(|l| Some(row.match_start(l)?.group_str(1).to_owned())));
    }
    Ok(out)
}

/// A skill-relative path of another skill of the plugin, named on the same line ("/flow-card" or "`flow-card`"):
/// the path in that skill, when it exists there.
fn other_skill(tok: &str, line: &str, others: &[(String, PathBuf)]) -> Result<Option<PathBuf>, QErr> {
    for (name, folder) in others {
        if Re::new(&format!(r"(/|`){}\b", qlib::re::escape(name)), 0)?.is_match(line) {
            let path = joined(folder, &[tok]);
            if path.exists() {
                return Ok(Some(path));
            }
        }
    }
    Ok(None)
}

/// Check one SKILL.md; the number of references looked up.
fn check_skill(rep: &mut Report, plugins: &Plugins<'_>, plugin: &Path, name: &str, skill: &Path) -> Result<usize, QErr> {
    let word_form = re(&WORD)?;
    let path = skill.join("SKILL.md");
    let label = plugins.label(&path);
    let source = repo_lib::read_text(&path)?;
    let lines: Vec<&str> = source.split('\n').collect();
    let others: Vec<(String, PathBuf)> = repo_lib::skill_dirs(plugin).into_iter().filter(|(n, _)| n != name).collect();
    let mut count = 0;
    for (no, span, kind) in spans(&source)? {
        let link = kind == Place::Link;
        if link && (["http:", "https:", "mailto:", "#"].iter().any(|p| span.starts_with(p)) || span.contains('<')) {
            continue;
        }
        let clean = if link { span } else { normalise(&span) };
        let toks = if link { vec![clean.as_str()] } else { tokens(&clean) };
        for (i, tok) in toks.iter().enumerate() {
            let rest = toks.get(i + 1..).unwrap_or_default();
            // "q" at the start of a command: first word, or after "&&" / a prompt sign
            let starts = i.checked_sub(1).and_then(|p| toks.get(p)).is_none_or(|p| ["&&", "$"].contains(p));
            if !link && *tok == "q" && starts && !plugins.commands.is_empty() {
                count += usize::from(rest.first().is_some_and(|t| word_form.is_match(t)));
                if let Some(words) = plugins.unknown_q_command(rest, word_form) {
                    rep.error(format!(
                        "{label}:{no}: command q {words}: q has no such command; use one of the command tables \
                         (rust/crates/*/src/lib.rs) or fix SKILL.md"
                    ));
                }
                continue;
            }
            if !link && !is_path(tok) {
                continue;
            }
            let Some(mut target) = plugins.resolve(tok, skill, plugin, link) else { continue };
            count += 1;
            if !target.exists() {
                let line = no.checked_sub(1).and_then(|n| lines.get(n)).copied().unwrap_or_default();
                if let Some(p) = other_skill(tok, line, &others)? {
                    target = p;
                }
            }
            if !target.exists() {
                rep.error(format!(
                    "{label}:{no}: {} names {tok}, which does not exist ({}); fix the path in SKILL.md or restore the file",
                    kind.word(),
                    plugins.label(&target)
                ));
            }
        }
    }
    Ok(count)
}

/// A skill with so many files in `references/` says in a table of SKILL.md when each one is opened.
const TABLE_FROM: usize = 3;

/// Is `name` in the text, and not only as the end of a longer name (`vi.md` in `style-guide-vi.md`)?
fn names_file(text: &str, name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
    text.match_indices(name).any(|(at, _)| !text.get(..at).unwrap_or_default().ends_with(part))
}

/// The files and folders of `references/` that no table row of SKILL.md names. Licence texts need no row.
fn without_row(skill: &Path) -> Result<Vec<String>, QErr> {
    let folder = skill.join("references");
    let mut names: Vec<String> = repo_lib::list_dir(&folder);
    names.retain(|n| !["LICENSE", "NOTICE", ".", "__"].iter().any(|p| n.starts_with(p)));
    if names.len() < TABLE_FROM {
        return Ok(Vec::new());
    }
    let source = repo_lib::read_text(&skill.join("SKILL.md"))?;
    let rows: Vec<&str> = source.lines().map(str::trim).filter(|l| l.starts_with('|')).collect();
    let rows = rows.join("\n");
    let shown = |n: String| if folder.join(&n).is_dir() { format!("{n}/") } else { n };
    Ok(names.into_iter().map(shown).filter(|n| !names_file(&rows, n)).collect())
}

fn run(root: &Path, quiet: bool) -> Result<i32, QErr> {
    let mut rep = Report::new("refs");
    let folders = repo_lib::plugin_dirs(root);
    let plugins = Plugins { root, folders: folders.clone(), commands: q_commands(root)? };
    let (mut skills, mut refs) = (0, 0);
    for (_, plugin) in &folders {
        for (name, skill) in repo_lib::skill_dirs(plugin) {
            skills += 1;
            refs += check_skill(&mut rep, &plugins, plugin, &name, &skill)?;
            for file in without_row(&skill)? {
                rep.error(format!(
                    "{}: no table row says when to open references/{file} (docs/maintainers/STANDARDS.md, \"Reference files\")",
                    plugins.label(&skill.join("SKILL.md"))
                ));
            }
        }
    }
    Ok(rep.finish(quiet, &format!("{refs} reference(s) in {skills} SKILL.md")))
}

/// `qdev refs-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.flag("quiet"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&[&WORD, &INLINE, &LINK, &BASH, &FENCE, &TABLE_ROW]).is_empty());
    }

    #[test]
    fn tokens_and_paths() {
        assert_eq!(tokens("(`a/b.md`), x=\"c d\"."), vec!["a/b.md", "x", "c", "d"]);
        assert_eq!(tokens(".workflow/x."), vec![".workflow/x"]);
        for yes in ["a/b", "X.MD", "@SKILL/a.sh"] {
            assert!(is_path(yes), "{yes}");
        }
        for no in ["a", "--root", "docs/<card>/x.md", "a/*.md", "YYYY/x", "https://example.invalid/a"] {
            assert!(!is_path(no), "{no}");
        }
    }

    #[test]
    fn every_reference_file_has_a_row() {
        let skill = qlib::fs::temp_dir("refs-rows-").unwrap();
        std::fs::create_dir_all(skill.join("references/guides")).unwrap();
        for file in ["vi.md", "guide-vi.md", "LICENSE.txt"] {
            std::fs::write(skill.join("references").join(file), "x").unwrap();
        }
        let missing = |body: &str| {
            std::fs::write(skill.join("SKILL.md"), body).unwrap();
            without_row(&skill).unwrap()
        };
        assert_eq!(missing("Read `references/vi.md`.\n| When | Read |\n| a | `guide-vi.md` |\n"), ["guides/", "vi.md"]);
        assert!(missing("| a | [x](references/guide-vi.md), `vi.md` |\n  | b | `references/guides/` |\n").is_empty());
        std::fs::remove_file(skill.join("references/vi.md")).unwrap();
        assert!(missing("no table").is_empty(), "two are few enough to name in the text");
        std::fs::remove_dir_all(&skill).unwrap();
    }

    #[test]
    fn places() {
        let got = spans("---\nallowed-tools: Bash(a b), Bash(c)\n---\nx `i` [t](l.md) `[t](no.md)`\n```\nf\n```\n").expect("ok");
        let want = [(2, "a b", Place::Tool), (2, "c", Place::Tool), (4, "i", Place::Code), (4, "[t](no.md)", Place::Code), (4, "l.md", Place::Link), (6, "f", Place::Code)];
        assert_eq!(got, want.map(|(n, t, k)| (n, t.to_owned(), k)));
    }
}
