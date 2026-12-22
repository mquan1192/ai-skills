//! `q video` group (RS-04 frame). RS-15 adds the helpers the check commands of `video`, `research` and `motion` share
//! (`pub(crate)`; `lib.rs` is not edited, so the shared code lives here).
pub mod cut_commands;
pub mod cutlist_check;
pub mod render_plan;
pub mod srt_check;
pub mod storyboard_check;

use qlib::{out, pyjson};
use qlib::pyjson::{Opts, Value};
use qlib::{obj, text};
use std::io::ErrorKind;
use std::path::Path;

/// Python exception class name of an `open()` failure (`exc.__class__.__name__`).
pub(crate) fn exc_name(e: &std::io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::NotFound => "FileNotFoundError",
        ErrorKind::PermissionDenied => "PermissionError",
        ErrorKind::IsADirectory => "IsADirectoryError",
        ErrorKind::NotADirectory => "NotADirectoryError",
        ErrorKind::AlreadyExists => "FileExistsError",
        _ => "OSError",
    }
}

/// `exc.strerror` of an `OSError`.
pub(crate) fn os_strerror(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => "No such file or directory".to_owned(),
        ErrorKind::PermissionDenied => "Permission denied".to_owned(),
        ErrorKind::IsADirectory => "Is a directory".to_owned(),
        ErrorKind::NotADirectory => "Not a directory".to_owned(),
        ErrorKind::AlreadyExists => "File exists".to_owned(),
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

/// `open(path, "r", encoding="utf-8-sig").read()`: strict UTF-8, BOM dropped, universal newlines. `Err` = the
/// Python exception class name (`FileNotFoundError`, `UnicodeDecodeError`, …) the scripts print.
pub(crate) fn read_utf8_sig(path: &str) -> Result<String, &'static str> {
    let b = std::fs::read(path).map_err(|e| exc_name(&e))?;
    let s = String::from_utf8(b).map_err(|_| "UnicodeDecodeError")?;
    let s = s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s);
    Ok(qlib::fs::universal_newlines(&s))
}

/// `seq[:n]` with Python's rules for a negative or zero `n`.
pub(crate) fn py_prefix<T>(v: &[T], n: i64) -> &[T] {
    let len = i64::try_from(v.len()).unwrap_or(i64::MAX);
    let end = if n >= 0 { n.min(len) } else { (len + n).max(0) };
    v.get(..usize::try_from(end).unwrap_or(0)).unwrap_or(v)
}

/// The output takes `-movflags +faststart` (the index at the start, so a web player starts at once).
pub(crate) fn is_mp4(name: &str) -> bool {
    let low = name.to_lowercase();
    [".mp4", ".m4v", ".mov"].iter().any(|e| low.ends_with(e))
}

/// `os.path.dirname` of an absolute path.
pub(crate) fn dirname(p: &str) -> String {
    Path::new(p).parent().map_or_else(|| p.to_owned(), |d| d.to_string_lossy().into_owned())
}

/// `os.path.join(a, b)` (native separator; an absolute `b` wins).
pub(crate) fn join(a: &str, b: &str) -> String {
    Path::new(a).join(b).to_string_lossy().into_owned()
}

/// `subprocess.list2cmdline` (Windows quoting rules).
pub(crate) fn list2cmdline(argv: &[String]) -> String {
    let mut result = String::new();
    for (k, arg) in argv.iter().enumerate() {
        if k > 0 {
            result.push(' ');
        }
        let needquote = arg.contains(' ') || arg.contains('\t') || arg.is_empty();
        if needquote {
            result.push('"');
        }
        let mut bs = 0usize;
        for c in arg.chars() {
            if c == '\\' {
                bs += 1;
            } else if c == '"' {
                result.push_str(&"\\".repeat(bs * 2));
                bs = 0;
                result.push_str("\\\"");
            } else {
                result.push_str(&"\\".repeat(bs));
                bs = 0;
                result.push(c);
            }
        }
        result.push_str(&"\\".repeat(bs));
        if needquote {
            result.push_str(&"\\".repeat(bs));
            result.push('"');
        }
    }
    result
}

