//! Port of plugins/q-flow/scripts/cardflow/core.py @1107c773301f (RS-07).
//!
//! Shared parts of the card flow: refusals, the project config, the JSON layout of receipts and tickets, text files,
//! the path-list functions, the secret rules and the readable names. Every path, list and threshold comes from
//! `<project root>/.workflow/workflow.config.json` (schema 3; schemas 2 and 1 are still read until the next MAJOR
//! version). Every file listing and every path comparison is done by the `path_list_*` functions of this module; a
//! test scans the crate for any other.
//!
//! Shapes: `prop` returns `None` for a missing key, a JSON `null` and a non-object, as `core.prop(…) is None` did.
//! A refusal is `Err(QErr)`; `cli` prints its line on stdout with exit 1.

use qlib::err::{Kind, QErr};
use qlib::hash;
use qlib::lock::ExclFile;
use qlib::pyjson::{self, Map, Value};
use qlib::re::{self, StaticRe, flags};
use qlib::time::{self, Clock, PyDt};
use qlib::{fs as qfs, out as qout, re_static, text};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `SOLO` only in mode solo (`Project::assert_role`).
pub const ROLES: &[&str] = &["LEAD", "DOCS", "BUILD", "REVIEW", "OPS", "SOLO"];
// Readable names: every value read from a file or an option goes through to_name (old -> new); comparisons use the
// new names; new records are written with the new names; old records are never rewritten.
pub const PHASES: &[&str] = &["BUILD", "TEST-GATE", "REVIEW", "FIX", "VERIFY-FIX", "RELEASE", "RETRO"];
pub const STATES: &[&str] = &["SENT", "ACCEPTED", "DONE", "ON-HOLD", "TAKEN-OVER"];
pub const OPEN_STATES: &[&str] = &["SENT", "ACCEPTED", "ON-HOLD", "TAKEN-OVER"];
pub const VERDICTS: &[&str] = &["PASS", "FAIL", "FIX-VERIFIED"];
pub const CLOSED: &[&str] = &["RELEASED", "CANCELLED"];

/// The kinds of `to_name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    CardState,
    Phase,
    TicketState,
    Verdict,
    Receipt,
}

impl Name {
    fn table(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Name::CardState => {
                &[("CANDIDATE", "IN-REVIEW"), ("FIXES", "FIXING"), ("MERGED", "RELEASED"), ("CLOSED", "CANCELLED")]
            }
            Name::Phase => &[("P1", "BUILD"), ("GATE", "TEST-GATE"), ("FIXES", "FIX"), ("VERIFY", "VERIFY-FIX")],
            Name::TicketState => &[("HOLD", "ON-HOLD"), ("TAKEOVER", "TAKEN-OVER")],
            Name::Verdict => &[("NG", "FAIL"), ("FIXES_VERIFIED", "FIX-VERIFIED"), ("STALE", "OUTDATED")],
            Name::Receipt => &[("STALE", "OUTDATED")],
        }
    }
}

pub const ARROW: &str = "\u{2192}";
pub const DOT: &str = "\u{b7}";
pub const DASH: &str = "\u{2014}";

