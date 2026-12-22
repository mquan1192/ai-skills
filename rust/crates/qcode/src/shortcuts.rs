//! Port of plugins/q-code/skills/change/scripts/shortcuts.py @7c0ca07aebba (RS-12).
//!
//! Lists `shortcut:` comments and fails when one has no real reason. Read-only unless `--full FILE`.
//! Also holds what `log_tags` shares with it (walk, report, messages): the two scripts had the same copies.

use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::StaticRe;
use qlib::{fs, glob, out, re_static, text};
use std::collections::HashSet;
use std::io::{ErrorKind, Write as _};
use std::path::Path;

const OUTPUT_CAP: usize = 30000;
const MAX_LINES: usize = 40;
const MAX_BYTES: usize = 4000;
const MAX_FILE: u64 = 2 * 1024 * 1024;
const MIN_REASON: usize = 8;
const SKIP_DIRS: [&str; 10] =
    [".git", "node_modules", "__pycache__", ".venv", "venv", "dist", "build", "target", ".mypy_cache", ".pytest_cache"];

re_static!(MARK, r"(?<![A-Za-z0-9_])shortcut:", qlib::re::flags::I);
re_static!(NEEDS_QUOTE, r#"[\s"'*?<>|&;()]"#);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&MARK, &NEEDS_QUOTE]
}

const SPEC: Spec = Spec::new(
    "q code shortcuts",
    &[
        Opt::append("exclude"),
        Opt::flag("json"),
        Opt::value("full"),
        Opt::value("ui").choices(&["en", "vi"]),
    ],
    &[Pos::many("PATHS")],
);

// ---- shared with the other q-code modules (TODO(qlib): move) ----

/// `exc.strerror` of an `OSError`.
pub(crate) fn os_strerror(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => "No such file or directory".to_owned(),
        ErrorKind::PermissionDenied => "Permission denied".to_owned(),
        ErrorKind::IsADirectory => "Is a directory".to_owned(),
        ErrorKind::NotADirectory => "Not a directory".to_owned(),
        ErrorKind::AlreadyExists => "File exists".to_owned(),
        // ERROR_INVALID_NAME is EINVAL in Python.
        _ if cfg!(windows) && e.raw_os_error() == Some(123) => "Invalid argument".to_owned(),
        _ => e.to_string(),
    }
}

/// `str(exc)` of an `OSError` raised by `open(path)`: `[Errno 2] No such file or directory: 'x'`.
pub(crate) fn os_error_text(e: &std::io::Error, path: &str) -> String {
    let n = match e.kind() {
        ErrorKind::NotFound => 2,
        ErrorKind::PermissionDenied => 13,
        ErrorKind::IsADirectory => 21,
        ErrorKind::NotADirectory => 20,
        ErrorKind::AlreadyExists => 17,
        _ => e.raw_os_error().unwrap_or(5),
    };
    format!("[Errno {n}] {}: {}", os_strerror(e), text::repr(path))
}

/// `template.format(name=value, …)`: one pass, so a value that holds `{…}` stays as it is.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut s = String::new();
    let mut rest = template;
    while let Some(a) = rest.find('{') {
        let (head, tail) = rest.split_at(a);
        s.push_str(head);
        let hit = values.iter().find(|(k, _)| {
            tail.get(1..).and_then(|t| t.strip_prefix(k)).is_some_and(|t| t.starts_with('}'))
        });
        match hit {
            Some((k, v)) => {
                s.push_str(v);
                rest = tail.get(k.len() + 2..).unwrap_or("");
            }
            None => {
                s.push('{');
                rest = tail.get(1..).unwrap_or("");
            }
        }
    }
    s.push_str(rest);
    s
}

/// `s[:n]` in code points.
pub(crate) fn head(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| s.get(..i).unwrap_or(s))
}

/// `open(path, "x", encoding="utf-8", newline="\n").write(text)`.
pub(crate) fn write_new(path: &str, content: &str) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path)?.write_all(content.as_bytes())
}

/// `os.path.relpath(path)` with `/`.
fn rel_path(path: &str) -> String {
    let p = Path::new(path);
    let rel = fs::relpath(p, Path::new(".")).unwrap_or_else(|_| fs::abspath(p).to_string_lossy().into_owned());
    rel.replace('\\', "/")
}