/// `list2cmdline` for a line a person pastes into cmd or PowerShell: a word with a character one of these shells
/// treats as syntax (`&` splits the line, `,` and `(` make PowerShell build a list) gets quotes as well.
fn paste_line(argv: &[String]) -> String {
    let special = |a: &str| a.contains([',', ';', '(', ')', '&', '|', '<', '>', '^', '\'', '`', '$', '@', '{', '}']);
    argv.iter()
        .map(|a| {
            let word = list2cmdline(std::slice::from_ref(a));
            if special(a) && !word.starts_with('"') {
                // a backslash before the closing quote would escape it
                let tail = word.len() - word.trim_end_matches('\\').len();
                format!("\"{word}{}\"", "\\".repeat(tail))
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A command as one line to copy: `paste_line` on Windows, POSIX single quotes elsewhere. `extra` = the punctuation
/// that is safe without quotes besides letters and digits.
pub(crate) fn quote(argv: &[String], extra: &str) -> String {
    if cfg!(windows) {
        return paste_line(argv);
    }
    let safe = |c: char| c.is_alphanumeric() || extra.contains(c);
    argv.iter()
        .map(|a| {
            if !a.is_empty() && a.chars().all(safe) { a.clone() } else { format!("'{}'", a.replace('\'', "'\\''")) }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One finding of `srt_check`, `cutlist_check`, `storyboard_check`: `FAIL|CHECK <code> line <n>: <message>`.
pub(crate) struct Finding {
    pub level: &'static str,
    pub code: &'static str,
    pub line: usize,
    pub msg: String,
}

impl Finding {
    pub(crate) fn new(level: &'static str, code: &'static str, line: usize, msg: String) -> Self {
        Self { level, code, line, msg }
    }
    pub(crate) fn text(&self) -> String {
        format!("{} {} line {}: {}", self.level, self.code, self.line, self.msg)
    }
}

/// Writes an `--out` report. A file that is already there is kept unless `force` is set: `None` then, and the caller says
/// so with [`kept`].
pub(crate) fn save_report(path: &str, body: &str, force: bool) -> std::io::Result<Option<()>> {
    if force {
        return std::fs::write(path, body).map(Some);
    }
    match std::fs::File::create_new(path) {
        Ok(mut f) => std::io::Write::write_all(&mut f, body.as_bytes()).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(None),
        Err(e) => Err(e),
    }
}

/// The words for a report that was not written.
pub(crate) fn kept(path: &str) -> String {
    format!("{path} already exists and was not changed; choose another --out, or add --force to overwrite it")
}

/// How `emit` prints (the three scripts differ only in these fields).
pub(crate) struct Emit<'a> {
    /// `srt_check`, …
    pub tool: &'a str,
    pub summary: String,
    /// The head line counts CHECK findings (`srt_check`, `storyboard_check`).
    pub with_check: bool,
    pub out_file: Option<&'a str>,
    /// `--force`: the report may replace a file.
    pub force: bool,
    pub json: bool,
    pub limit: i64,
    /// The text after `full list: ` when lines were cut.
    pub full_list: String,
}

/// The shared `emit()` of the three scripts: sort, head line, `--out` report, screen lines or JSON.
pub(crate) fn emit(e: &Emit<'_>, mut findings: Vec<Finding>) -> i32 {
    findings.sort_by_key(|f| (f.level != "FAIL", f.line));
    let fails = findings.iter().filter(|f| f.level == "FAIL").count();
    let verdict = if fails > 0 { "FAIL" } else { "OK" };
    let head = if e.with_check {
        format!("{}: {verdict} ({fails} FAIL, {} CHECK; {})", e.tool, findings.len() - fails, e.summary)
    } else {
        format!("{}: {verdict} ({fails} FAIL; {})", e.tool, e.summary)
    };
    let lines: Vec<String> = findings.iter().map(Finding::text).collect();
    if let Some(path) = e.out_file {
        let mut body = std::iter::once(head.clone()).chain(lines.iter().cloned()).collect::<Vec<_>>().join("\n");
        body.push('\n');
        match save_report(path, &body, e.force) {
            Ok(Some(())) => {}
            Ok(None) => {
                out::line(&format!("{}: {}", e.tool, kept(path)));
                return 2;
            }
            Err(err) => {
                out::line(&format!(
                    "{}: cannot write --out ({}); give a file in a folder that exists",
                    e.tool,
                    os_strerror(&err)
                ));
                return 2;
            }
        }
    }
    let shown = py_prefix(&lines, e.limit);
    if e.json {
        let items: Vec<Value> = py_prefix(&findings, e.limit)
            .iter()
            .map(|f| obj! {"level" => f.level, "code" => f.code, "line" => f.line, "message" => f.msg.as_str()})
            .collect();
        let v = obj! {
            "result" => verdict,
            "summary" => e.summary.as_str(),
            "findings" => Value::Array(items),
            "total" => lines.len(),
            "truncated" => shown.len() < lines.len()
        };
        out::line(&pyjson::dumps(&v, Opts::utf8()));
    } else {
        out::line(&std::iter::once(head).chain(shown.iter().cloned()).collect::<Vec<_>>().join("\n"));
        if shown.len() < lines.len() {
            out::line(&format!("... {} more; full list: {}", lines.len() - shown.len(), e.full_list));
        }
    }
    i32::from(fails > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_follows_python_slices() {
        let v = [1, 2, 3, 4];
        assert_eq!(py_prefix(&v, 2), &[1, 2]);
        assert_eq!(py_prefix(&v, 0), &[] as &[i32]);
        assert_eq!(py_prefix(&v, -1), &[1, 2, 3]);
        assert_eq!(py_prefix(&v, 99), &v);
    }

    #[test]
    fn pasted_words_with_shell_syntax_are_quoted() {
        let line = |s: &str| paste_line(&[s.to_owned()]);
        assert_eq!(line("scale=1:2,fps=30"), "\"scale=1:2,fps=30\"");
        assert_eq!(line("file:///x?t=0&frame=1"), "\"file:///x?t=0&frame=1\"");
        assert_eq!(line("a b,c"), "\"a b,c\"");
        assert_eq!(line("a,b\\"), "\"a,b\\\\\"");
        assert_eq!(line("f_%06d.png"), "f_%06d.png");
    }

    #[test]
    fn list2cmdline_quotes_like_python() {
        let a = |s: &str| s.to_owned();
        assert_eq!(list2cmdline(&[a("ffmpeg"), a("-i"), a("a b.mp4")]), "ffmpeg -i \"a b.mp4\"");
        assert_eq!(list2cmdline(&[a("x\\"), a("y z\\")]), "x\\ \"y z\\\\\"");
        assert_eq!(list2cmdline(&[a("a\"b"), a("")]), "a\\\"b \"\"");
    }
}