// T-2: `$` is the plain end. Every subject is one value (a name, a role, a time); Python also took a final newline.
re_static!(CARD_RE, r"^(?:\d{3}-[A-Za-z0-9][A-Za-z0-9-]*|retro-\d{4}-W\d{2})$", flags::I); // NNN-slug or retro-YYYY-Www
re_static!(SUBAGENT_RE, r"^subagent:[A-Za-z0-9][A-Za-z0-9._\-]{0,63}$"); // --agent of an independent review
re_static!(BREAKS, r"[\r\n\t]+");
re_static!(SPACES, r"\s{2,}");
re_static!(AT, r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(?::\d{2})?$");
re_static!(IGNORE_NAME, r"^[A-Za-z0-9._\-]+$");
re_static!(APPROVER, r"^[A-Za-z0-9_.-]{1,40}$");

// Secret patterns (values are never printed: only file + line + rule). Also used to refuse ticket / log text.
macro_rules! keys {
    () => {
        r"(?:password|passwd|pwd|secret|api[_-]?key|access[_-]?key|auth[_-]?token|access[_-]?token|token|client[_-]?secret)"
    };
}
// The place before and after a key. `\b` is wrong here: it takes a Japanese or Vietnamese letter for a part of the word,
// so a key written right after one was missed. These take one character; the rules are only asked "is there a match".
macro_rules! edge {
    () => {
        r"(?:^|[^A-Za-z0-9_])"
    };
}
macro_rules! end {
    () => {
        r"(?:$|[^A-Za-z0-9_])"
    };
}
re_static!(S_PRIVATE, r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----");
re_static!(S_AWS, concat!(edge!(), r"AKIA[0-9A-Z]{16}", end!()));
re_static!(S_ANTHROPIC, concat!(edge!(), r"sk-ant-[A-Za-z0-9_\-]{20,}"));
re_static!(S_API, concat!(edge!(), r"sk-[A-Za-z0-9]{32,}", end!()));
re_static!(S_GITHUB, concat!(edge!(), r"gh[pousr]_[A-Za-z0-9]{30,}", end!()));
re_static!(S_SLACK, concat!(edge!(), r"xox[abposr]-[A-Za-z0-9\-]{10,}"));
re_static!(S_GOOGLE, concat!(edge!(), r"AIza[0-9A-Za-z_\-]{35}", end!()));
re_static!(S_JWT, concat!(edge!(), r"eyJ[A-Za-z0-9_\-]{10,}\.eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}"));
re_static!(S_ASSIGN, concat!("(?i)", edge!(), keys!(), r#"\b["']?\s*[:=]\s*["'][^"'\s]{8,}["']"#));
// unquoted forms (key=value, $env:KEY = value, ;Password=value; connection strings, YAML key: value).
// Not a secret: a value that starts with $ < [ ( @ { % or a quote (variables, <placeholder>, [MASKED], code). Python
// wrote that as a look-ahead; the class of the first character says the same and needs no back-tracking engine.
re_static!(S_ASSIGN_UNQUOTED, concat!("(?i)", edge!(), keys!(), r#"\b\s*[:=]\s*[^\s;,"'$<\[(@{%][^\s;,"']{7,}"#));
re_static!(
    S_SESSION,
    concat!(edge!(), "local", r"_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", end!())
);

// The same in Vietnamese and Japanese: a name of these languages, or what they put between a name and its value. New in
// 4.0. The value is one run of ASCII (Japanese goes on without a space); `named_value` judges it.
re_static!(
    S_NAMED,
    concat!(
        "(?i)",
        edge!(),
        "(?:(?:mật khẩu|mat khau|パスワード|暗証番号)[*`\"']*\\s*(?:[:=：＝]|は|là\\s)|",
        keys!(),
        "[*`\"']*\\s*(?:[：＝]|は|là\\s))[\\s*`\"'「『“]*([!-~]+)"
    )
);
re_static!(NO_VALUE, r"^(?:[<\[({$%@~/\\]|https?:)|\(\)|^\d{1,3}(?:-[A-Za-z]+)+$|^\d{4}-\d\d-\d\d|^[\w.-]+/");

/// The rule id of `S_NAMED`.
const NAMED: &str = "assignment-named";

/// The line gives a value after a Vietnamese or Japanese name: 8 characters or more, with a letter and a digit, and
/// not a placeholder, a call, a path, a date or a rule such as `12-characters-minimum`.
fn named_value(line: &str) -> bool {
    let (Some(named), Some(no)) = (S_NAMED.get(), NO_VALUE.get()) else { return false };
    named.find_iter(line).iter().any(|m| {
        let v = m.group_str(1).trim_end_matches(['.', ',', ';', ')', '`', '*', '"', '\'']);
        v.len() >= 8
            && v.contains(|c: char| c.is_ascii_digit())
            && v.contains(|c: char| c.is_ascii_alphabetic())
            && !no.is_match(v)
    })
}

/// `(rule id, pattern)` in the order in which one line reports them.
pub static SECRET_RULES: &[(&str, &StaticRe)] = &[
    ("private-key", &S_PRIVATE),
    ("aws-key", &S_AWS),
    ("anthropic-key", &S_ANTHROPIC),
    ("api-key", &S_API),
    ("github-token", &S_GITHUB),
    ("slack-token", &S_SLACK),
    ("google-key", &S_GOOGLE),
    ("jwt", &S_JWT),
    ("assignment", &S_ASSIGN),
    ("assignment-unquoted", &S_ASSIGN_UNQUOTED),
    ("session-id", &S_SESSION),
];

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let mut v = vec![&CARD_RE, &SUBAGENT_RE, &BREAKS, &SPACES, &AT, &IGNORE_NAME, &APPROVER];
    v.extend(SECRET_RULES.iter().map(|(_, r)| *r));
    v.extend([&S_NAMED, &NO_VALUE]);
    v
}

pub const CFG_REL: &str = ".workflow/workflow.config.json";
pub const COMMON_REL: &str = ".qkit.json";
/// Name before 3.1.0.
pub const OLD_COMMON_REL: &str = ".ai-skills.json";
pub const CFG_HINT: &str =
    "run the flow installer, or copy config/workflow.config.example.json to .workflow/workflow.config.json";
// Defaults = the example config; used only for keys the project config leaves out. A schema 1 file keeps old defaults.
const DEFAULT_PATHS: &[(&str, &str)] = &[
    ("cards", "docs/cards"),
    ("process_docs", "docs/process"),
    ("roles_docs", "docs/process/roles"),
    ("lead", "lead"),
    ("scripts", ".workflow/scripts"),
    ("process_log", ".workflow/log"),
    ("trash", ".workflow/trash"),
];
const DEFAULT_PATHS1: &[(&str, &str)] = &[
    ("cards", "docs/cards"),
    ("process_docs", "docs/process"),
    ("roles_docs", "docs/process/roles"),
    ("lead", "lead"),
    ("scripts", "scripts/process"),
    ("process_log", "process-log"),
    ("trash", "_trash"),
];
/// Keys of the "team" group (schema 2): read from team.<key> first, then from the top level (schema 1 and 3 files).
const TEAM_KEYS: &[&str] = &[
    "roles",
    "session_map_file",
    "report",
    "sprint",
    "docs",
    "stale",
    "steplog",
    "limits",
    "shared_paths",
    "shared_paths_except",
];
/// zones.ignore default (in-place zones).
pub const DEFAULT_IGNORE: &[&str] = &[".git", "node_modules", "__pycache__", ".pytest_cache"];
/// The schema the installer writes.
pub const SCHEMA: u32 = 3;

// ---------------------------------------------------------------- errors and output

/// `core.refuse(text)`: `return refuse(…)` in any function that returns `Result`.
pub fn refuse<T>(text: impl Into<String>) -> Result<T, QErr> {
    Err(QErr::refused(text))
}

/// `core.fail(text)`.
pub fn fail<T>(text: impl Into<String>) -> Result<T, QErr> {
    Err(QErr::failed(text))
}

/// The one output line of an error (REFUSED / ERROR prefix kept, other errors get "ERROR: ").
pub fn message_of(e: &QErr) -> String {
    match e.kind {
        Kind::Refused | Kind::Failed => e.line(),
        Kind::Usage | Kind::Code(_) if e.msg.starts_with("REFUSED:") || e.msg.starts_with("ERROR:") => e.msg.clone(),
        Kind::Usage | Kind::Code(_) => format!("ERROR: {}", e.msg),
    }
}

/// `str(OSError)` of Python: `[Errno 2] No such file or directory: 'path'` (Windows: `[WinError n]`).
pub fn os_error(e: &std::io::Error, path: &Path) -> QErr {
    let shown = text::repr(&path.to_string_lossy());
    match e.raw_os_error() {
        Some(n) => {
            let full = e.to_string();
            let words = full.strip_suffix(&format!(" (os error {n})")).unwrap_or(&full);
            let kind = if cfg!(windows) { "WinError" } else { "Errno" };
            QErr::failed(format!("[{kind} {n}] {words}: {shown}"))
        }
        None => QErr::failed(format!("{e}: {shown}")),
    }
}

/// `core.out(line)`: one line on stdout.
pub fn out(line: impl AsRef<str>) {
    qout::line(line.as_ref());
}

/// `core.warn(text)`: `WARNING: …` on stderr.
pub fn warn(text: impl AsRef<str>) {
    qout::err_line(&format!("WARNING: {}", text.as_ref()));
}

// ---------------------------------------------------------------- plain values

/// A value as text the way the scripts compare it: null -> '', bool -> True / False, whole floats without .0.
pub fn sv(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(b) => text::py_bool(*b).to_owned(),
        Value::Number(n) => match n.as_f64() {
            Some(x) if n.is_f64() && x.fract() == 0.0 && x.abs() < 1e15 => (x as i64).to_string(),
            _ => pyjson::number(n),
        },
        Value::String(t) => t.clone(),
        Value::Array(a) => a.iter().map(sv).collect::<Vec<_>>().join(" "),
        Value::Object(_) => pyjson::repr(value),
    }
}

/// `core.s(value)` of an optional value: `None` -> ''.
pub fn s(value: Option<&Value>) -> String {
    value.map(sv).unwrap_or_default()
}

/// obj[name] of a JSON object (exact key first, then any case); `None` for a missing key, `null` or a non-object.
pub fn prop<'a>(obj: Option<&'a Value>, name: &str) -> Option<&'a Value> {
    let m = obj?.as_object()?;
    let low = name.to_lowercase();
    let hit = m.get(name).or_else(|| m.iter().find(|(k, _)| k.to_lowercase() == low).map(|(_, v)| v))?;
    if hit.is_null() { None } else { Some(hit) }
}

/// The key is there, in any case, whatever its value.
pub fn has_prop(obj: Option<&Value>, name: &str) -> bool {
    let low = name.to_lowercase();
    obj.and_then(Value::as_object).is_some_and(|m| m.keys().any(|k| k.to_lowercase() == low))
}

/// A list as its items, one value as a list of one, `None` as an empty list.
pub fn as_values(value: Option<&Value>) -> Vec<&Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.iter().collect(),
        Some(v) => vec![v],
    }
}