/// Files the scan read and left out.
#[derive(Default)]
pub(crate) struct Stats {
    pub scanned: usize,
    pub skipped: usize,
}

/// The `walk()` of the two scripts: every text file under `paths`, as `(relative path, text)`.
pub(crate) fn walk_texts(paths: &[String], excludes: &[String], stats: &mut Stats, mut each: impl FnMut(&str, &str)) {
    let globs: Vec<String> = excludes
        .iter()
        .map(|g| {
            let g = g.replace('\\', "/");
            g.strip_prefix("./").map(str::to_owned).unwrap_or(g)
        })
        .collect();
    let mut files: Vec<String> = Vec::new();
    for top in paths {
        if Path::new(top).is_dir() {
            fs::walk(Path::new(top), &mut |w| {
                w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
                w.dirs.sort();
                let mut names = w.files.to_vec();
                names.sort();
                files.extend(names.iter().map(|n| w.dir.join(n).to_string_lossy().into_owned()));
            });
        } else {
            files.push(top.clone());
        }
    }
    let mut seen = HashSet::new();
    for path in &files {
        let rel = rel_path(path);
        if seen.contains(&rel) || globs.iter().any(|g| glob::fnmatch(&rel, g)) {
            continue;
        }
        seen.insert(rel.clone());
        let data = match std::fs::metadata(path) {
            Ok(m) if m.len() > MAX_FILE => None,
            Ok(_) => std::fs::read(path).ok(),
            Err(_) => None,
        };
        match data {
            Some(d) if !d.iter().take(8192).any(|&b| b == 0) => {
                stats.scanned += 1;
                each(&rel, &crate::lang_scan::readable(d));
            }
            _ => stats.skipped += 1,
        }
    }
}

/// Command line and messages the two listing scripts have in common.
pub(crate) struct Lister {
    pub tool: &'static str,
    pub vi: bool,
    pub full: Option<String>,
    pub json: bool,
    pub argv: Vec<String>,
}

impl Lister {
    pub(crate) fn new(tool: &'static str, a: &Args, argv: &[String]) -> Lister {
        Lister {
            tool,
            vi: a.value("ui") == Some("vi"),
            full: a.value("full").map(str::to_owned),
            json: a.flag("json"),
            argv: argv.to_vec(),
        }
    }

