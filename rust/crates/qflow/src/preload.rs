//! Port of plugins/q-flow/scripts/cardflow/preload.py @442dfc530803 (RS-07).
//!
//! `q flow preload`: how much text the project makes Claude Code load at the start of every turn.
//!
//! Read-only. Measures, in bytes:
//! - `CLAUDE.md`: the project's main rules file (root, else `.claude/CLAUDE.md`);
//! - every `@import` in it: `@path` outside code (``` blocks and `inline code`), relative to the importing file, followed
//!   up to 5 levels deep; a path outside the project (or `~/…`) is listed as "outside, not measured", a missing file as
//!   "missing";
//! - `.claude/rules/**/*.md`: only the files WITHOUT a `paths:` key in their front matter (those load always; a file
//!   with `paths:` loads only after a matching file was read).
//!
//! Limits from the config key "preload" (KB = 1024 bytes): claude_md_warn_kb 26, claude_md_max_kb 30, total_max_kb 40.
//! Line limits per file that always loads (0 or missing = off): claude_md_max_lines (CLAUDE.md), import_max_lines (every
//! @import file), rule_max_lines (every rule without `paths:`). A file above its limit is a FAIL.
//!
//! Output: one line per file (bytes, kind, path), then the totals and one result line `preload: OK | WARN | FAIL`. Exit
//! code 0 for OK and WARN, 1 for FAIL. How Claude Code loads `paths:` rules was checked on one Claude Code version only;
//! check yours with /context.

use crate::core::{self, CFG_REL, Project, out, prop, refuse, s};
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::re::{StaticRe, flags};
use qlib::{fs as qfs, re_static, text};
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

const MAX_DEPTH: usize = 5;
// Python: `(?:^|(?<=\s))@(…)`; the byte before `@` is checked in `imports_of`.
re_static!(IMPORT, r#"@([^\s`'"<>()\[\]]+)"#);
re_static!(FENCE, r"^\s*(```+|~~~+)");
re_static!(SPAN, r"`[^`]*`");
re_static!(FRONT, r"^\ufeff?---\r?\n(.*?)\r?\n---\s*(\r?\n|$)", flags::S); // T-2: `\s*` before it takes a last newline
re_static!(PATHS, r"^paths\s*:", flags::M);

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&IMPORT, &FENCE, &SPAN, &FRONT, &PATHS]
}

/// Text without fenced code blocks and inline code spans (imports there do not count).
fn strip_code(t: &str) -> String {
    let (mut kept, mut fence) = (Vec::new(), None);
    for line in text::splitlines(t, false) {
        if let Some(m) = FENCE.get().and_then(|r| r.match_start(line)) {
            let kind = m.group_str(1).chars().next();
            fence = if fence == kind { None } else { fence.or(kind) };
        } else if fence.is_none() {
            kept.push(SPAN.get().map_or_else(|| line.to_owned(), |r| r.sub_fn(line, 0, |_| String::new())));
        }
    }
    kept.join("\n")
}

/// The `@path` words, each once.
pub fn imports_of(t: &str) -> Vec<String> {
    let t = strip_code(t);
    let mut found: Vec<String> = Vec::new();
    for m in IMPORT.get().map(|r| r.find_iter(&t)).unwrap_or_default() {
        let before = t.get(..m.start()).and_then(|b| b.chars().next_back());
        let name = m.group_str(1).trim_end_matches(['.', ',', ';', ':']);
        if before.is_none_or(text::is_space) && !name.is_empty() && !found.iter().any(|f| f == name) {
            found.push(name.to_owned());
        }
    }
    found
}

/// True when the file starts with a YAML front matter that has a top-level `paths:` key.
pub fn has_paths_key(t: &str) -> bool {
    let front = FRONT.get().and_then(|r| r.match_start(t));
    front.is_some_and(|m| PATHS.get().is_some_and(|r| r.is_match(m.group_str(1))))
}

fn real_key(path: &Path) -> String {
    qfs::normcase(&qfs::realpath(path).to_string_lossy())
}

fn inside(root: &Path, path: &Path) -> bool {
    let (root, real) = (real_key(root), real_key(path));
    real == root || real.starts_with(&format!("{}{MAIN_SEPARATOR}", root.trim_end_matches(['\\', '/'])))
}

fn rel(root: &Path, path: &Path) -> String {
    qfs::relpath(path, root).map_or_else(|_| path.to_string_lossy().into_owned(), |r| r.replace('\\', "/"))
}

/// One measured line; `size` is `None` for a file that does not count.
struct Row {
    size: Option<usize>,
    kind: &'static str,
    path: String,
    lines: usize,
}

impl Row {
    fn note(kind: &'static str, path: String) -> Row {
        Row { size: None, kind, path, lines: 0 }
    }
}

struct Measure<'a> {
    root: &'a Path,
    rows: Vec<Row>,
    seen: Vec<String>,
}