/// `core.ieq(a, b)`.
pub fn ieq(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `core.icontains(values, value)`.
pub fn icontains(values: &[&str], value: &str) -> bool {
    values.iter().any(|v| ieq(v, value))
}

/// Old name -> new name. A new or unknown value comes back unchanged.
pub fn to_name(kind: Name, value: &str) -> String {
    let hit = kind.table().iter().find(|(old, _)| ieq(old, value));
    hit.map_or_else(|| value.to_owned(), |(_, new)| (*new).to_owned())
}

/// `WORD_RE` = `^\s*([A-Z][A-Z_\-]*)(?![A-Za-z0-9_\-])`: byte range of the first word of a note (the verdict).
pub fn first_word(note: &str) -> Option<(usize, usize)> {
    let body = text::lstrip(note);
    let start = note.len() - body.len();
    if !body.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let len = body.find(|c: char| !(c.is_ascii_uppercase() || c == '_' || c == '-')).unwrap_or(body.len());
    let next = body.get(len..).and_then(|r| r.chars().next());
    if next.is_some_and(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some((start, start + len))
}

/// `CARD_RE`: NNN-slug or retro-YYYY-Www.
pub fn is_card_name(name: &str) -> bool {
    CARD_RE.get().is_some_and(|r| r.match_start(name).is_some())
}

/// `SUBAGENT_RE`: `subagent:<model>`, the --agent of an independent review.
pub fn is_subagent(agent: &str) -> bool {
    SUBAGENT_RE.get().is_some_and(|r| r.match_start(agent).is_some())
}

pub fn one_line(t: &str) -> String {
    let a = BREAKS.get().map_or_else(|| t.to_owned(), |r| r.sub_fn(t, 0, |_| " ".into()));
    let b = SPACES.get().map_or_else(|| a.clone(), |r| r.sub_fn(&a, 0, |_| " ".into()));
    text::strip(&b).to_owned()
}

// ---------------------------------------------------------------- time (naive local, as datetime.now())

pub fn now() -> PyDt {
    PyDt { naive: Clock::system().now_local(), offset: None }
}

/// `when.strftime(fmt)`; the formats of this crate are constants, so a bad one is a bug and prints nothing.
pub fn strftime(when: &PyDt, fmt: &str) -> String {
    when.strftime(fmt).unwrap_or_default()
}

pub fn now_text(when: &PyDt) -> String {
    strftime(when, "%Y-%m-%dT%H:%M")
}

pub fn short_time(when: &PyDt) -> String {
    strftime(when, "%d/%m %H:%M")
}

/// 'yyyy-MM-ddTHH:mm' or 'yyyy-MM-ddTHH:mm:ss' -> naive time, else `None`.
pub fn parse_at(t: &str) -> Option<PyDt> {
    AT.get()?.match_start(t)?;
    time::parse_at(t)
}

/// `datetime.fromtimestamp(st.st_mtime)`: naive local time.
pub fn mtime(md: &fs::Metadata) -> PyDt {
    let ts = md.modified().ok().map_or(0.0, |t| match t.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64(),
        Err(e) => -e.duration().as_secs_f64(),
    });
    PyDt { offset: None, ..time::from_timestamp(ts) }
}

/// `(a - b).total_seconds()`.
pub fn seconds_between(a: &PyDt, b: &PyDt) -> f64 {
    let d = a.naive - b.naive;
    d.num_seconds() as f64 + f64::from(d.subsec_nanos()) / 1e9
}

/// The first 12 characters of a digest, or a dash.
pub fn short(digest: &str) -> &str {
    if text::len(digest) >= 12 { text::slice(digest, 0, Some(12)) } else { DASH }
}

pub fn sha256_text(t: &str) -> String {
    hash::sha256_hex(t.as_bytes())
}

pub fn sha256_file(full: &Path) -> Result<String, QErr> {
    hash::sha256_file(full).map_err(|e| QErr::failed(format!("{}: {}", e.msg, text::repr(&full.to_string_lossy()))))
}

// ---------------------------------------------------------------- JSON (own writer: the 2.0 layout, no BOM)

fn json_string(t: &str, o: &mut String) {
    o.push('"');
    for c in t.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
}

fn json_value(value: &Value, indent: usize, o: &mut String) {
    let pad = " ".repeat(indent);
    match value {
        Value::Null => o.push_str("null"),
        Value::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) if n.is_f64() => o.push_str(&sv(value).replace('e', "E")),
        Value::Number(n) => o.push_str(&pyjson::number(n)),
        Value::String(t) => json_string(t, o),
        Value::Object(m) if m.is_empty() => o.push_str("{}"),
        Value::Object(m) if indent > 0 && !m.values().any(|v| v.is_object() || v.is_array()) => {
            o.push_str("{ ");
            for (i, (k, v)) in m.iter().enumerate() {
                if i > 0 {
                    o.push_str(", ");
                }
                json_string(k, o);
                o.push_str(": ");
                json_value(v, 0, o);
            }
            o.push_str(" }");
        }
        Value::Object(m) => {
            o.push_str("{\n");
            for (i, (k, v)) in m.iter().enumerate() {
                if i > 0 {
                    o.push_str(",\n");
                }
                o.push_str(&pad);
                o.push_str("  ");
                json_string(k, o);
                o.push_str(": ");
                json_value(v, indent + 2, o);
            }
            o.push('\n');
            o.push_str(&pad);
            o.push('}');
        }
        Value::Array(a) if a.is_empty() => o.push_str("[]"),
        Value::Array(a) => {
            o.push_str("[\n");
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    o.push_str(",\n");
                }
                o.push_str(&pad);
                o.push_str("  ");
                json_value(v, indent + 2, o);
            }
            o.push('\n');
            o.push_str(&pad);
            o.push(']');
        }
    }
}