    pub(crate) fn pick(&self, en: &'static str, vi: &'static str) -> &'static str {
        if self.vi { vi } else { en }
    }

    /// Print an error line (`<tool>: …`) and return exit code 2.
    pub(crate) fn fail(&self, en: &'static str, vi: &'static str, values: &[(&str, &str)]) -> i32 {
        out::err_line(&format!("{}: {}", self.tool, fill(self.pick(en, vi), values)));
        2
    }

    fn exists_error(&self, path: &str) -> i32 {
        self.fail(
            "--full {path} already exists (rule: never overwrite a file); nothing was written. Fix: give a new file name",
            "--full {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. Sửa: đặt tên file mới",
            &[("path", path)],
        )
    }

    /// The path checks before the scan: `Some(2)` = stop.
    pub(crate) fn check_paths(&self, paths: &[String]) -> Option<i32> {
        for path in paths {
            if !Path::new(path).exists() {
                return Some(self.fail(
                    "{path} does not exist (rule: every PATH must exist). Fix: give an existing file or folder",
                    "{path} không tồn tại (quy tắc: mọi PATH phải có thật). Sửa: đưa file hoặc thư mục có thật",
                    &[("path", path)],
                ));
            }
        }
        match &self.full {
            Some(f) if Path::new(f).exists() => Some(self.exists_error(f)),
            _ => None,
        }
    }

    fn rest_command(&self) -> String {
        let quoted: Vec<String> = self
            .argv
            .iter()
            .map(|a| {
                if a.is_empty() || NEEDS_QUOTE.get().is_some_and(|r| r.is_match(a)) {
                    format!("\"{a}\"")
                } else {
                    a.clone()
                }
            })
            .collect();
        format!("q code {c} {} --full {t}_full.txt", quoted.join(" "), c = self.tool.replace('_', "-"), t = self.tool)
    }

    /// `--full`, then `--json` or the capped text. `head_lines[0]` is the summary; `cut` shortens an item line.
    pub(crate) fn emit(
        &self,
        head_lines: Vec<String>,
        item_lines: &[String],
        mut report: Map<String, Value>,
        cut: fn(&str) -> &str,
    ) -> Result<(), i32> {
        if let Some(path) = &self.full {
            let body = if self.json {
                let mut r = report.clone();
                r.insert("truncated".into(), Value::Bool(false));
                r.insert("next".into(), Value::Null);
                pyjson::dumps(&Value::Object(r), Opts::utf8().indent(1)) + "\n"
            } else {
                head_lines.iter().chain(item_lines).map(String::as_str).collect::<Vec<_>>().join("\n") + "\n"
            };
            if let Err(e) = write_new(path, &body) {
                if e.kind() == ErrorKind::AlreadyExists {
                    return Err(self.exists_error(path));
                }
                return Err(self.fail(
                    "cannot write {path}: {why} (rule: --full needs a writable new file). Fix: give a path in an existing folder",
                    "không ghi được {path}: {why} (quy tắc: --full cần một file mới ghi được). Sửa: đưa đường dẫn trong thư mục đã có",
                    &[("path", path), ("why", &os_strerror(&e))],
                ));
            }
        }
        if self.json {
            let next = if self.full.is_some() { Value::Null } else { Value::String(self.rest_command()) };
            out::line(&json_text(&mut report, next));
            return Ok(());
        }
        let mut lines = head_lines;
        let mut size: usize = lines.iter().map(|l| l.len() + 1).sum();
        let reserve = if self.full.is_some() { 2 } else { 1 };
        let mut printed = 0;
        for line in item_lines {
            let line = cut(line);
            let need = line.len() + 1;
            if lines.len() >= MAX_LINES - reserve || size + need > MAX_BYTES - 400 {
                break;
            }
            lines.push(line.to_owned());
            size += need;
            printed += 1;
        }
        let left = (item_lines.len() - printed).to_string();
        if printed < item_lines.len() {
            lines.push(match &self.full {
                Some(f) => fill(
                    self.pick("... {n} more line(s). All of them are in {path}", "... còn {n} dòng. Xem hết trong {path}"),
                    &[("n", &left), ("path", f)],
                ),
                None => fill(
                    self.pick("... {n} more line(s). All of them: {cmd}", "... còn {n} dòng. Xem hết: {cmd}"),
                    &[("n", &left), ("cmd", &self.rest_command())],
                ),
            });
        }
        if let Some(f) = &self.full {
            lines.push(fill(self.pick("full report: {path}", "báo cáo đầy đủ: {path}"), &[("path", f)]));
        }
        out::line(head(&lines.join("\n"), OUTPUT_CAP));
        Ok(())
    }
}