impl Measure<'_> {
    /// Adds the file once; its text, or `None` when it was measured before.
    fn add(&mut self, path: &Path, kind: &'static str) -> Result<Option<String>, QErr> {
        let key = real_key(path);
        if self.seen.contains(&key) {
            return Ok(None);
        }
        self.seen.push(key);
        let data = core::read_bytes(path)?;
        let t = String::from_utf8_lossy(&data).into_owned();
        // the last line counts even without a final newline; an empty file has 0 lines
        let lines = text::splitlines(&t, false).len();
        self.rows.push(Row { size: Some(data.len()), kind, path: rel(self.root, path), lines });
        Ok(Some(t))
    }

    fn visit(&mut self, path: &Path, depth: usize) -> Result<(), QErr> {
        let Some(t) = self.add(path, if depth > 0 { "import" } else { "CLAUDE.md" })? else { return Ok(()) };
        if depth >= MAX_DEPTH {
            return Ok(());
        }
        for name in imports_of(&t) {
            let mut head = name.chars();
            let drive = head.next().is_some_and(|c| c.is_ascii_alphabetic()) && head.next() == Some(':');
            let outside = name.starts_with(['~', '/']) || drive || Path::new(&name).is_absolute();
            let folder = path.parent().unwrap_or(self.root);
            let target = PathBuf::from(qfs::normpath(&folder.join(&name).to_string_lossy()));
            if outside || !inside(self.root, &target) {
                self.rows.push(Row::note("outside, not measured", name));
            } else if !target.is_file() {
                self.rows.push(Row::note("missing", rel(self.root, &target)));
            } else {
                self.visit(&target, depth + 1)?;
            }
        }
        Ok(())
    }

    fn rules(&mut self) -> Result<(), QErr> {
        let rules = self.root.join(".claude").join("rules");
        if !rules.is_dir() || !inside(self.root, &rules) {
            return Ok(());
        }
        // the one file-listing routine; a link below -> REFUSED
        for e in core::path_list_under(&rules, &[])? {
            if !e.rel.to_lowercase().ends_with(".md") {
                continue;
            }
            if has_paths_key(&String::from_utf8_lossy(&core::read_bytes(&e.full)?)) {
                self.rows.push(Row::note("rule with paths:, not counted", rel(self.root, &e.full)));
            } else {
                self.add(&e.full, "rule")?;
            }
        }
        Ok(())
    }
}

/// A line limit; 0, empty or missing = off.
fn line_limit(p: &Project, key: &str) -> Result<usize, QErr> {
    let value = prop(p.get("preload"), key);
    let t = s(value);
    if t.is_empty() {
        return Ok(0);
    }
    let n = if matches!(value, Some(Value::Bool(_))) { None } else { text::py_float(&t) };
    match n.filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0) {
        Some(n) => Ok(n as usize),
        None => refuse(format!("{CFG_REL}: preload.{key} must be a whole number of lines, 0 or more (0 = off).")),
    }
}

/// `q flow preload`
pub fn preload(p: &Project) -> Result<i32, QErr> {
    let hint = p.old_schema_hint();
    if !hint.is_empty() {
        out(hint);
    }
    let mut m = Measure { root: &p.root, rows: Vec::new(), seen: Vec::new() };
    let main = ["CLAUDE.md", ".claude/CLAUDE.md"].iter().map(|c| core::join(&p.root, c)).find(|f| f.is_file());
    if let Some(main) = main {
        m.visit(&main, 0)?;
    }
    m.rules()?;
    let rows = m.rows;
    let kb = |key: &str, default: f64| p.number("preload", key, default).map(|n| n * 1024.0);
    let (warn, max, total_max) =
        (kb("claude_md_warn_kb", 26.0)?, kb("claude_md_max_kb", 30.0)?, kb("total_max_kb", 40.0)?);
    let mut limits = Vec::new();
    for (kind, key) in
        [("CLAUDE.md", "claude_md_max_lines"), ("import", "import_max_lines"), ("rule", "rule_max_lines")]
    {
        limits.push((kind, line_limit(p, key)?));
    }
    for r in &rows {
        let size = r.size.map_or("-".into(), |n| n.to_string());
        out(format!("{size:>8}  {:<30} {}", r.kind, r.path));
    }
    let claude: usize = rows.iter().find(|r| r.kind == "CLAUDE.md").and_then(|r| r.size).unwrap_or(0);
    let total: usize = rows.iter().filter_map(|r| r.size).sum();
    out(format!(
        "CLAUDE.md {claude} bytes (warn {}, max {}) - loaded every turn {total} bytes (max {})",
        warn as u64, max as u64, total_max as u64
    ));
    let mut problems = Vec::new();
    if claude as f64 > max {
        problems.push("CLAUDE.md above claude_md_max_kb".to_owned());
    }
    if total as f64 > total_max {
        problems.push("total above total_max_kb".to_owned());
    }
    let mut over = Vec::new();
    for r in rows.iter().filter(|r| r.size.is_some()) {
        let limit = limits.iter().find(|(kind, _)| *kind == r.kind).map_or(0, |(_, n)| *n);
        if limit > 0 && r.lines > limit {
            out(format!("lines: {} (max {limit})  {}", r.lines, r.path));
            over.push(format!("{} {} > {limit}", r.path, r.lines));
        }
    }
    if !over.is_empty() {
        problems.push(format!("{} file(s) above a line limit: {}", over.len(), over.join(", ")));
    }
    if !problems.is_empty() {
        out(format!(
            "preload: FAIL - {}. Move detail into a skill or reference file, or give a rule a paths: list.",
            problems.join("; ")
        ));
        return Ok(1);
    }
    out(if claude as f64 > warn { "preload: WARN - CLAUDE.md above claude_md_warn_kb." } else { "preload: OK" });
    Ok(0)
}