/// The layout of the 2.0 receipts and tickets: two-space indent; an object whose values are all scalars and that is
/// not at the top is written on one line ({ "a": 1, "b": "x" }); lists one item per line.
pub fn to_json(value: &Value) -> String {
    let mut o = String::new();
    json_value(value, 0, &mut o);
    o
}

pub fn parse_json_text(t: &str, what: &str) -> Result<Value, QErr> {
    pyjson::loads(t).map_err(|e| QErr::refused(format!("malformed JSON in '{what}': {}", e.msg)))
}

pub fn read_json(path: &Path) -> Result<Value, QErr> {
    parse_json_text(&read_text(path)?, &path.to_string_lossy())
}

/// A JSON value of the config as a plain value for hashing: objects with sorted keys (letters case-insensitively,
/// lower case first), lists in order.
pub fn plain(value: Option<&Value>) -> Value {
    match value {
        None => Value::Null,
        Some(Value::Object(m)) => {
            let mut items: Vec<(&String, &Value)> = m.iter().collect();
            items.sort_by_cached_key(|(k, _)| {
                (text::casefold(k), k.chars().map(char::is_uppercase).collect::<Vec<bool>>())
            });
            let sorted: Map<String, Value> = items.into_iter().map(|(k, v)| (k.clone(), plain(Some(v)))).collect();
            Value::Object(sorted)
        }
        Some(Value::Array(a)) => Value::Array(a.iter().map(|v| plain(Some(v))).collect()),
        Some(v) => v.clone(),
    }
}

// ---------------------------------------------------------------- text files

pub fn read_bytes(path: &Path) -> Result<Vec<u8>, QErr> {
    fs::read(path).map_err(|e| os_error(&e, path))
}

fn utf16(data: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let (pairs, rest) = data.as_chunks::<2>();
    let mut t = String::from_utf16_lossy(&pairs.iter().map(|p| unit(*p)).collect::<Vec<u16>>());
    if !rest.is_empty() {
        t.push('\u{fffd}');
    }
    t
}

/// Bytes -> text: a UTF-8 / UTF-16 byte order mark is honoured and dropped; bad bytes become U+FFFD.
/// Text of a file or a program that this project did not write: also Shift_JIS, EUC-JP and ISO-2022-JP. `false` = no
/// known encoding fits, and characters outside ASCII may be lost: the caller names the file.
pub fn decode_foreign(data: &[u8]) -> (String, bool) {
    qlib::enc::decode_any(data).map_or_else(|| (decode_text(data), false), |(t, _)| (t, true))
}

pub fn decode_text(data: &[u8]) -> String {
    if let Some(b) = data.strip_prefix(b"\xef\xbb\xbf") {
        return String::from_utf8_lossy(b).into_owned();
    }
    if let Some(b) = data.strip_prefix(b"\xff\xfe") {
        return utf16(b, u16::from_le_bytes);
    }
    if let Some(b) = data.strip_prefix(b"\xfe\xff") {
        return utf16(b, u16::from_be_bytes);
    }
    String::from_utf8_lossy(data).into_owned()
}