/// Dump the report; drop items from the end until it fits `OUTPUT_CAP`.
fn json_text(report: &mut Map<String, Value>, next: Value) -> String {
    let dump = |r: &Map<String, Value>| pyjson::dumps(&Value::Object(r.clone()), Opts::utf8());
    let items = report.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    report.insert("truncated".into(), Value::Bool(false));
    report.insert("next".into(), Value::Null);
    let full = dump(report);
    if text::len(&full) <= OUTPUT_CAP {
        return full;
    }
    let trial = |n: usize| {
        let mut r = report.clone();
        r.insert("items".into(), Value::Array(items.iter().take(n).cloned().collect()));
        r.insert("truncated".into(), Value::Bool(true));
        r.insert("next".into(), next.clone());
        dump(&r)
    };
    let (mut lo, mut hi) = (0, items.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if text::len(&trial(mid)) <= OUTPUT_CAP {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    trial(lo)
}

// ---- shortcuts ----

/// The reason after `shortcut:` (may be empty), or `None` when the line has no shortcut comment.
fn find_shortcut(line: &str) -> Option<&str> {
    let m = MARK.get()?.search(line)?;
    let prefix = line.get(..m.start())?;
    let start = text::lstrip(prefix);
    let upper = start.to_uppercase();
    let starter = start.starts_with(['*', '\''])
        || upper.starts_with("REM ")
        || upper == "REM"
        || ["#", "//", "/*", "--", ";", "<!--", "%"].iter().any(|t| prefix.contains(t));
    if !starter {
        return None;
    }
    let mut reason = text::strip(line.get(m.end()..)?);
    while let Some(r) = reason.strip_suffix("*/").or_else(|| reason.strip_suffix("-->")) {
        reason = text::rstrip(r);
    }
    Some(reason)
}

/// `q code shortcuts …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let ls = Lister::new("shortcuts", &a, argv);
    let mut paths = a.pos_all("PATHS").to_vec();
    if paths.is_empty() {
        paths.push(".".into());
    }
    if let Some(code) = ls.check_paths(&paths) {
        return Ok(code);
    }
    let mut stats = Stats::default();
    // (path, line, text, has_reason)
    let mut found: Vec<(String, usize, String, bool)> = Vec::new();
    walk_texts(&paths, a.values("exclude"), &mut stats, |rel, body| {
        for (k, line) in body.split('\n').enumerate() {
            if !line.to_lowercase().contains("shortcut:") {
                continue;
            }
            if let Some(reason) = find_shortcut(line) {
                let shown = format!("shortcut: {reason}");
                found.push((rel.to_owned(), k + 1, head(&shown, 120).to_owned(), text::len(reason) >= MIN_REASON));
            }
        }
    });
    let files: HashSet<&str> = found.iter().map(|f| f.0.as_str()).collect();
    let (good, bad): (Vec<_>, Vec<_>) = found.iter().partition(|f| f.3);
    let skipped = if stats.skipped > 0 {
        fill(ls.pick(", {k} skipped", ", bỏ qua {k}"), &[("k", &stats.skipped.to_string())])
    } else {
        String::new()
    };
    let summary = fill(
        ls.pick(
            "shortcuts: {found} found in {files} file(s); {bad} without a reason; {scanned} file(s) scanned{skipped}",
            "shortcuts: tìm thấy {found} trong {files} file; {bad} thiếu lý do; đã quét {scanned} file{skipped}",
        ),
        &[
            ("found", &found.len().to_string()),
            ("files", &files.len().to_string()),
            ("bad", &bad.len().to_string()),
            ("scanned", &stats.scanned.to_string()),
            ("skipped", &skipped),
        ],
    );
    let problem = ls.pick(
        "{path}:{line}: no reason after \"shortcut:\" (rule: every shortcut says what was skipped and why). Fix: say what was skipped and why, e.g. \"shortcut: no retry on timeout; add when the queue exists\"",
        "{path}:{line}: thiếu lý do sau \"shortcut:\" (quy tắc: mỗi lối tắt nêu đã bỏ qua gì và vì sao). Sửa: nêu đã bỏ qua gì và vì sao, ví dụ \"shortcut: no retry on timeout; add when the queue exists\"",
    );
    let item_lines: Vec<String> = bad
        .iter()
        .map(|f| fill(problem, &[("path", &f.0), ("line", &f.1.to_string())]))
        .chain(good.iter().map(|f| format!("{}:{}: {}", f.0, f.1, f.2)))
        .collect();
    let items: Vec<Value> = bad
        .iter()
        .chain(&good)
        .map(|f| qlib::obj! {"path" => f.0.as_str(), "line" => f.1, "text" => f.2.as_str(), "has_reason" => f.3})
        .collect();
    let mut report = Map::new();
    report.insert("summary".into(), Value::from(summary.as_str()));
    report.insert("result".into(), Value::from(if bad.is_empty() { "PASS" } else { "FAIL" }));
    report.insert(
        "counts".into(),
        qlib::obj! {
            "found" => found.len(), "files_with_shortcuts" => files.len(), "without_reason" => bad.len(),
            "scanned" => stats.scanned, "skipped" => stats.skipped
        },
    );
    report.insert("items".into(), Value::Array(items));
    let failed = !bad.is_empty();
    let cut: fn(&str) -> &str = |l| head(l, if l.ends_with('"') { 400 } else { 300 });
    Ok(match ls.emit(vec![summary], &item_lines, report, cut) {
        Ok(()) => i32::from(failed),
        Err(code) => code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn reasons() {
        assert_eq!(find_shortcut("x = 1  # shortcut: no retry yet -->  "), Some("no retry yet"));
        assert_eq!(find_shortcut("  rem SHORTCUT: a */ */"), Some("a"));
        assert_eq!(find_shortcut("s = 'shortcut: x'"), None);
        assert_eq!(find_shortcut("# myshortcut: x"), None);
        assert_eq!(fill("{a}-{b} {c}", &[("a", "{b}"), ("b", "2")]), "{b}-2 {c}");
    }
}