pub fn read_text(path: &Path) -> Result<String, QErr> {
    Ok(decode_text(&read_bytes(path)?))
}

/// The folder or file name as text ('' when there is none).
pub fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// new: never overwrites (exclusive create). Otherwise write a temporary file next to it and replace (no half-written
/// file; the temporary name is unique, so two processes never write into one). The file is read back and must equal
/// the text.
pub fn write_text(path: &Path, t: &str, new: bool) -> Result<(), QErr> {
    let data = t.as_bytes();
    if new {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| os_error(&e, path))?;
        f.write_all(data).map_err(|e| os_error(&e, path))?;
    } else {
        qfs::atomic_write_with(path, data, &format!("{}.tmp-", file_name(path)))?;
    }
    if read_bytes(path)? != data {
        return fail(format!("re-read of '{}' differs from what was written.", path.display()));
    }
    Ok(())
}

/// Append-only: one line, old content untouched (a missing final newline is added first). One `write` call, so that
/// lines of two processes do not mix.
pub fn add_line(path: &Path, line: &str) -> Result<(), QErr> {
    let mut data = Vec::with_capacity(line.len() + 2);
    if let Ok(mut f) = fs::File::open(path)
        && f.seek(SeekFrom::End(-1)).is_ok()
    {
        let mut last = [0u8; 1];
        f.read_exact(&mut last).map_err(|e| os_error(&e, path))?;
        if last != *b"\n" {
            data.push(b'\n');
        }
    }
    data.extend_from_slice(line.as_bytes());
    data.push(b'\n');
    let mut f = fs::OpenOptions::new().append(true).create(true).open(path).map_err(|e| os_error(&e, path))?;
    f.write_all(&data).map_err(|e| os_error(&e, path))
}

pub fn ensure_dir(path: &Path) -> Result<(), QErr> {
    fs::create_dir_all(path).map_err(|e| os_error(&e, path))
}

/// The right to read, change and write `path` while no other `q` does: `<path>.lock`, removed when dropped. Waits up to
/// five seconds; a lock older than one minute was left by a crash and is taken over.
pub fn file_turn(path: &Path) -> Result<ExclFile, QErr> {
    let lock = path.with_file_name(format!("{}.lock", file_name(path)));
    for _ in 0..200 {
        // on Windows a lock file that is just being removed gives an error instead of "held": wait for that too
        if let Ok(Some(l)) = ExclFile::create(&lock, Some(Duration::from_secs(60))) {
            return Ok(l);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    match ExclFile::create(&lock, None)? {
        Some(l) => Ok(l),
        None => refuse(format!(
            "another session is writing '{}' ({} exists); run the command again.",
            file_name(path),
            lock.display()
        )),
    }
}

/// True for a symbolic link or any other reparse point (a junction on Windows).
pub fn is_link_meta(md: &fs::Metadata) -> bool {
    if md.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE: u32 = 0x400; // FILE_ATTRIBUTE_REPARSE_POINT
        if md.file_attributes() & REPARSE != 0 {
            return true;
        }
    }
    false
}

/// `is_link_meta` of a path; false when it does not exist.
pub fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|md| is_link_meta(&md))
}

/// A folder entry itself is a folder (links not followed; a junction on Windows counts).
fn is_dir_meta(md: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & 0x10 != 0 // FILE_ATTRIBUTE_DIRECTORY
    }
    #[cfg(not(windows))]
    md.is_dir()
}

pub fn link_target(path: &Path) -> String {
    fs::read_link(path).map_or_else(|_| "?".into(), |t| t.to_string_lossy().into_owned())
}

/// `os.path.lexists`.
pub fn lexists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// root + a relative path with '/' separators.
pub fn join(root: &Path, rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    p.extend(rel.replace('\\', "/").split('/').filter(|x| !x.is_empty()));
    p
}

// ======================================================================================
// THE path-list functions. Every file listing, folder listing and path comparison is here.
// ======================================================================================

/// One listed file: `rel` with '/', `time` = local modification time.
#[derive(Debug, Clone)]
pub struct Entry {
    pub rel: String,
    pub full: PathBuf,
    pub length: u64,
    pub time: PyDt,
}

/// One line of a comparison; `change` = added / changed / removed, `hash` = "-" for removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub hash: String,
    pub change: &'static str,
}

fn no_links<T>(full: &Path) -> Result<T, QErr> {
    refuse(format!(
        "junction / symlink '{}' -> '{}' (links are not allowed in a zone or target; list the target as its own zone).",
        full.display(),
        link_target(full)
    ))
}

/// `os.path.abspath(where).rstrip("\\/")`.
fn trimmed_abspath(p: &Path) -> PathBuf {
    let full = qfs::abspath(p);
    let t = full.to_string_lossy();
    let cut = t.trim_end_matches(['\\', '/']);
    if cut.is_empty() || cut.ends_with(':') { full } else { PathBuf::from(cut) }
}

/// Every file below `dir` (recursive, hidden included), sorted by relative path; a junction / symlink anywhere below
/// -> REFUSED (it would escape the zone). Missing dir -> []. `skip`: folder names that are not entered (zones.ignore).
pub fn path_list_under(dir: &Path, skip: &[String]) -> Result<Vec<Entry>, QErr> {
    let base = trimmed_abspath(dir);
    let mut items = Vec::new();
    if !base.is_dir() {
        return Ok(items);
    }
    let skip: HashSet<String> = skip.iter().map(|n| n.to_lowercase()).collect();
    let mut stack = vec![(base, String::new())];
    while let Some((folder, prefix)) = stack.pop() {
        for e in fs::read_dir(&folder).map_err(|e| os_error(&e, &folder))? {
            let e = e.map_err(|e| os_error(&e, &folder))?;
            let (full, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            let md = fs::symlink_metadata(&full).map_err(|e| os_error(&e, &full))?;
            let is_dir = is_dir_meta(&md);
            if is_dir && skip.contains(&name.to_lowercase()) {
                continue;
            }
            if is_link_meta(&md) {
                return no_links(&full);
            }
            let rel = format!("{prefix}{name}");
            if is_dir {
                stack.push((full, rel + "/"));
            } else {
                items.push(Entry { rel, full, length: md.len(), time: mtime(&md) });
            }
        }
    }
    items.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(items)
}

/// The one file as a list of one entry (rel ''), for a single-file zone; a link -> REFUSED. Missing file or a folder
/// -> [].
pub fn path_list_item(file: &Path) -> Result<Vec<Entry>, QErr> {
    let full = qfs::abspath(file);
    if !lexists(&full) || full.is_dir() {
        return Ok(Vec::new());
    }
    if is_link(&full) {
        return no_links(&full);
    }
    if !full.is_file() {
        return Ok(Vec::new());
    }
    let md = fs::metadata(&full).map_err(|e| os_error(&e, &full))?;
    Ok(vec![Entry { rel: String::new(), length: md.len(), time: mtime(&md), full }])
}

/// Names of the direct children, sorted: folders when `directory`, else the files that match `pattern` (`*` and `?`,
/// any case).
pub fn path_list_in(dir: &Path, directory: bool, pattern: &str) -> Result<Vec<String>, QErr> {
    let mut names = Vec::new();
    if !dir.is_dir() {
        return Ok(names);
    }
    let rx = if pattern == "*" {
        None
    } else {
        let body = re::escape(&pattern.to_lowercase()).replace("\\*", ".*").replace("\\?", ".");
        Some(re::Re::new(&body, 0)?)
    };
    for e in fs::read_dir(dir).map_err(|e| os_error(&e, dir))? {
        let e = e.map_err(|e| os_error(&e, dir))?;
        let (full, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let hit = if directory {
            full.is_dir()
        } else {
            full.is_file() && rx.as_ref().is_none_or(|r| r.fullmatch(&name.to_lowercase()).is_some())
        };
        if hit {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Compare two lists of `(path, hash)` by path, case-insensitive: added / changed (hash or case differs) / removed
/// (hash '-'). A rename is old path removed + new path added. Sorted by path.
pub fn path_list_compare<'a>(
    old: impl IntoIterator<Item = (&'a str, &'a str)>,
    new: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<Change> {
    let old: Vec<(&str, &str)> = old.into_iter().collect();
    let old_map: HashMap<String, (&str, &str)> = old.iter().map(|o| (o.0.to_lowercase(), *o)).collect();
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for (path, hash) in new {
        let low = path.to_lowercase();
        let change = match old_map.get(&low) {
            None => Some("added"),
            Some((p, h)) if *h != hash || *p != path => Some("changed"),
            Some(_) => None,
        };
        seen.insert(low);
        if let Some(change) = change {
            result.push(Change { path: path.to_owned(), hash: hash.to_owned(), change });
        }
    }
    for (path, _) in old {
        if !seen.contains(&path.to_lowercase()) {
            result.push(Change { path: path.to_owned(), hash: "-".into(), change: "removed" });
        }
    }
    result.sort_by(|a, b| a.path.cmp(&b.path));
    result
}

// ---------------------------------------------------------------- secrets

/// `[(line number, rule id)]` - never the matched value.
pub fn find_secrets_in_text(t: &str) -> Vec<(usize, &'static str)> {
    let mut hits = Vec::new();
    // A rule without any hit in the whole text has none in a line: only the others are tried line by line.
    let live: Vec<_> =
        SECRET_RULES.iter().filter_map(|(id, r)| r.get().filter(|r| r.is_match(t)).map(|r| (*id, r))).collect();
    let named = S_NAMED.get().is_some_and(|r| r.is_match(t));
    if live.is_empty() && !named {
        return hits;
    }
    for (i, line) in t.replace("\r\n", "\n").split('\n').enumerate() {
        hits.extend(live.iter().filter(|(_, r)| r.is_match(line)).map(|(id, _)| (i + 1, *id)));
        if named && named_value(line) {
            hits.push((i + 1, NAMED));
        }
    }
    hits
}

pub fn assert_clean_text(texts: &[&str]) -> Result<(), QErr> {
    for t in texts {
        if let Some((_, rule)) = find_secrets_in_text(t).first() {
            return refuse(format!(
                "text looks like a secret or session ID (rule {rule}); tickets and logs never carry them."
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- project root + config

pub fn is_project(folder: &Path) -> bool {
    join(folder, CFG_REL).is_file()
}

/// `--root`, else the current folder upward: the first folder holding the config.
pub fn resolve_root(root: &str) -> Result<PathBuf, QErr> {
    if !root.is_empty() {
        let full = trimmed_abspath(Path::new(root));
        if !is_project(&full) {
            return refuse(format!("'{}' is not a project root (no {CFG_REL}) - {CFG_HINT}.", full.display()));
        }
        return Ok(full);
    }
    let here = qfs::abspath(Path::new("."));
    match here.ancestors().find(|d| is_project(d)) {
        Some(d) => Ok(d.to_path_buf()),
        None => refuse(format!("no project root ({CFG_REL}) above the current folder; pass --root - {CFG_HINT}.")),
    }
}

/// The linked git worktree that holds `here` when it lies below `root`. Its `.git` is a file that points into
/// `…/worktrees/<name>` (a submodule points into `…/modules/<name>`, and its files are files of the project).
pub fn worktree_below<'a>(root: &Path, here: &'a Path) -> Option<&'a Path> {
    here.ancestors().take_while(|d| *d != root).find(|d| {
        let git = d.join(".git");
        git.is_file() && fs::read_to_string(&git).is_ok_and(|t| t.replace('\\', "/").contains("/worktrees/"))
    })
}

/// The project root and its config (.workflow/workflow.config.json + the optional common file).
#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub cfg: Value,
    pub schema: u32,
    pub common: Option<Value>,
    pub common_rel: &'static str,
}

impl Project {
    pub fn new(root: &Path) -> Result<Project, QErr> {
        let f = join(root, CFG_REL);
        if !f.is_file() {
            return refuse(format!("{CFG_REL} not found in '{}' - {CFG_HINT}.", root.display()));
        }
        let cfg = read_text(&f)
            .and_then(|t| pyjson::loads(&t))
            .map_err(|e| QErr::refused(format!("{CFG_REL} unreadable ({}) - {CFG_HINT}.", e.msg)))?;
        let raw = s(prop(Some(&cfg), "schema"));
        let schema = match raw.as_str() {
            "1" => 1,
            "2" => 2,
            "3" => 3,
            _ => {
                return refuse(format!(
                    "{CFG_REL}: schema must be 3 (or 2 / 1, the old layouts) - got '{raw}' - {CFG_HINT}."
                ));
            }
        };
        // Optional common file at the project root: only 'mode' and 'approver' are read from it, and only when the
        // project config leaves them out. An unreadable common file is ignored.
        let old = !join(root, COMMON_REL).is_file() && join(root, OLD_COMMON_REL).is_file();
        let common_rel = if old { OLD_COMMON_REL } else { COMMON_REL };
        let common = read_text(&join(root, common_rel)).and_then(|t| pyjson::loads(&t)).ok();
        let p = Project { root: root.to_path_buf(), cfg, schema, common, common_rel };
        p.mode()?;
        p.zones_mode()?; // a wrong value is refused at once, by every command
        let review = s(prop(prop(Some(&p.cfg), "solo"), "review"));
        if !review.is_empty() && text::strip(&review).to_lowercase() != "subagent" {
            return refuse(format!(
                "{CFG_REL}: solo.review must be 'subagent' (got '{review}'); a single review is waived by the approver's \
                 line in the card, not by the config."
            ));
        }
        Ok(p)
    }

    // ---- keys

    /// A top-level key; for the keys of the old "team" group `team.<key>` first.
    pub fn get(&self, name: &str) -> Option<&Value> {
        let cfg = Some(&self.cfg);
        let team = if TEAM_KEYS.contains(&name) { prop(prop(cfg, "team"), name) } else { None };
        team.or_else(|| prop(cfg, name))
    }

    /// mode: project config, else the common file, else the default (schema 2 / 3: solo; schema 1: multi).
    /// Returns solo or multi; the old value team is read as multi.
    pub fn mode(&self) -> Result<&'static str, QErr> {
        let (mut m, mut src) = (s(prop(Some(&self.cfg), "mode")), CFG_REL);
        if m.is_empty() {
            (m, src) = (s(prop(self.common.as_ref(), "mode")), self.common_rel);
        }
        if m.is_empty() {
            return Ok(if self.schema == 1 { "multi" } else { "solo" });
        }
        let m = text::strip(&m).to_lowercase();
        match m.as_str() {
            "solo" => Ok("solo"),
            "multi" | "team" => Ok("multi"),
            _ => refuse(format!("{src}: mode must be solo or multi (got '{m}').")),
        }
    }

    // `new` refused a wrong mode or zones.mode, so the two questions below have an answer.
    pub fn multi(&self) -> bool {
        self.mode() == Ok("multi")
    }

    pub fn solo(&self) -> bool {
        self.mode() == Ok("solo")
    }

    pub fn in_place(&self) -> bool {
        self.zones_mode() == Ok("in-place")
    }

    /// One line for a schema 1 / 2 config (read as before); '' for schema 3.
    pub fn old_schema_hint(&self) -> String {
        if self.schema >= SCHEMA {
            return String::new();
        }
        format!(
            "NOTE: {CFG_REL} is schema {}; it is read as before (mode team = multi). Run the Q Kit installer (q setup \
             config) to move it to schema {SCHEMA}.",
            self.schema
        )
    }

    pub fn zones_mode(&self) -> Result<&'static str, QErr> {
        let z = s(prop(prop(Some(&self.cfg), "zones"), "mode"));
        if z.is_empty() {
            return Ok(if self.schema == 1 { "task-folder" } else { "in-place" });
        }
        let z = text::strip(&z).to_lowercase();
        match z.as_str() {
            "in-place" => Ok("in-place"),
            "task-folder" => Ok("task-folder"),
            _ => refuse(format!("{CFG_REL}: zones.mode must be in-place or task-folder (got '{z}').")),
        }
    }

    /// zones.ignore: folder NAMES that are not entered when an in-place zone is listed (caches, dependencies).
    pub fn zone_ignore(&self) -> Result<Vec<String>, QErr> {
        let zones = prop(Some(&self.cfg), "zones");
        if !has_prop(zones, "ignore") {
            return Ok(DEFAULT_IGNORE.iter().map(|n| (*n).to_owned()).collect());
        }
        let names = texts(prop(zones, "ignore"));
        let bad = names
            .iter()
            .find(|n| *n == "." || *n == ".." || IGNORE_NAME.get().is_none_or(|r| r.match_start(n).is_none()));
        if let Some(bad) = bad {
            return refuse(format!(
                "{CFG_REL}: zones.ignore holds folder names only (letters, digits, _ . -), got '{bad}'."
            ));
        }
        Ok(names)
    }

    pub fn release_apply(&self) -> Result<bool, QErr> {
        match prop(prop(Some(&self.cfg), "release"), "apply") {
            None => Ok(true),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => refuse(format!("{CFG_REL}: release.apply must be true or false.")),
        }
    }

    /// paths.<key> as a relative path with '/' (no leading / trailing slash); a rooted path or '..' is refused.
    pub fn rel(&self, key: &str) -> Result<String, QErr> {
        let mut value = s(prop(self.get("paths"), key));
        if value.is_empty() {
            let defaults = if self.schema == 1 { DEFAULT_PATHS1 } else { DEFAULT_PATHS };
            value = defaults.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_owned()).unwrap_or_default();
        }
        let slashed = value.replace('\\', "/");
        let value = text::strip(&slashed).trim_matches('/');
        if value.is_empty() || value.contains(':') || value.split('/').any(|p| p.is_empty() || p == "..") {
            return refuse(format!("{CFG_REL}: paths.{key} '{value}' must be a plain relative path."));
        }
        Ok(value.to_owned())
    }

    /// paths.tasks ('' = the project root): the folder that holds <YYYY-MM>/<DD_NN-task>/ ('' or 'x/y/').
    pub fn tasks_prefix(&self) -> Result<String, QErr> {
        let value = s(prop(self.get("paths"), "tasks"));
        if text::strip(&value).trim_matches(['/', '\\', '.']).is_empty() {
            return Ok(String::new());
        }
        Ok(self.rel("tasks")? + "/")
    }

    pub fn path(&self, key: &str) -> Result<PathBuf, QErr> {
        Ok(join(&self.root, &self.rel(key)?))
    }

    pub fn cfg_list(&self, name: &str) -> Vec<String> {
        texts(self.get(name))
    }

    /// `<group>.<key>`, a positive number; `default` when it is left out.
    pub fn number(&self, group: &str, key: &str, default: f64) -> Result<f64, QErr> {
        let value = prop(self.get(group), key);
        let t = s(value);
        if t.is_empty() {
            return Ok(default);
        }
        let n = if matches!(value, Some(Value::Bool(_))) { None } else { text::py_float(&t) };
        match n.filter(|n| *n > 0.0) {
            Some(n) => Ok(n),
            None => refuse(format!("{CFG_REL}: {group}.{key} must be a positive number.")),
        }
    }

    /// The approver's name as it starts an approval / waiver line in Decisions: one word.
    pub fn approver(&self) -> Result<String, QErr> {
        let one = |name: &str| APPROVER.get().is_some_and(|r| r.match_start(name).is_some());
        let cfg = Some(&self.cfg);
        for key in ["approver", "approval_name"] {
            let name = s(prop(cfg, key));
            if !name.is_empty() {
                if !one(&name) {
                    return refuse(format!("{CFG_REL}: {key} '{name}' must be one word (letters, digits, _ . -)."));
                }
                return Ok(name);
            }
        }
        let rest = [s(prop(self.common.as_ref(), "approver")), s(prop(cfg, "owner_name"))];
        Ok(rest.into_iter().find(|n| one(n)).unwrap_or_else(|| "owner".into()))
    }

    /// The role in upper case; `what` = the option named in a refusal.
    pub fn assert_role(&self, role: &str, what: &str) -> Result<&'static str, QErr> {
        if role.is_empty() {
            return refuse(format!("{what} is required (one of {}).", ROLES.join(", ")));
        }
        let up = role.to_uppercase();
        let Some(r) = ROLES.iter().find(|r| **r == up) else {
            return refuse(format!("{what} '{role}' is not a role ({}).", ROLES.join(", ")));
        };
        if *r == "SOLO" && !self.solo() {
            return refuse(format!(
                "{what} SOLO is only for mode solo; this project is mode multi (use LEAD, DOCS, BUILD, REVIEW or OPS)."
            ));
        }
        Ok(r)
    }

    /// In mode solo the one session does every step as SOLO; hints and logs name SOLO in place of the role.
    pub fn who<'a>(&self, team_role: &'a str) -> &'a str {
        if self.solo() { "SOLO" } else { team_role }
    }

    // ---- protected / shared paths (config: protected_paths, team.shared_paths, team.shared_paths_except)

    pub fn protected(&self, path: &str) -> bool {
        path.replace('\\', "/").split('/').any(|x| x == "..") || path_in_list(path, &self.cfg_list("protected_paths"))
    }

    /// shared = installed by DOCS in mode multi (team.shared_paths; a protected path is always shared).
    pub fn shared(&self, path: &str) -> bool {
        self.protected(path)
            || (!path_in_list(path, &self.cfg_list("shared_paths_except"))
                && path_in_list(path, &self.cfg_list("shared_paths")))
    }
}

/// The non-empty items of a list (or one value) as text.
pub fn texts(value: Option<&Value>) -> Vec<String> {
    as_values(value).into_iter().map(sv).filter(|t| !t.is_empty()).collect()
}

/// Match rules, case-insensitive, '\' = '/':
///   entry ending in '/'            -> a folder: the path starts with it, or the folder appears anywhere in the path
///   entry without '/'              -> a file name: the last segment equals it (e.g. AGENTS.md anywhere);
///   entry with '/' not at the end  -> one file: the whole path equals it.
pub fn path_in_list(path: &str, entries: &[String]) -> bool {
    let low = path.replace('\\', "/").to_lowercase();
    let p = low.trim_start_matches('/');
    let leaf = p.rsplit('/').next().unwrap_or(p);
    entries.iter().any(|e| {
        let e = e.replace('\\', "/");
        let e = text::strip(&e).to_lowercase();
        let n = e.trim_start_matches('/');
        if n.is_empty() {
            false
        } else if n.ends_with('/') {
            p.starts_with(n) || p.contains(&format!("/{n}"))
        } else if !n.contains('/') {
            leaf == n
        } else {
            p == n
        }
    })
}
