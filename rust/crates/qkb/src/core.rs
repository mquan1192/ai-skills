//! Port of plugins/q-kb/engine/scripts/core.py @6b3672925fd3.
//!
//! Offline scope, Markdown parsing and SQLite primitives. A row of the index and the configuration are JSON objects, as
//! the dictionaries of the Python engine were: both engines read and write the same index file.

use crate::chunking::{closes, fence, no_eol, split_span};
use crate::codelinks::{self, Aliases, set_alias};
use crate::parsers::{self, Options};
use crate::rx::{self, bare, push_new, slashes};
use crate::{idlinks, notes, packs, secrets, textformats, vectors, vntext};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value, truthy};
use qlib::re::{Re, StaticRe, escape, flags};
use qlib::text::{casefold, len, rstrip, slice, splitlines, strip};
use qlib::{fs, hash, obj, re_static, text, time};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, ErrorCode, OpenFlags, Params, params};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub const VERSION: &str = "2.1.0-e3";
pub const SCHEMA: &str = "2";
/// `migrate` upgrades these (keeps proposals / reviews / history).
pub const OLD_SCHEMAS: [&str; 1] = ["1"];
pub const INDEX: &str = ".qkb/cache/index.sqlite3";
pub const TEXT_FORMATS: [&str; 5] = [".json", ".yaml", ".yml", ".toml", ".txt"];
const NODE_TYPES: [&str; 18] = [
    "PROJECT", "DOMAIN", "MODULE", "COMPONENT", "SERVICE", "API", "DATABASE", "TABLE", "ENTITY", "WORKFLOW", "BUSINESS_RULE",
    "REQUIREMENT", "DECISION", "DOCUMENT", "SECTION", "CODE_FILE", "CODE_SYMBOL", "ISSUE",
];
pub const REL_TYPES: [&str; 15] = [
    "CONTAINS", "REFERENCES", "DOCUMENTS", "IMPLEMENTS", "DEPENDS_ON", "CALLS", "IMPORTS", "USES", "AFFECTS", "CONSTRAINS",
    "REQUIRES", "SUPERSEDES", "CONFLICTS_WITH", "RELATED_TO", "MENTIONS",
];
const HARD_DENY: [&str; 16] = [
    ".git", ".qkb", ".claude", ".agents", ".aws", ".ssh", "credentials", "secrets", "keys", "node_modules", "dist", "build",
    "target", ".venv", "venv", "__pycache__",
];
pub const CODE_EXT: [&str; 30] = [
    ".py", ".pyw", ".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts", ".java", ".kt", ".kts", ".php", ".cs", ".go", ".rs", ".sql", ".c", ".cpp",
    ".h", ".hpp", ".hh", ".hxx", ".cc", ".cxx", ".inl", ".ipp", ".ps1", ".psm1",
];

/// `.qkb/config.json` over the defaults.
pub type Cfg = Map<String, Value>;
/// One row of a query, by column name.
pub type Row = Map<String, Value>;
pub type Res<T> = Result<T, KErr>;

// Strings that are not paths (patterns, placeholders, prose): never extracted as references.
re_static!(NOT_A_PATH, r"[*?<>{}\[\]|\s]");
re_static!(GLOB_CHARS, r"[*?{}]");
re_static!(NOT_SLUG, r"[^\w\- ]");
// T-2: `\s*` before `$` takes the line end of a raw line.
re_static!(FRONT_KEY, r"^([\w-]+):\s*(.*?)\s*$");
// T-2: matched without the line end.
re_static!(HEADING, r"^ {0,3}(#{1,6})(?:[ \t]+(.*)|[ \t]*)$");
re_static!(CLOSING_HASHES, r"\s+#+\s*$");
re_static!(LINK, r"(?<!!)\[[^\]]*\]\((?:<([^>]+)>|([^\s)]+))(?:\s+[^)]*)?\)");
re_static!(MD_PATH, r"\.md(?:#.*)?$", flags::I);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 8] {
    [&NOT_A_PATH, &GLOB_CHARS, &NOT_SLUG, &FRONT_KEY, &HEADING, &CLOSING_HASHES, &LINK, &MD_PATH]
}

// ---------------------------------------------------------------- errors

/// A name given to related / path / impact / read / export did not lead to exactly one node: AMBIGUOUS (exit code 3) or
/// NOT_FOUND (exit code 4). `candidates` = nodes to choose from, at most 10.
#[derive(Debug, Clone, PartialEq)]
pub struct LookupFailed {
    pub kind: &'static str,
    pub message: String,
    pub name: String,
    pub candidates: Vec<Value>,
    pub total: usize,
}

impl LookupFailed {
    pub fn exit_code(&self) -> i32 {
        if self.kind == "AMBIGUOUS" { 3 } else { 4 }
    }

    pub fn payload(&self) -> Value {
        obj! {"ok" => false, "code" => self.kind, "error" => self.message.as_str(), "name" => self.name.as_str(),
              "candidates" => self.candidates.clone(), "candidate_count" => self.total}
    }
}

/// The errors a command answers with exit code 2 to 4.
#[derive(Debug, Clone, PartialEq)]
pub enum KErr {
    /// `QError`: the text is made for the user.
    Q(String),
    Lookup(Box<LookupFailed>),
    /// Any other failure: the class name of the Python engine and a text that is never shown (it may hold paths or SQL).
    Other(&'static str, String),
}

impl KErr {
    pub fn q(msg: impl Into<String>) -> KErr {
        KErr::Q(msg.into())
    }

    /// `type(exc).__name__`.
    pub fn class(&self) -> &'static str {
        match self {
            KErr::Q(_) => "QError",
            KErr::Lookup(_) => "LookupFailed",
            KErr::Other(c, _) => c,
        }
    }

    /// `str(exc)`.
    pub fn text(&self) -> &str {
        match self {
            KErr::Q(m) | KErr::Other(_, m) => m,
            KErr::Lookup(l) => &l.message,
        }
    }

    /// `sqlite3.OperationalError`: a query the search falls back from.
    pub fn operational(&self) -> bool {
        self.class() == "OperationalError"
    }
}

impl From<std::io::Error> for KErr {
    fn from(e: std::io::Error) -> KErr {
        use std::io::ErrorKind as K;
        let class = match e.kind() {
            K::NotFound => "FileNotFoundError",
            K::PermissionDenied => "PermissionError",
            K::AlreadyExists => "FileExistsError",
            K::IsADirectory => "IsADirectoryError",
            K::NotADirectory => "NotADirectoryError",
            _ => "OSError",
        };
        KErr::Other(class, e.to_string())
    }
}

impl From<rusqlite::Error> for KErr {
    fn from(e: rusqlite::Error) -> KErr {
        let class = match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => "DatabaseError",
            Some(ErrorCode::ConstraintViolation | ErrorCode::TypeMismatch) => "IntegrityError",
            _ => "OperationalError",
        };
        KErr::Other(class, e.to_string())
    }
}

/// Errors of `qlib` that reach the engine: JSON text, file access.
impl From<QErr> for KErr {
    fn from(e: QErr) -> KErr {
        let class = if e.msg.starts_with("JSONDecodeError") {
            "JSONDecodeError"
        } else if e.msg.starts_with("Unicode") {
            "UnicodeDecodeError"
        } else {
            "OSError"
        };
        KErr::Other(class, e.msg)
    }
}

// ---------------------------------------------------------------- values

/// A string field of a row, `""` for null or a missing key.
pub fn s<'a>(row: &'a Row, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).unwrap_or("")
}

/// `s`, owned.
pub fn owned(row: &Row, key: &str) -> String {
    s(row, key).to_owned()
}

/// An integer field of a row; `None` for null.
pub fn int(row: &Row, key: &str) -> Option<i64> {
    row.get(key).and_then(Value::as_i64)
}

/// The value of a field, null when it is missing.
pub fn val(row: &Row, key: &str) -> Value {
    row.get(key).cloned().unwrap_or(Value::Null)
}

/// The strings of a list value.
pub fn texts(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// A list setting.
pub fn strs<'a>(cfg: &'a Cfg, key: &str) -> Vec<&'a str> {
    cfg.get(key).map_or_else(Vec::new, texts)
}

/// A boolean setting.
pub fn on(cfg: &Cfg, key: &str) -> bool {
    cfg.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A positive integer setting.
pub fn size(cfg: &Cfg, key: &str) -> usize {
    cfg.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(1)
}

/// `json.loads(text)` of an object the engine wrote; `{}` for anything else. The Python engine wrote page values
/// such as `title: Infinity` as bare words: they are read as text, as this engine stores them.
pub fn object(text: &str) -> Map<String, Value> {
    match pyjson::loads(text).or_else(|_| pyjson::loads(&quote_words(text))) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// JSON text with quotes around the bare words `NaN`, `Infinity` and `-Infinity`.
fn quote_words(text: &str) -> String {
    let (mut out, mut rest, mut inside) = (String::new(), text, false);
    while let Some(c) = rest.chars().next() {
        let word = ["NaN", "Infinity", "-Infinity"].into_iter().find(|w| !inside && rest.starts_with(w));
        // An escaped character inside a string goes with its backslash.
        let next = if c == '\\' { rest.chars().nth(1).map_or(0, char::len_utf8) } else { 0 };
        let (part, tail) = rest.split_at(word.map_or(c.len_utf8() + next, str::len));
        if word.is_some() { out.extend(["\"", part, "\""]) } else { out.push_str(part) }
        inside ^= c == '"';
        rest = tail;
    }
    out
}

/// A line number or count as SQLite stores it.
pub fn line_no(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `lines[start-1:end]` joined with `sep`; 1-based, clamped.
pub fn span(lines: &[&str], start: i64, end: i64, sep: &str) -> String {
    let at = |n: i64| usize::try_from(n).unwrap_or(0).min(lines.len());
    lines.get(at(start - 1)..at(end)).unwrap_or_default().join(sep)
}

pub fn now() -> String {
    let d = time::Clock::system().now_utc().fixed_offset();
    time::isoformat_sep(&d.naive_utc(), Some(*d.offset()), 'T')
}

pub fn digest(data: &str) -> String {
    hash::sha256_hex(data.as_bytes())
}

/// The first 24 hex digits of the SHA-256 of the parts as a JSON list.
pub fn ident(parts: &[Value]) -> String {
    let mut h = digest(&json_text(&Value::Array(parts.to_vec())));
    h.truncate(24);
    h
}

/// `ident!("doc", path)`.
#[macro_export]
macro_rules! ident {
    ($($p:expr),+ $(,)?) => { $crate::core::ident(&[$( qlib::pyjson::Value::from($p) ),+]) };
}

/// Case and accents removed: "Bản vẽ" -> "ban ve". The kana marks stay (KB-E2): ガ and カ, バ, パ and ハ are different
/// letters, not accented ones. Full-width and half-width forms become one.
pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let t = text::nfkd(&casefold(text));
    let kept = |c: &char| text::combining(*c) == 0 || matches!(c, '\u{3099}' | '\u{309a}');
    text::nfc(&t.chars().map(|c| if c == 'đ' { 'd' } else { c }).filter(kept).collect::<String>())
}

pub fn slug(text: &str) -> String {
    rx::cut(&NOT_SLUG, "", &casefold(text)).replace(' ', "-")
}

pub fn json_text(value: &Value) -> String {
    pyjson::dumps(value, Opts::utf8().sorted())
}

/// The configuration as canonical JSON, without the keys of `skip`.
pub fn config_text(cfg: &Cfg, skip: &[&str]) -> String {
    let kept = cfg.iter().filter(|(k, v)| !skip.contains(&k.as_str()) && (truthy(v) || !NEW_KEYS.contains(&k.as_str())));
    json_text(&Value::Object(kept.map(|(k, v)| (k.clone(), v.clone())).collect()))
}

// ---------------------------------------------------------------- paths

/// `Path(root).resolve()`, once per root.
pub fn resolved(root: &Path) -> PathBuf {
    static ROOTS: OnceLock<Mutex<HashMap<PathBuf, PathBuf>>> = OnceLock::new();
    let mut roots = match ROOTS.get_or_init(Mutex::default).lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    roots.entry(root.to_path_buf()).or_insert_with(|| fs::realpath(root)).clone()
}

fn inside(path: &Path, root: &Path) -> bool {
    let (p, r) = (fs::normcase(&path.to_string_lossy()), fs::normcase(&root.to_string_lossy()));
    Path::new(&p).starts_with(Path::new(&r))
}

/// Reject traversal, drive / UNC paths, every symlink and alternate data streams.
pub fn safe_path(root: &Path, relative: &str) -> Res<PathBuf> {
    checked_path(root, relative, None)
}

/// `safe_path`; `checked` = folders already found free of links during one scan (the last part is always checked).
fn checked_path(root: &Path, relative: &str, checked: Option<&RefCell<HashSet<PathBuf>>>) -> Res<PathBuf> {
    let root = resolved(root);
    let raw = slashes(relative);
    if raw.is_empty() || raw.starts_with('/') || raw.contains(':') || raw.split('/').any(|p| p == "..") {
        return Err(KErr::q("Path must be repository-relative without traversal or drive syntax"));
    }
    let mut p = root.clone();
    let mut parts = raw.split('/').filter(|c| !matches!(*c, "" | ".")).peekable();
    while let Some(part) = parts.next() {
        p.push(part);
        let folder = checked.filter(|_| parts.peek().is_some());
        if folder.is_some_and(|c| c.borrow().contains(&p)) {
            continue;
        }
        if fs::is_link(&p) {
            return Err(KErr::q("Symlinks and junctions are not allowed"));
        }
        if let Some(c) = folder {
            c.borrow_mut().insert(p.clone());
        }
    }
    if !inside(&fs::realpath(&p), &root) {
        return Err(KErr::q("Path escapes repository"));
    }
    Ok(p)
}

/// `path.relative_to(root).as_posix()`.
pub fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root).map_or_else(|_| fs::as_posix(path), fs::as_posix)
}

pub fn read_text(path: &Path) -> Res<String> {
    let raw = std::fs::read(path)?;
    utf8(&raw).ok_or_else(|| KErr::q("Expected UTF-8 or UTF-8 BOM text"))
}

/// Why a file is not in the index.
pub const UNREADABLE: &str = "Text encoding not recognized";

/// A file in scope. Hash and size are those of the bytes on disk.
pub struct Source {
    /// `None`: no known text encoding.
    pub text: Option<String>,
    pub hash: String,
    pub size: usize,
}

/// The text of a source, glossary or ignore file; `None` when its encoding is not known.
pub fn decode(raw: &[u8]) -> Option<String> {
    // ISO-2022-JP is plain ASCII with escape sequences, so it would pass for UTF-8.
    let escapes = raw.windows(2).any(|w| w == b"\x1b$" || w == b"\x1b(");
    let plain = if escapes { None } else { utf8(raw) };
    plain.or_else(|| qlib::enc::decode_any(raw).map(|t| t.0)).or_else(|| utf8(raw))
}

/// `raw.decode("utf-8-sig")`.
fn utf8(raw: &[u8]) -> Option<String> {
    std::str::from_utf8(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw)).ok().map(str::to_owned)
}

// ---------------------------------------------------------------- configuration

/// Keys that 3.x does not know. While they are off they are not written by `init` (3.x refuses unknown keys) and stay out of
/// the configuration hash (an index made by 3.x stays CURRENT).
pub const NEW_KEYS: [&str; 2] = ["skip_secrets", "skip_code_index"];

/// The default settings, in the order `init` writes them. The file is the `DEFAULTS` table of the Python engine; the keys
/// are described in plugins/q-kb/skills/index/references/config.md.
pub fn defaults() -> Cfg {
    static D: OnceLock<Cfg> = OnceLock::new();
    D.get_or_init(|| object(include_str!("data/defaults.json"))).clone()
}

/// `.qkb/config.json` over the defaults, validated; then the settings of imported data packs merged in - local values
/// always win. `with_packs` = false: the file only.
pub fn load_config(root: &Path, with_packs: bool) -> Res<Cfg> {
    let path = safe_path(root, ".qkb/config.json")?;
    let mut cfg = defaults();
    if path.exists() {
        let known = |m: &Cfg| m.keys().all(|k| cfg.contains_key(k));
        let Value::Object(data) = pyjson::loads(&read_text(&path)?)? else {
            return Err(KErr::q("Unknown configuration keys or invalid configuration"));
        };
        if !known(&data) {
            return Err(KErr::q("Unknown configuration keys or invalid configuration"));
        }
        for (k, v) in data {
            cfg.insert(k, v);
        }
    }
    validate_config(root, &cfg)?;
    if with_packs { packs::merge(root, cfg) } else { Ok(cfg) }
}

/// A list of nonempty strings.
pub fn string_list(v: Option<&Value>) -> bool {
    v.and_then(Value::as_array).is_some_and(|a| a.iter().all(|x| x.as_str().is_some_and(|s| !s.is_empty())))
}

/// `{key: {key: [nonblank words]}}`, `depth` levels of keys.
fn word_lists(v: Option<&Value>, depth: usize) -> bool {
    match (v, depth) {
        (Some(Value::Array(a)), 0) => a.iter().all(|x| x.as_str().is_some_and(|s| !strip(s).is_empty())),
        (Some(Value::Object(m)), d) if d > 0 => m.values().all(|x| word_lists(Some(x), d - 1)),
        _ => false,
    }
}

/// A folder alias and its target both end with "/", a file alias and its target do not.
pub fn alias_map(v: Option<&Value>) -> bool {
    v.and_then(Value::as_object).is_some_and(|m| {
        m.iter().all(|(k, t)| {
            t.as_str().is_some_and(|t| !k.is_empty() && !t.is_empty() && k.ends_with('/') == t.ends_with('/'))
        })
    })
}

fn is_int(v: &Value) -> bool {
    v.is_i64() || v.is_u64()
}

/// `isinstance(v, (int, float))`: a Python bool is an int.
fn number(v: Option<&Value>, default: f64) -> Option<f64> {
    match v {
        None => Some(default),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        Some(v) => v.as_f64(),
    }
}

fn need(ok: bool, message: &str) -> Res<()> {
    if ok { Ok(()) } else { Err(KErr::q(message)) }
}

pub fn validate_config(root: &Path, cfg: &Cfg) -> Res<()> {
    const LISTS: &str = "Configuration path/pattern lists must contain nonempty strings";
    let get = |key: &str| cfg.get(key);
    let is = |key: &str, allowed: &[&str]| get(key).and_then(Value::as_str).is_some_and(|v| allowed.contains(&v));
    let flag = |key: &str| get(key).is_some_and(Value::is_boolean);
    need(
        get("network_enabled") == Some(&Value::Bool(false)) && get("auto_modify_docs") == Some(&Value::Bool(false)),
        "This engine only supports network_enabled=false and auto_modify_docs=false",
    )?;
    need(is("semantic_mode", &["approval_required"]), "semantic_mode must be approval_required")?;
    for key in ["knowledge_paths", "source_paths", "exclude_patterns", "history_paths", "project_roots"] {
        need(string_list(get(key)), LISTS)?;
    }
    for value in strs(cfg, "knowledge_paths").into_iter().chain(strs(cfg, "source_paths")) {
        safe_path(root, value)?;
        need(
            !slashes(value).trim_matches(['/', '.']).is_empty(),
            "Configure explicit subdirectories or files, not repository root",
        )?;
    }
    for key in ["query_top_k", "query_max_chars", "graph_default_depth", "chunk_lines"] {
        need(get(key).and_then(Value::as_u64).is_some_and(|n| n >= 1), "Configuration budgets must be positive integers")?;
    }
    need(size(cfg, "graph_default_depth") <= 8 && flag("fts_enabled"), "Depth must be at most 8; fts_enabled must be boolean")?;
    need(
        is("ranking", &["rrf", "classic"]) && is("chunk_mode", &["structure", "lines"]),
        "ranking must be rrf or classic; chunk_mode must be structure or lines",
    )?;
    need(flag("trigram_enabled") && flag("common_glossary"), "trigram_enabled and common_glossary must be boolean")?;
    need(string_list(get("glossary_paths")) && string_list(get("text_formats")), LISTS)?;
    for value in strs(cfg, "glossary_paths") {
        safe_path(root, value)?;
    }
    need(
        strs(cfg, "text_formats").iter().all(|x| TEXT_FORMATS.contains(&casefold(x).as_str())),
        &format!("text_formats accepts only {}", TEXT_FORMATS.join(", ")),
    )?;
    need(
        word_lists(get("glossary_columns"), 1) && word_lists(get("stopwords"), 1),
        "glossary_columns and stopwords map a language code to a list of words",
    )?;
    let routes = ["related", "impact", "path", "explore"];
    need(
        word_lists(get("query_routes"), 2) && keys_in(get("query_routes"), &routes),
        "query_routes maps related / impact / path / explore to {language: [keywords]}",
    )?;
    let folders = "cpp_include_paths must list nonempty repository-relative folders";
    need(get("cpp_include_paths").is_some_and(Value::is_array), folders)?;
    for value in get("cpp_include_paths").and_then(Value::as_array).into_iter().flatten() {
        let folder = value.as_str().unwrap_or("");
        need(!folder.is_empty(), folders)?;
        safe_path(root, folder)?;
    }
    need(
        alias_map(get("code_aliases")),
        "code_aliases maps an alias to a path; folder aliases and their targets both end with '/'",
    )?;
    need(
        word_lists(get("id_patterns"), 1) && get("issue_id_patterns").is_some_and(Value::is_array),
        "issue_id_patterns is a list of patterns; id_patterns maps a kind to a list of patterns",
    )?;
    let issue = get("issue_id_patterns").and_then(Value::as_array).into_iter().flatten();
    let others = get("id_patterns").and_then(Value::as_object).into_iter().flatten();
    for pattern in issue.chain(others.flat_map(|(_, v)| v.as_array().into_iter().flatten())) {
        let empty = "ID patterns must be nonempty and must not match an empty string";
        let pattern = pattern.as_str().filter(|p| !p.is_empty()).ok_or_else(|| KErr::q(empty))?;
        let re = Re::new(pattern, 0)
            .map_err(|e| KErr::q(format!("Invalid ID pattern: {}", e.msg.strip_prefix("re.error: ").unwrap_or(&e.msg))))?;
        need(re.match_start("").is_none(), empty)?;
    }
    need(word_lists(get("page_frontmatter"), 1), "page_frontmatter maps a page type to a list of frontmatter keys")?;
    need(flag("skip_secrets"), "skip_secrets must be boolean")?;
    need(flag("skip_code_index"), "skip_code_index must be boolean")?;
    need(word_lists(get("issue_fields"), 1), "issue_fields maps status / affects / source to a list of labels")?;
    let field = |v: Option<&Value>, key: &str| v.and_then(|v| v.get(key)).cloned();
    let one_of = |v: Option<Value>, allowed: &[&str]| v.is_none_or(|v| v.as_str().is_some_and(|v| allowed.contains(&v)));
    let languages = get("languages");
    need(
        keys_in(languages, &["kb_content"]) && one_of(field(languages, "kb_content"), &["vi", "en", "ja", "mixed"]),
        r#"languages must be {"kb_content": "vi" | "en" | "ja" | "mixed"}"#,
    )?;
    let emb = get("embedding");
    need(
        keys_in(emb, &["backend", "model", "mode", "weight", "min_words", "min_coverage"])
            && one_of(field(emb, "backend"), &vectors::BACKENDS)
            && one_of(field(emb, "mode"), &["auto", "on", "off"])
            && field(emb, "model").is_none_or(|v| v.is_string())
            && number(field(emb, "weight").as_ref(), 1.0).is_some()
            && field(emb, "min_words").is_none_or(|v| v.as_u64().is_some_and(|n| n >= 1))
            && number(field(emb, "min_coverage").as_ref(), 0.6).is_some_and(|c| (0.0..=1.0).contains(&c)),
        r#"embedding must be {"backend": "none" | "onnx-local", "model": "<folder>", "mode": "auto" | "on" | "off", "weight": <number>, "min_words": <int>}"#,
    )?;
    let log = get("usage_log");
    need(
        keys_in(log, &["path", "query_text", "miss_score"])
            && field(log, "path").is_none_or(|v| v.is_string())
            && field(log, "query_text").is_none_or(|v| v.is_boolean())
            && field(log, "miss_score").is_none_or(|v| is_int(&v) || v.is_f64()),
        r#"usage_log must be {"path": "<relative folder>", "query_text": true | false, "miss_score": <number>}"#,
    )?;
    if let Some(path) = field(log, "path").as_ref().and_then(Value::as_str).filter(|p| !p.is_empty()) {
        safe_path(root, path)?; // relative, inside the root, no traversal / drive / link
    }
    Ok(())
}

/// An object with no other keys than these.
fn keys_in(v: Option<&Value>, allowed: &[&str]) -> bool {
    v.and_then(Value::as_object).is_some_and(|m| m.keys().all(|k| allowed.contains(&k.as_str())))
}

// ---------------------------------------------------------------- scope

/// Git wildmatch essentials: `*` never crosses `/`, `**` may cross directories.
pub fn glob_regex(pattern: &str) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        let (piece, used) = if rest.starts_with("**/") {
            ("(?:.*/)?".to_owned(), 3)
        } else if rest.starts_with("**") {
            (".*".to_owned(), 2)
        } else {
            let one = match c {
                '*' => "[^/]*".to_owned(),
                '?' => "[^/]".to_owned(),
                c => escape(&c.to_string()),
            };
            (one, c.len_utf8())
        };
        out.push_str(&piece);
        rest = rest.get(used..).unwrap_or("");
    }
    out
}

/// One line of an ignore file.
struct Rule {
    negate: bool,
    /// Only for folders (`name/`).
    folder: bool,
    /// Compared with the last part only.
    name_only: bool,
    glob: Re,
}

impl Rule {
    fn new(line: &str) -> Option<Rule> {
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (negate, pattern) = line.strip_prefix('!').map_or((false, line), |p| (true, p));
        let pattern = rstrip(pattern);
        let (folder, pattern) = (pattern.ends_with('/'), pattern.trim_end_matches('/'));
        let (anchored, pattern) = (pattern.starts_with('/'), pattern.trim_start_matches('/'));
        if pattern.is_empty() {
            return None;
        }
        let glob = Re::new(&glob_regex(pattern), 0).ok()?;
        Some(Rule { negate, folder, name_only: !anchored && !pattern.contains('/'), glob })
    }

    fn matches(&self, relative: &str, is_dir: bool) -> bool {
        let subject = if self.name_only { rx::basename(relative) } else { relative };
        (is_dir || !self.folder) && self.glob.fullmatch(subject).is_some()
    }
}

/// `path == folder or folder in path.parents`; Windows compares without case.
fn below(path: &str, folder: &str) -> bool {
    let fix = |p: &str| if cfg!(windows) { p.to_lowercase() } else { p.to_owned() };
    let (path, folder) = (fix(path), fix(folder));
    folder == "." || path.strip_prefix(folder.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// What may be read: the configured paths without ignored files, links and private folders.
pub struct Scope {
    pub root: PathBuf,
    pub cfg: Cfg,
    rules: RefCell<HashMap<String, Rc<Vec<Rule>>>>,
    excluded: Vec<Rule>,
    history: Vec<Re>,
    /// Folders found free of links, only while `scan` runs.
    link_free: RefCell<HashSet<PathBuf>>,
    scanning: Cell<bool>,
    /// `skip_secrets`: values that look like passwords or keys never leave `read`.
    pub masked: bool,
    pack_folders: OnceCell<Vec<String>>,
}

impl Scope {
    pub fn new(root: &Path, cfg: &Cfg) -> Scope {
        let history = strs(cfg, "history_paths").into_iter();
        Scope {
            root: resolved(root),
            cfg: cfg.clone(),
            rules: RefCell::default(),
            excluded: strs(cfg, "exclude_patterns").into_iter().filter_map(Rule::new).collect(),
            history: history.filter_map(|p| Re::new(&glob_regex(slashes(p).trim_start_matches('/')), 0).ok()).collect(),
            link_free: RefCell::default(),
            scanning: Cell::new(false),
            masked: on(cfg, "skip_secrets"),
            pack_folders: OnceCell::new(),
        }
    }

    /// `<kb_root>/<project>/` of every pack folder found (usable or ignored): data that came from a pack.
    fn pack_folders(&self) -> &[String] {
        self.pack_folders.get_or_init(|| {
            let base = packs::kb_root(&self.cfg);
            let names: BTreeSet<&str> = packs::entries(&self.cfg).into_iter().map(|e| s(e, "project")).collect();
            names.into_iter().filter(|p| !p.is_empty()).map(|p| format!("{base}/{p}/")).collect()
        })
    }

    /// Rules of the ignore files of a folder (`""` = the root).
    fn folder_rules(&self, folder: &str) -> Res<Rc<Vec<Rule>>> {
        if let Some(r) = self.rules.borrow().get(folder) {
            return Ok(Rc::clone(r));
        }
        let mut rules = Vec::new();
        for name in [".gitignore", ".qkbignore"] {
            let file = safe_path(&self.root, &format!("./{folder}/{name}"))?;
            if file.is_file() {
                // An unknown encoding must not stop the command: the ASCII rules still hold.
                let raw = std::fs::read(&file)?;
                let text = decode(&raw).unwrap_or_else(|| String::from_utf8_lossy(&raw).into_owned());
                rules.extend(splitlines(&text, false).into_iter().filter_map(Rule::new));
            }
        }
        let rules = Rc::new(rules);
        self.rules.borrow_mut().insert(folder.to_owned(), Rc::clone(&rules));
        Ok(rules)
    }

    pub fn allowed(&self, relative: &str, is_dir: bool) -> Res<bool> {
        let raw = slashes(relative);
        let checked = self.scanning.get().then_some(&self.link_free);
        let Ok(p) = checked_path(&self.root, &raw, checked) else { return Ok(false) };
        let clean = rx::tidy(&raw);
        let parts: Vec<&str> = clean.split('/').filter(|c| *c != ".").collect();
        let denied = |x: &&str| {
            let x = casefold(x);
            HARD_DENY.contains(&x.as_str()) || x.starts_with(".env")
        };
        if parts.iter().any(denied) {
            return Ok(false);
        }
        // Check every ancestor independently: an excluded directory cannot be re-included just by unignoring its child
        // (same principle as Git).
        for count in 1..=parts.len() {
            let directory = count < parts.len() || is_dir;
            let mut excluded = false;
            for depth in 0..count {
                let rel = parts.get(depth..count).unwrap_or_default().join("/");
                let folder = parts.get(..depth).unwrap_or_default().join("/");
                let rules = self.folder_rules(&folder)?;
                let own: &[Rule] = if depth == 0 { &self.excluded } else { &[] };
                for rule in rules.iter().chain(own) {
                    if rule.matches(&rel, directory) {
                        excluded = !rule.negate;
                    }
                }
            }
            if excluded {
                return Ok(false);
            }
        }
        Ok(p.exists())
    }

    /// "markdown", "code" or `None` for a path outside the configured paths.
    pub fn category(&self, relative: &str) -> Option<&'static str> {
        let rel = rx::tidy(&slashes(relative));
        let suffix = rx::suffix_fold(&rel);
        // In the folder of an imported data pack only Markdown is indexed (no text formats, no code), whatever the pack or
        // the local configuration says.
        if suffix != ".md" && self.pack_folders().iter().any(|f| rel.starts_with(f)) {
            return None;
        }
        let under = |key: &str| strs(&self.cfg, key).iter().any(|v| below(&rel, &rx::tidy(&slashes(v))));
        let text = || suffix == ".md" || strs(&self.cfg, "text_formats").iter().any(|x| casefold(x) == suffix);
        if text() && under("knowledge_paths") {
            return Some("markdown");
        }
        (CODE_EXT.contains(&suffix.as_str()) && under("source_paths")).then_some("code")
    }

    pub fn is_history(&self, relative: &str) -> bool {
        let rel = slashes(relative);
        self.history.iter().any(|re| re.fullmatch(&rel).is_some())
    }

    /// What follows the longest configured project root of a path.
    fn below_root(&self, relative: &str) -> Option<String> {
        let rel = slashes(relative);
        let mut roots = strs(&self.cfg, "project_roots");
        if roots.is_empty() {
            roots = strs(&self.cfg, "knowledge_paths");
        }
        let hits = roots.into_iter().filter_map(|r| {
            let r = bare(r);
            let rest = rel.strip_prefix(r.as_str())?.strip_prefix('/')?;
            Some((r.len(), rest.to_owned()))
        });
        hits.max_by_key(|h| h.0).map(|h| h.1)
    }

    /// First path segment below the longest configured project root; `None` outside every root.
    pub fn project(&self, relative: &str) -> Option<String> {
        let below = self.below_root(relative)?;
        below.split_once('/').map(|(first, _)| first.to_owned())
    }

    /// `--project` filter: one name, a path below a project root ("name/sub") or a comma list of them; `None` =
    /// everything.
    pub fn in_project(&self, relative: &str, project: Option<&str>) -> bool {
        let Some(project) = project else { return true };
        let Some(below) = self.below_root(relative) else { return false };
        project.split(',').map(|w| bare(strip(w))).any(|w| {
            !w.is_empty() && below.strip_prefix(w.as_str()).is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// `(text, SHA-256, bytes)` of a file in scope.
    pub fn read(&self, relative: &str) -> Res<(String, String, usize)> {
        let source = self.load(relative)?;
        let text = source.text.ok_or_else(|| KErr::q(format!("{UNREADABLE}: {relative}")))?;
        Ok((if self.masked { secrets::mask(&text).0 } else { text }, source.hash, source.size))
    }

    /// The file as it is, also when its text cannot be read; secrets are not masked here.
    pub fn load(&self, relative: &str) -> Res<Source> {
        if self.category(relative).is_none() || !self.allowed(relative, false)? {
            return Err(KErr::q("File is missing, ignored, or outside configured knowledge/source paths"));
        }
        let p = safe_path(&self.root, relative)?;
        need(p.is_file(), "Expected a regular source file")?;
        let raw = std::fs::read(p)?;
        Ok(Source { text: decode(&raw), hash: hash::sha256_hex(&raw), size: raw.len() })
    }

    /// Every file in scope with its category, by path.
    pub fn scan(&self) -> Res<BTreeMap<String, &'static str>> {
        self.link_free.borrow_mut().clear();
        self.scanning.set(true);
        let found = self.scan_all();
        self.scanning.set(false);
        found
    }

    fn scan_all(&self) -> Res<BTreeMap<String, &'static str>> {
        let mut found = BTreeMap::new();
        for value in strs(&self.cfg, "knowledge_paths").into_iter().chain(strs(&self.cfg, "source_paths")) {
            let start = safe_path(&self.root, value)?;
            let rel = rx::tidy(&slashes(value));
            if !start.exists() || !self.allowed(&rel, start.is_dir())? {
                continue;
            }
            if start.is_file() {
                self.take(&rel, &mut found)?;
            } else {
                self.scan_folder(&start, &rel, &mut found)?;
            }
        }
        Ok(found)
    }

    /// Files below the source paths with one of these endings, which are not read as code: templates and pages.
    pub fn others(&self, endings: &[&str]) -> Res<Vec<String>> {
        let mut out = Vec::new();
        self.link_free.borrow_mut().clear();
        self.scanning.set(true);
        let mut open: Vec<String> = strs(&self.cfg, "source_paths").into_iter().map(|p| rx::tidy(&slashes(p))).collect();
        let mut found = Ok(());
        while let Some(dir) = open.pop() {
            for e in std::fs::read_dir(self.root.join(&dir)).into_iter().flatten().flatten() {
                let child = format!("{dir}/{}", e.file_name().to_string_lossy());
                let folder = e.path().is_dir();
                if !folder && !endings.contains(&rx::suffix_fold(&child).as_str()) {
                    continue;
                }
                match self.allowed(&child, folder) {
                    Ok(true) if folder => open.push(child),
                    Ok(true) => out.push(child),
                    Ok(false) => {}
                    Err(e) => found = Err(e),
                }
            }
        }
        self.scanning.set(false);
        out.sort();
        found.map(|()| out)
    }

    fn take(&self, rel: &str, found: &mut BTreeMap<String, &'static str>) -> Res<()> {
        if let Some(category) = self.category(rel)
            && self.allowed(rel, false)?
        {
            found.insert(rel.to_owned(), category);
        }
        Ok(())
    }

    fn scan_folder(&self, folder: &Path, rel: &str, found: &mut BTreeMap<String, &'static str>) -> Res<()> {
        let Ok(entries) = std::fs::read_dir(folder) else { return Ok(()) };
        for e in entries.flatten() {
            let child = format!("{rel}/{}", e.file_name().to_string_lossy());
            if !e.path().is_dir() {
                self.take(&child, found)?;
            } else if self.allowed(&child, true)? {
                self.scan_folder(&e.path(), &child, found)?;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- Markdown

/// Conservative YAML subset; unsupported values stay raw text. Returns the values and the first line after them.
pub fn metadata(lines: &[&str]) -> (Map<String, Value>, usize) {
    let mut result = Map::new();
    if lines.first().is_none_or(|l| strip(l) != "---") {
        return (result, 0);
    }
    let Some(close) = lines.iter().skip(1).position(|l| matches!(strip(l), "---" | "...")) else { return (result, 0) };
    for line in lines.iter().skip(1).take(close) {
        if let Some(m) = rx::start(&FRONT_KEY, line) {
            let raw = m.group_str(2);
            // An integer beyond 64 bits (a long number of a document) stays text: as a float it would lose digits.
            let whole = raw.bytes().all(|b| b == b'-' || b.is_ascii_digit());
            let value = pyjson::loads(raw).ok().filter(|v| !(whole && v.is_f64()));
            let value = value.unwrap_or_else(|| Value::from(raw.trim_matches(['"', '\''])));
            result.insert(m.group_str(1).to_owned(), value);
        }
    }
    (result, close + 2)
}

/// One chunk of a section, with the data of its section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: String,
    pub section_id: String,
    pub heading: String,
    pub hierarchy: Vec<String>,
    pub parent: String,
    pub anchor: String,
    /// First and last line, 1-based.
    pub start: usize,
    pub end: usize,
    pub order: usize,
    pub content: String,
}

/// A heading: `start` is the 0-based line; the chunks of its section are cut by `cut_sections`.
pub(crate) struct Boundary {
    pub start: usize,
    pub heading: String,
    pub hierarchy: Vec<String>,
    pub parent: String,
    pub section_id: String,
    pub anchor: String,
}

/// Disjoint chunks that cover every line from the first boundary on.
pub(crate) fn cut_sections(lines: &[&str], boundaries: Vec<Boundary>, chunk_lines: usize, structure: bool) -> Vec<Section> {
    let ends: Vec<usize> = boundaries.iter().skip(1).map(|b| b.start).chain([lines.len()]).collect();
    let mut out = Vec::new();
    for (b, end) in boundaries.into_iter().zip(ends) {
        let spans: Vec<(usize, usize, String)> = if structure {
            split_span(lines, b.start, end, chunk_lines).into_iter().map(|c| (c.start, c.stop, c.prefix)).collect()
        } else {
            let step = chunk_lines.max(1);
            (b.start..end).step_by(step).map(|s| (s, (s + step).min(end), String::new())).collect()
        };
        for (order, (start, stop, prefix)) in spans.into_iter().enumerate() {
            out.push(Section {
                id: ident!(b.section_id.as_str(), order),
                section_id: b.section_id.clone(),
                heading: b.heading.clone(),
                hierarchy: b.hierarchy.clone(),
                parent: b.parent.clone(),
                anchor: b.anchor.clone(),
                start: start + 1,
                end: stop,
                order,
                content: prefix + &lines.get(start..stop).unwrap_or_default().concat(),
            });
        }
    }
    out
}

/// Disjoint spans cover every original line, including frontmatter and fences. `structure`: tables / code blocks are kept
/// whole when they fit and long tables repeat their header.
pub fn markdown_sections(path: &str, text: &str, chunk_lines: usize, structure: bool) -> (Map<String, Value>, Vec<Section>) {
    let lines = splitlines(text, true);
    let (meta, front_end) = metadata(&lines);
    let mut boundaries: Vec<Boundary> = Vec::new();
    let mut stack: Vec<(usize, String, String)> = Vec::new();
    let mut open: Option<(char, usize)> = None;
    let mut occurrences: HashMap<Vec<String>, usize> = HashMap::new();
    let mut anchors: HashMap<String, usize> = HashMap::new();
    for (i, raw) in lines.iter().enumerate().skip(front_end) {
        let line = no_eol(raw);
        if let Some(f) = open {
            if closes(line, f) {
                open = None;
            }
            continue;
        }
        if let Some((c, n, _)) = fence(line) {
            open = Some((c, n));
            continue;
        }
        let Some(m) = rx::start(&HEADING, line) else { continue };
        let level = m.group_str(1).len();
        let heading = strip(&rx::cut(&CLOSING_HASHES, "", m.group_str(2))).to_owned();
        while stack.last().is_some_and(|s| s.0 >= level) {
            stack.pop();
        }
        let hierarchy: Vec<String> = stack.iter().map(|s| s.1.clone()).chain([heading.clone()]).collect();
        let occurrence = occurrences.entry(hierarchy.clone()).or_insert(0);
        let sid = ident!("section", path, hierarchy.clone(), *occurrence);
        *occurrence += 1;
        let base = slug(&heading);
        let n = anchors.entry(base.clone()).or_insert(0);
        let anchor = if *n == 0 { base } else { format!("{base}-{n}") };
        *n += 1;
        boundaries.push(Boundary {
            start: i,
            heading: heading.clone(),
            hierarchy,
            parent: stack.last().map_or_else(|| ident!("doc", path), |s| s.2.clone()),
            section_id: sid.clone(),
            anchor,
        });
        stack.push((level, heading, sid));
    }
    if boundaries.first().is_none_or(|b| b.start > 0) {
        let preamble = Boundary {
            start: 0,
            heading: "(preamble)".into(),
            hierarchy: Vec::new(),
            parent: ident!("doc", path),
            section_id: ident!("preamble", path),
            anchor: String::new(),
        };
        boundaries.insert(0, preamble);
    }
    (meta, cut_sections(&lines, boundaries, chunk_lines, structure))
}

// ---------------------------------------------------------------- store

const DDL: &str = "
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE files(path TEXT PRIMARY KEY, hash TEXT NOT NULL, bytes INTEGER, category TEXT,
 metadata TEXT NOT NULL, indexed_at TEXT NOT NULL);
CREATE TABLE sections(id TEXT PRIMARY KEY, section_id TEXT NOT NULL, path TEXT NOT NULL,
 heading TEXT, hierarchy TEXT, anchor TEXT, start INTEGER, end INTEGER, ordering INTEGER,
 content TEXT NOT NULL, normalized TEXT NOT NULL);
CREATE INDEX sections_path ON sections(path);
CREATE TABLE nodes(id TEXT PRIMARY KEY, type TEXT NOT NULL, label TEXT NOT NULL,
 path TEXT NOT NULL, start INTEGER, end INTEGER, heading TEXT, status TEXT NOT NULL,
 hash TEXT NOT NULL, metadata TEXT NOT NULL);
CREATE INDEX nodes_path ON nodes(path);
CREATE INDEX nodes_label ON nodes(label);
CREATE TABLE edges(id TEXT PRIMARY KEY, source TEXT NOT NULL, target TEXT NOT NULL,
 relation TEXT NOT NULL, origin TEXT NOT NULL, path TEXT NOT NULL, heading TEXT,
 start INTEGER, end INTEGER, evidence TEXT, hash TEXT NOT NULL, target_hash TEXT,
 state TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX edges_source ON edges(source,relation);
CREATE INDEX edges_target ON edges(target,relation);
CREATE TABLE refs(id TEXT PRIMARY KEY, source TEXT, path TEXT, target_path TEXT,
 anchor TEXT, relation TEXT, start INTEGER, end INTEGER, evidence TEXT, hash TEXT,
 written TEXT, resolution TEXT, candidates TEXT);
CREATE TABLE history(id INTEGER PRIMARY KEY, at TEXT, reason TEXT, path TEXT, snapshot TEXT);
CREATE TABLE proposals(id TEXT PRIMARY KEY, payload TEXT NOT NULL, decision TEXT NOT NULL,
 validation TEXT NOT NULL, reviewer TEXT, rationale TEXT, created_at TEXT, updated_at TEXT);
CREATE TABLE reviews(id INTEGER PRIMARY KEY, proposal_id TEXT, at TEXT, action TEXT,
 reviewer TEXT, rationale TEXT);
";

/// What the folded text of an index looks like. 2 = folded text and canonical number / date / unit tokens; 3 = kana keep
/// their marks (KB-E2), and the search tables hold the path of headings instead of the last heading.
pub const TEXT_FORMAT: &str = "3";
/// The rule for references that find nothing. 2 = only a link can be BROKEN; a path in backticks is a mention.
const LINK_RULES: &str = "2";

/// The mark an update leaves in the index: the rule and the time of that update.
pub fn link_mark(at: &str) -> String {
    format!("{LINK_RULES} {at}")
}

/// `last_indexed` as this engine wrote it.
pub const TEXT_AT: &str = "text_at";

/// Trigram row text: folded content plus one line of canonical number tokens, so a number written another way still finds
/// the section.
pub fn trigram_text(content: &str) -> String {
    let tokens: Vec<String> = vntext::numbers(content).into_iter().collect();
    let text = fold(content);
    if tokens.is_empty() { text } else { format!("{text}\n{}", tokens.join(" ")) }
}

const HEADING_JOIN: &str = " / ";

/// The headings above a section and its own, from the `hierarchy` column.
pub fn heading_path(hierarchy: &str) -> String {
    let list = pyjson::loads(hierarchy).unwrap_or_default();
    texts(&list).join(HEADING_JOIN)
}

fn configured(db: Connection) -> Res<Connection> {
    db.busy_timeout(Duration::from_secs(15))?;
    db.set_prepared_statement_cache_capacity(64);
    Ok(db)
}

/// A connection that cannot write.
pub fn connect_readonly(path: &Path) -> Res<Connection> {
    configured(Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?)
}

pub fn connect(path: &Path) -> Res<Connection> {
    configured(Connection::open(path)?)
}

/// `[dict(row) for row in db.execute(sql, params)]`.
pub fn query<P: Params>(db: &Connection, sql: &str, params: P) -> Res<Vec<Row>> {
    let mut stmt = db.prepare_cached(sql)?;
    let names: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    let mut rows = stmt.query(params)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut item = Row::new();
        for (i, name) in names.iter().enumerate() {
            let value = match row.get_ref(i)? {
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                ValueRef::Integer(n) => Value::from(n),
                ValueRef::Real(x) => pyjson::f64_value(x),
                ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t)),
            };
            item.insert(name.clone(), value);
        }
        out.push(item);
    }
    Ok(out)
}

/// A node to store; `heading` and `meta` as in the table.
pub struct Node<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub label: &'a str,
    pub path: &'a str,
    pub span: Option<(i64, i64)>,
    pub heading: &'a str,
    pub hash: &'a str,
    pub meta: Value,
    /// Status CONFIRMED, else CANDIDATE.
    pub confirmed: bool,
}

/// An edge to store.
pub struct Edge<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub relation: &'a str,
    pub path: &'a str,
    pub heading: &'a str,
    pub start: i64,
    pub end: i64,
    pub evidence: &'a str,
    pub hash: &'a str,
    pub state: &'a str,
    pub target_hash: Option<&'a str>,
}

/// A reference found in a source, resolved by `engine::resolve_refs`.
pub struct Ref<'a> {
    pub source: &'a str,
    pub path: &'a str,
    pub target_path: &'a str,
    pub anchor: &'a str,
    pub relation: &'a str,
    pub start: i64,
    pub end: i64,
    pub evidence: &'a str,
    pub hash: &'a str,
    pub written: Option<&'a str>,
    /// Ordered candidates of an `#include` (the first one in the index wins, C search order).
    pub order: Option<&'a [String]>,
}

pub struct Store {
    pub root: PathBuf,
    pub cfg: Cfg,
    pub scope: Scope,
    pub path: PathBuf,
    pub db: Connection,
    pub readonly: bool,
    pub has_fts: bool,
    pub fts: bool,
    pub has_tri: Cell<bool>,
    pub trigram: Cell<bool>,
    pub hash_cache: RefCell<HashMap<String, Option<String>>>,
    /// Pages of an imported pack whose code is not on this machine, by project.
    pub source_missing: RefCell<HashMap<Option<String>, bool>>,
    /// Sections left out since this was last set to 0.
    pub hidden: Cell<usize>,
    /// Glossary entries of this run.
    pub glossary: OnceCell<Rc<crate::retrieval::Entries>>,
}

impl Store {
    pub fn open(root: &Path, cfg: &Cfg, create: bool, readonly: bool) -> Res<Store> {
        let root = resolved(root);
        let path = safe_path(&root, INDEX)?;
        for suffix in ["-journal", "-wal", "-shm"] {
            safe_path(&root, &format!("{INDEX}{suffix}"))?;
        }
        let new_db = !path.exists();
        need(create || !new_db, "Index missing. Preview with init --dry-run, configure scope, then build")?;
        if create && let Some(folder) = path.parent() {
            private_folder(folder)?;
        }
        // Read-only commands open the index read-only (no journal, no accidental write).
        let readonly = readonly && !create;
        let db = if readonly { connect_readonly(&path)? } else { connect(&path)? };
        if new_db {
            private_file(&path)?;
        }
        db.execute_batch("PRAGMA foreign_keys=ON")?;
        let table = |name: &str| -> Res<bool> {
            Ok(!query(&db, "SELECT name FROM sqlite_master WHERE name=?", params![name])?.is_empty())
        };
        let fts_wanted = on(cfg, "fts_enabled");
        if !table("meta")? {
            need(create, "Index schema missing; restore a valid backup")?;
            db.execute_batch(DDL)?;
            let fts = fts_wanted
                && db
                    .execute_batch(
                        "CREATE VIRTUAL TABLE search_fts USING fts5(id UNINDEXED, heading, content, tokenize='unicode61 remove_diacritics 2')",
                    )
                    .is_ok();
            let mut stmt = db.prepare("INSERT OR REPLACE INTO meta VALUES (?,?)")?;
            stmt.execute(params!["schema", SCHEMA])?;
            stmt.execute(params!["fts", if fts { "true" } else { "false" }])?;
        }
        match getmeta(&db, "schema")? {
            Some(v) if v == SCHEMA => {}
            Some(v) if OLD_SCHEMAS.contains(&v.as_str()) => {
                return Err(KErr::q(format!(
                    "Index schema {v} is older than {SCHEMA}; run migrate --dry-run, then migrate (keeps proposals, reviews, history)"
                )));
            }
            _ => return Err(KErr::q("Unsupported index schema; preserve backup before migration")),
        }
        let has_fts = getmeta(&db, "fts")?.as_deref() == Some("true");
        let has_tri = table("search_tri")?;
        Ok(Store {
            scope: Scope::new(&root, cfg),
            root,
            cfg: cfg.clone(),
            path,
            readonly,
            has_fts,
            fts: has_fts && fts_wanted,
            has_tri: Cell::new(has_tri),
            trigram: Cell::new(has_tri && fts_wanted && on(cfg, "trigram_enabled")),
            hash_cache: RefCell::default(),
            source_missing: RefCell::default(),
            hidden: Cell::new(0),
            glossary: OnceCell::new(),
            db,
        })
    }

    /// `with store.db:` one transaction, rolled back on an error.
    pub fn tx<T>(&self, work: impl FnOnce() -> Res<T>) -> Res<T> {
        self.db.execute_batch("BEGIN")?;
        let result = work().and_then(|v| Ok(self.db.execute_batch("COMMIT").map(|()| v)?));
        if result.is_err() && !self.db.is_autocommit() {
            self.db.execute_batch("ROLLBACK")?;
        }
        result
    }

    /// Path indexes for the per-path deletes of every changed file, and the KB -> code line spans that `resolve_refs`
    /// rebuilds on every update. No schema change; created once by the next writer.
    pub fn ensure_indexes(&self) -> Res<()> {
        Ok(self.db.execute_batch(
            "CREATE INDEX IF NOT EXISTS edges_path ON edges(path);
             CREATE INDEX IF NOT EXISTS refs_path ON refs(path);
             CREATE TABLE IF NOT EXISTS code_spans(ref_id TEXT, source_path TEXT, target_path TEXT, start INTEGER, end INTEGER, target_hash TEXT);",
        )?)
    }

    /// Bring the text columns of an older index to this format, once: `sections.normalized` and both search tables. Creates
    /// the trigram table when it is missing.
    pub fn ensure_text_format(&self) -> Res<bool> {
        let wanted = on(&self.cfg, "fts_enabled") && on(&self.cfg, "trigram_enabled");
        let current = !self.old_text()?;
        // The Python engine writes its own number here and refills the table its way.
        let trigram = self.has_tri.get() && self.getmeta("trigram_format")?.as_deref() == Some(TEXT_FORMAT);
        if current && (trigram || !(wanted || self.has_tri.get())) {
            return Ok(false);
        }
        let create = "CREATE VIRTUAL TABLE search_tri USING fts5(id UNINDEXED, heading, content, tokenize='trigram')";
        // No trigram tokenizer: the substring fallback stays.
        let fill = self.has_tri.get() || wanted && self.db.execute_batch(create).is_ok();
        if fill {
            self.run("DELETE FROM search_tri", [])?;
        }
        if self.has_fts {
            self.run("DELETE FROM search_fts", [])?;
        }
        for sec in self.rows("SELECT id, hierarchy, content FROM sections", [])? {
            let (id, content, heading) = (s(&sec, "id"), &*notes::searchable(s(&sec, "content")), heading_path(s(&sec, "hierarchy")));
            self.run("UPDATE sections SET normalized=? WHERE id=?", params![fold(content), id])?;
            if self.has_fts {
                self.run("INSERT INTO search_fts VALUES (?,?,?)", params![id, heading, content])?;
            }
            if fill {
                self.run("INSERT INTO search_tri VALUES (?,?,?)", params![id, fold(&heading), trigram_text(content)])?;
            }
        }
        self.setmeta("text_format", TEXT_FORMAT)?;
        if fill {
            self.setmeta("trigram_format", TEXT_FORMAT)?;
            self.has_tri.set(true);
            self.trigram.set(wanted);
        }
        Ok(true)
    }

    /// True for an index of version 3.x, or one that the Python engine wrote to since: kana marks are lost in its text and
    /// headings stand without their parents. It still answers; one update brings it up to date.
    pub fn old_text(&self) -> Res<bool> {
        let differs = |key: &str| -> Res<Option<bool>> { Ok(self.getmeta(key)?.map(|v| v != TEXT_FORMAT)) };
        let other = self.getmeta(TEXT_AT)?.is_some_and(|at| self.getmeta("last_indexed").is_ok_and(|last| last.as_ref() != Some(&at)));
        Ok(other || differs("text_format")?.unwrap_or(true) || differs("trigram_format")?.unwrap_or(false))
    }

    /// True for an index from before 4.3 that holds a reference without a target: the engine then drew a BROKEN edge for
    /// a mere mention. One update brings it up to date; an index without such a reference asks for nothing. The time of
    /// the update stands in the mark, because an older program that updates the index later leaves the mark in place.
    pub fn old_links(&self) -> Res<bool> {
        let sql = "SELECT 1 AS n FROM refs WHERE relation='REFERENCES' AND resolution IN ('NOT_FOUND','ANCHOR_NOT_FOUND') LIMIT 1";
        let mark = self.getmeta("last_indexed")?.map(|at| link_mark(&at));
        Ok(self.getmeta("link_rules")? != mark && self.row(sql, [])?.is_some())
    }

    /// Sections that `skip_secrets` left out, in all files.
    pub fn hidden_sections(&self) -> Res<i64> {
        let sql = "SELECT coalesce(sum(json_extract(metadata, '$.qkb_hidden')), 0) AS n FROM files";
        Ok(self.row(sql, [])?.and_then(|r| int(&r, "n")).unwrap_or(0))
    }

    pub fn rows<P: Params>(&self, sql: &str, params: P) -> Res<Vec<Row>> {
        query(&self.db, sql, params)
    }

    /// The first row of a query.
    pub fn row<P: Params>(&self, sql: &str, params: P) -> Res<Option<Row>> {
        Ok(self.rows(sql, params)?.into_iter().next())
    }

    pub fn run<P: Params>(&self, sql: &str, params: P) -> Res<usize> {
        Ok(self.db.prepare_cached(sql)?.execute(params)?)
    }

    /// `SELECT count(*)` of a table.
    pub fn count(&self, table: &str) -> Res<i64> {
        Ok(self.db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?)
    }

    pub fn setmeta(&self, key: &str, value: &str) -> Res<()> {
        self.run("INSERT OR REPLACE INTO meta VALUES (?,?)", params![key, value]).map(|_| ())
    }

    pub fn getmeta(&self, key: &str) -> Res<Option<String>> {
        getmeta(&self.db, key)
    }

    /// The node with this ID.
    pub fn node_row(&self, id: &str) -> Res<Option<Row>> {
        self.row("SELECT * FROM nodes WHERE id=?", params![id])
    }

    /// Current SHA-256 of a source; `None` when it is not there.
    pub fn current_hash(&self, path: &str) -> Option<String> {
        if let Some(h) = self.hash_cache.borrow().get(path) {
            return h.clone();
        }
        let current = self.scope.load(path).ok().map(|r| r.hash);
        self.hash_cache.borrow_mut().insert(path.to_owned(), current.clone());
        current
    }

    pub fn source_status(&self, path: &str, expected_hash: &str) -> &'static str {
        match self.current_hash(path) {
            None => "BROKEN",
            Some(h) if h == expected_hash => "CURRENT",
            Some(_) => "STALE",
        }
    }

    pub fn node(&self, n: &Node<'_>) -> Res<()> {
        need(NODE_TYPES.contains(&n.kind) || n.kind == "IDENTIFIER", "Unsupported node type")?;
        let status = if n.confirmed { "CONFIRMED" } else { "CANDIDATE" };
        let (start, end) = (n.span.map(|x| x.0), n.span.map(|x| x.1));
        let values = params![n.id, n.kind, n.label, n.path, start, end, n.heading, status, n.hash, json_text(&n.meta)];
        self.run("INSERT OR REPLACE INTO nodes VALUES (?,?,?,?,?,?,?,?,?,?)", values).map(|_| ())
    }

    pub fn edge(&self, e: &Edge<'_>) -> Res<()> {
        need(REL_TYPES.contains(&e.relation), "Unsupported relationship type")?;
        let id = ident!("edge", e.source, e.target, e.relation, e.path, e.start);
        let at = now();
        let values = params![
            id, e.source, e.target, e.relation, "EXTRACTED", e.path, e.heading, e.start, e.end, e.evidence, e.hash, e.target_hash,
            e.state, at, at
        ];
        let sql = "INSERT INTO edges VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(id) DO UPDATE SET heading=excluded.heading,end=excluded.end,
            evidence=excluded.evidence,hash=excluded.hash,target_hash=excluded.target_hash,
            state=excluded.state,updated_at=excluded.updated_at";
        self.run(sql, values).map(|_| ())
    }

    pub fn reference(&self, r: &Ref<'_>) -> Res<()> {
        let id = ident!(r.source, r.target_path, r.anchor, r.start, r.relation);
        let order = r.order.filter(|o| !o.is_empty()).map(|o| json_text(&Value::from(o.to_vec())));
        let values = params![
            id, r.source, r.path, r.target_path, r.anchor, r.relation, r.start, r.end, r.evidence, r.hash, r.written,
            None::<String>, order
        ];
        self.run("INSERT OR REPLACE INTO refs VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)", values).map(|_| ())
    }

    pub fn add_history(&self, reason: &str, path: &str, snapshot: &Value) -> Res<()> {
        let sql = "INSERT INTO history(at,reason,path,snapshot) VALUES (?,?,?,?)";
        self.run(sql, params![now(), reason, path, json_text(snapshot)]).map(|_| ())
    }

    fn archive(&self, path: &str, reason: &str) -> Res<()> {
        // Candidate symbols of partial parsers (C++ declarations) and their CONTAINS edges are re-derived from the source on
        // every parse; they are counted, not copied, so a code file change does not bloat history.
        let nodes = self.rows("SELECT * FROM nodes WHERE path=?", params![path])?;
        let candidate = |n: &&Row| s(n, "type") == "CODE_SYMBOL" && s(n, "status") == "CANDIDATE";
        let candidates: HashSet<String> = nodes.iter().filter(candidate).map(|n| owned(n, "id")).collect();
        let edges = self.rows("SELECT * FROM edges WHERE path=?", params![path])?;
        let files = self.rows("SELECT * FROM files WHERE path=?", params![path])?;
        let keep = |rows: Vec<Row>, key: &str| -> Vec<Row> {
            rows.into_iter().filter(|r| !candidates.contains(s(r, key))).collect()
        };
        let mut snapshot = Map::new();
        snapshot.insert("file".into(), Value::from(files));
        snapshot.insert("nodes".into(), Value::from(keep(nodes, "id")));
        snapshot.insert("edges".into(), Value::from(keep(edges, "target")));
        if !candidates.is_empty() {
            snapshot.insert("candidate_symbols".into(), Value::from(candidates.len()));
        }
        self.add_history(reason, path, &Value::Object(snapshot))
    }

    pub fn remove_file(&self, path: &str, reason: &str) -> Res<()> {
        self.archive(path, reason)?;
        for (table, present) in [("search_fts", self.has_fts), ("search_tri", self.has_tri.get())] {
            if present {
                let sql = format!("DELETE FROM {table} WHERE id IN (SELECT id FROM sections WHERE path=?)");
                self.run(&sql, params![path])?;
            }
        }
        for table in ["files", "sections", "nodes", "edges", "refs"] {
            self.run(&format!("DELETE FROM {table} WHERE path=?"), params![path])?;
        }
        Ok(())
    }
}

fn getmeta(db: &Connection, key: &str) -> Res<Option<String>> {
    Ok(query(db, "SELECT value FROM meta WHERE key=?", params![key])?.first().map(|r| owned(r, "value")))
}

/// `mkdir(mode=0o700, parents=True, exist_ok=True)`: only the last folder is private, as in Python.
fn private_folder(folder: &Path) -> Res<()> {
    if folder.is_dir() {
        return Ok(());
    }
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg_attr(not(unix), allow(unused_variables, clippy::unnecessary_wraps))]
fn private_file(path: &Path) -> Res<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- extraction

/// `os.path.normpath(Path(path).parent / written)` with `/`.
pub fn beside(path: &str, written: &str) -> String {
    rx::normpath(&rx::join(&rx::parent(path), &slashes(written)))
}

/// Ordered resolver candidates; each is a repository-relative path in scope: relative to the writing file, from the
/// repository root, from each ancestor of the writing file up to its knowledge root, from each source root. A unique file
/// name needs the file list and is looked up in `engine::Resolver`.
pub fn candidate_paths(store: &Store, path: &str, written: &str) -> Vec<String> {
    let written = slashes(written);
    let mut parent = rx::parent(path);
    let mut tries = vec![rx::join(&parent, &written), written.clone()];
    let roots = strs(&store.cfg, "knowledge_paths").into_iter().map(bare);
    let root = roots.into_iter().find(|r| path.strip_prefix(r.as_str()).is_some_and(|rest| rest.starts_with('/')));
    while root.as_ref().is_some_and(|r| *r != parent) && parent != "." {
        parent = rx::parent(&parent);
        tries.push(rx::join(&parent, &written));
    }
    tries.extend(strs(&store.cfg, "source_paths").into_iter().map(|src| rx::join(&slashes(src), &written)));
    let mut out = Vec::new();
    for candidate in tries {
        let rel = rx::normpath(&candidate);
        if safe_path(&store.root, &rel).is_ok() && store.scope.category(&rel).is_some() {
            push_new(&mut out, rel);
        }
    }
    out
}

/// `urllib.parse.unquote`: percent-encoded UTF-8 local file names.
pub fn decode_link(value: &str) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let Some((b, tail)) = rest.split_first() {
        let hex = tail.get(..2).and_then(|h| std::str::from_utf8(h).ok()).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()).filter(|_| *b == b'%') {
            Some(v) => {
                out.push(v);
                rest = tail.get(2..).unwrap_or_default();
            }
            None => {
                out.push(*b);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The byte ranges of the code spans of a line: a run of backticks up to the next run of the same length. A backtick
/// after a backslash opens nothing; inside a code span the backslash is plain text.
fn code_spans(line: &str) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, _) in line.match_indices('`') {
        match runs.last_mut() {
            Some(run) if run.1 == i => run.1 = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    let (mut out, mut rest) = (Vec::new(), runs.as_slice());
    while let Some((run, tail)) = rest.split_first() {
        rest = tail;
        let escaped = line.bytes().take(run.0).rev().take_while(|b| *b == b'\\').count() % 2;
        let open = run.0 + escaped;
        if let Some(at) = tail.iter().position(|close| open < run.1 && close.1 - close.0 == run.1 - open) {
            out.extend(tail.get(at).map(|close| (open, close.1)));
            rest = tail.get(at + 1..).unwrap_or_default();
        }
    }
    out
}

/// True when the line of a reference in the page `path` holds a Markdown link to the same file and `anchor`. False: the
/// path only stands in backticks (or in a link that is itself shown as code), so it is a mention, and a mention cannot be
/// broken. A line keeps one reference per file, so the link may be written in another way (`./a.md`) than `written`.
pub fn is_link(line: &str, path: &str, written: &str, anchor: &str) -> bool {
    let code = code_spans(line);
    let file = beside(path, written);
    // a code span inside the link text is fine; one that covers an end of the link makes it code
    let shown = |at: usize| code.iter().any(|(from, to)| *from < at && at < *to);
    rx::all(&LINK, line).iter().filter(|m| !shown(m.start()) && !shown(m.end())).any(|m| {
        let link = decode_link(m.group(1).or(m.group(2)).unwrap_or(""));
        let (to, part) = link.split_once('#').unwrap_or((&link, ""));
        part == anchor && (to == written || beside(path, to) == file)
    })
}

/// `str(value)`.
fn text_of(v: &Value) -> String {
    v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned)
}

/// The page being read, for the reference rows of its lines.
struct Page<'a> {
    /// Lines that held a secret (`skip_secrets`): their sections are not searchable.
    hidden: &'a [usize],
    store: &'a Store,
    path: &'a str,
    hash: &'a str,
}

impl Page<'_> {
    fn reference(&self, line: (i64, &str), source: &str, relation: &str, target: &str, anchor: &str, written: Option<&str>) -> Res<()> {
        self.store.reference(&Ref {
            source,
            path: self.path,
            target_path: target,
            anchor,
            relation,
            start: line.0,
            end: line.0,
            evidence: line.1,
            hash: self.hash,
            written,
            order: None,
        })
    }

    fn contains(&self, parent: &str, child: &str, heading: &str, line: i64, evidence: &str) -> Res<()> {
        self.link("CONTAINS", parent, child, heading, line, evidence)
    }

    fn link(&self, relation: &str, source: &str, target: &str, heading: &str, line: i64, evidence: &str) -> Res<()> {
        self.store.edge(&Edge {
            source,
            target,
            relation,
            path: self.path,
            heading,
            start: line,
            end: line,
            evidence,
            hash: self.hash,
            state: "CURRENT",
            target_hash: None,
        })
    }

    /// The row of a section and its search rows.
    fn searchable(&self, sec: &Section, hierarchy: &str) -> Res<()> {
        let store = self.store;
        let text = notes::searchable(&sec.content);
        store.run(
            "INSERT INTO sections VALUES (?,?,?,?,?,?,?,?,?,?,?)",
            params![
                sec.id, sec.section_id, self.path, sec.heading, hierarchy, sec.anchor, line_no(sec.start), line_no(sec.end),
                line_no(sec.order), sec.content, fold(&text)
            ],
        )?;
        let heading = sec.hierarchy.join(HEADING_JOIN);
        if store.has_fts {
            store.run("INSERT INTO search_fts VALUES (?,?,?)", params![sec.id, heading, text])?;
        }
        if store.has_tri.get() {
            let row = params![sec.id, fold(&heading), trigram_text(&text)];
            store.run("INSERT INTO search_tri VALUES (?,?,?)", row)?;
        }
        Ok(())
    }

    /// Sections, their search rows, nodes and structure edges.
    fn sections(&self, sections: &[Section]) -> Res<()> {
        let (store, path) = (self.store, self.path);
        let mut last: HashMap<&str, usize> = HashMap::new();
        for sec in sections {
            let end = last.entry(&sec.section_id).or_insert(0);
            *end = sec.end.max(*end);
        }
        for sec in sections {
            let hierarchy = Value::from(sec.hierarchy.clone());
            let start = line_no(sec.start);
            if self.hidden.iter().any(|n| (sec.start..=sec.end).contains(n)) {
                store.hidden.set(store.hidden.get() + 1);
            } else {
                self.searchable(sec, &json_text(&hierarchy))?;
            }
            let Some(last) = last.remove(sec.section_id.as_str()) else { continue };
            store.node(&Node {
                id: &sec.section_id,
                kind: "SECTION",
                label: &sec.heading,
                path,
                span: Some((start, line_no(last))),
                heading: &sec.heading,
                hash: self.hash,
                meta: obj! {"hierarchy" => hierarchy, "anchor" => sec.anchor.as_str()},
                confirmed: true,
            })?;
            let first_line = splitlines(&sec.content, false).first().copied().unwrap_or("").to_owned();
            self.contains(&sec.parent, &sec.section_id, &sec.heading, start, &first_line)?;
        }
        Ok(())
    }

    /// ID definitions (node + AFFECTS references) and mentions (MENTIONS references).
    fn ids(&self, line: (i64, &str), section: &str, compiled: &idlinks::Compiled) -> Res<()> {
        let (number, text) = line;
        let defined = idlinks::definition(text, compiled);
        if let Some((value, kind)) = &defined {
            let node_id = ident!("id", kind.as_str(), value.as_str(), self.path);
            let mut meta = Map::new();
            meta.insert("kind".into(), Value::from(kind.as_str()));
            meta.insert("struck".into(), Value::from(idlinks::is_struck(text, value)));
            if let Some(labels) = self.store.cfg.get("issue_fields").and_then(Value::as_object) {
                meta.extend(idlinks::fields(text, labels));
            }
            meta.shift_remove("affects");
            self.store.node(&Node {
                id: &node_id,
                kind: if kind == "issue" { "ISSUE" } else { "IDENTIFIER" },
                label: value,
                path: self.path,
                span: Some((number, number)),
                heading: slice(strip(text), 0, Some(200)),
                hash: self.hash,
                meta: Value::Object(meta),
                confirmed: true,
            })?;
            self.contains(section, &node_id, value, number, text)?;
            for written in idlinks::affected_paths(text) {
                self.reference(line, &node_id, "AFFECTS", &beside(self.path, &written), "", Some(&written))?;
            }
        }
        for (value, _) in idlinks::find_ids(text, compiled) {
            if defined.as_ref().is_none_or(|d| d.0 != value) {
                self.reference(line, section, "MENTIONS", "", &value, Some(&value))?;
            }
        }
        Ok(())
    }

    /// One Markdown link or backtick path. False: a pattern, placeholder or prose, not a file reference.
    fn page_link(&self, line: (i64, &str), source: &str, link: &str, backtick: bool) -> Res<bool> {
        if rx::hit(&idlinks::SCHEME, link) || link.starts_with("//") {
            return Ok(true);
        }
        let decoded = decode_link(link);
        let (target, anchor) = decoded.split_once('#').unwrap_or((&decoded, ""));
        if target.is_empty() {
            self.reference(line, source, "REFERENCES", self.path, anchor, None)?;
            return Ok(true);
        }
        // Backtick text with spaces / patterns / placeholders is prose; an explicit Markdown link may contain spaces
        // (<a b.md>) and is only skipped for glob patterns.
        if rx::hit(if backtick { &NOT_A_PATH } else { &GLOB_CHARS }, target) {
            return Ok(false);
        }
        // The relative path is the default target (a bare code name: from the root). The written text is kept so that
        // engine::resolve_refs can apply the ordered resolver on every update.
        let (store, scope) = (self.store, &self.store.scope);
        let mut target_path = beside(self.path, target);
        if backtick && scope.category(&target_path).is_none() && scope.category(target).is_some() {
            target_path = target.to_owned();
        }
        if safe_path(&store.root, &target_path).is_err() || scope.category(&target_path).is_none() {
            let mut found = candidate_paths(store, self.path, target).into_iter();
            match found.find(|c| store.root.join(c).is_file()) {
                Some(existing) => target_path = existing,
                None => return Ok(true), // outside every configured path
            }
        }
        self.reference(line, source, "REFERENCES", &target_path, anchor, Some(target))?;
        Ok(true)
    }
}

/// A Markdown or text file: sections, nodes, links. `text` has no secrets left; `hidden` = the lines that held one. Returns
/// the metadata of its `files` row.
pub fn extract_markdown(store: &Store, path: &str, text: &str, hash: &str, hidden: &[usize]) -> Res<Map<String, Value>> {
    let chunk_lines = size(&store.cfg, "chunk_lines");
    let text_file = TEXT_FORMATS.contains(&rx::suffix_fold(path).as_str());
    let text = &*notes::without_block(text);
    let lines = splitlines(text, false);
    let (mut meta, sections) = if text_file {
        textformats::text_sections(path, text, chunk_lines)
    } else {
        markdown_sections(path, text, chunk_lines, s(&store.cfg, "chunk_mode") == "structure")
    };
    let page = Page { hidden, store, path, hash };
    let doc = ident!("doc", path);
    let title = meta.get("title").filter(|t| truthy(t)).map(text_of);
    let title = title.or_else(|| sections.iter().find(|x| !x.hierarchy.is_empty()).map(|x| x.heading.clone()));
    let title = title.unwrap_or_else(|| rx::stem(path).to_owned());
    store.node(&Node {
        id: &doc,
        kind: "DOCUMENT",
        label: &title,
        path,
        span: (!lines.is_empty()).then(|| (1, line_no(lines.len()))),
        heading: "",
        hash,
        meta: Value::Object(meta.clone()),
        confirmed: true,
    })?;
    let module = rx::parent(path);
    let module_id = ident!("module", module.as_str(), path); // source-backed grouping per document
    store.node(&Node {
        id: &module_id,
        kind: "MODULE",
        label: &module,
        path,
        span: (!lines.is_empty()).then_some((1, 1)),
        heading: "",
        hash,
        meta: obj! {"grouping" => "directory", "business_identity" => "unknown"},
        confirmed: false,
    })?;
    if let Some(first) = lines.first() {
        page.contains(&module_id, &doc, "", 1, first)?;
    }
    page.sections(&sections)?;
    // History documents (history_paths) stay searchable but create no reference edges.
    let history = store.scope.is_history(path);
    if history {
        meta.insert("qkb_history".into(), Value::Bool(true));
    }
    let id_patterns = idlinks::compile_patterns(&store.cfg)?;
    // Code aliases = configuration, `alias` = `path` lines of this page (this page only), and the aliases of an imported
    // data pack for the pages of that pack's project.
    let (mut files, mut dirs) = (Aliases::new(), Aliases::new());
    let configured = store.cfg.get("code_aliases").and_then(Value::as_object).into_iter().flatten();
    for (alias, target) in configured.filter_map(|(k, v)| Some((k, v.as_str()?))) {
        set_alias(if alias.ends_with('/') { &mut dirs } else { &mut files }, alias.clone(), target.to_owned());
    }
    for (alias, target) in packs::of_project(&store.cfg, store.scope.project(path).as_deref()).map_or_else(Vec::new, |p| p.code_aliases) {
        let list = if alias.ends_with('/') { &mut dirs } else { &mut files };
        if !list.iter().any(|(k, _)| *k == alias) {
            list.push((alias, target));
        }
    }
    for (alias, target) in lines.iter().flat_map(|l| codelinks::alias_declarations(l)) {
        set_alias(if alias.ends_with('/') { &mut dirs } else { &mut files }, alias, target);
    }
    // Links inside code fences are ignored, but stay verbatim in the stored spans. History documents and text files create
    // no reference edges.
    let mut skipped = 0;
    let mut open: Option<(char, usize)> = None;
    let linked = if history || text_file { &[][..] } else { &lines[..] };
    for (i, line) in linked.iter().enumerate() {
        if let Some(f) = open {
            if closes(line, f) {
                open = None;
            }
            continue;
        }
        if let Some((c, n, _)) = fence(line) {
            open = Some((c, n));
            continue;
        }
        let number = i + 1;
        let source = sections.iter().find(|x| x.start <= number && number <= x.end).map_or(&doc, |x| &x.section_id);
        let at = (line_no(number), *line);
        if !id_patterns.is_empty() {
            page.ids(at, source, &id_patterns)?;
        }
        for m in rx::all(&LINK, line) {
            let link = m.group(1).or(m.group(2)).unwrap_or("");
            skipped += usize::from(!page.page_link(at, source, link, false)?);
        }
        // Backtick path references are references, never inferred dependencies; `is_link` tells them from links later.
        for m in rx::all(&codelinks::BACKTICK, line) {
            if rx::hit(&MD_PATH, m.group_str(1)) {
                skipped += usize::from(!page.page_link(at, source, m.group_str(1), true)?);
            }
        }
        // KB -> code references: never dropped at extraction (the resolver decides; no edge when unresolved). The written
        // line span is kept as anchor "L<start>[-<end>]" ("L" = no span). Alias lines create no reference.
        if codelinks::alias_declarations(line).is_empty() {
            for code in codelinks::code_refs(line) {
                let written = codelinks::expand_aliases(&code.written, &files, &dirs).into_iter().next().unwrap_or(code.written);
                let anchor = match code.span {
                    None => "L".to_owned(),
                    Some((a, b)) if a == b => format!("L{a}"),
                    Some((a, b)) => format!("L{a}-{b}"),
                };
                page.reference(at, source, "REFERENCES", &beside(path, &written), &anchor, Some(&written))?;
            }
        }
    }
    if skipped > 0 {
        meta.insert("qkb_skipped_refs".into(), Value::from(skipped));
    }
    declared(&page, &doc, &lines, &meta)?;
    Ok(meta)
}

/// Explicit metadata, encoded as JSON values inside the frontmatter: `qkb_entities`, `supersedes`.
fn declared(page: &Page<'_>, doc: &str, lines: &[&str], meta: &Map<String, Value>) -> Res<()> {
    let line_of = |key: &str| {
        let i = lines.iter().position(|l| l.starts_with(key)).unwrap_or(0);
        (line_no(i + 1), lines.get(i).copied().unwrap_or(""))
    };
    for entity in meta.get("qkb_entities").and_then(Value::as_array).into_iter().flatten() {
        let field = |key: &str| entity.get(key).and_then(Value::as_str);
        let (Some(kind), Some(name)) = (field("type"), field("name")) else { continue };
        if !NODE_TYPES.contains(&kind) && kind != "IDENTIFIER" {
            continue;
        }
        let id = ident!("entity", page.path, kind, name);
        let (row, text) = line_of("qkb_entities:");
        page.store.node(&Node {
            id: &id,
            kind,
            label: name,
            path: page.path,
            span: Some((row, row)),
            heading: "frontmatter",
            hash: page.hash,
            meta: obj! {"declaration" => "explicit metadata"},
            confirmed: true,
        })?;
        page.link("DOCUMENTS", doc, &id, "frontmatter", row, text)?;
    }
    let targets = match meta.get("supersedes") {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(list) => texts(list),
        None => Vec::new(),
    };
    for target in targets {
        let target = beside(page.path, target);
        if page.store.scope.category(&target).is_some() {
            page.reference(line_of("supersedes:"), doc, "SUPERSEDES", &target, "", None)?;
        }
    }
    Ok(())
}

/// Code files through the parser interface: one parser per language, same result shape. Symbols become CODE_SYMBOL nodes
/// (CONFIRMED for FULL coverage, CANDIDATE for PARTIAL); imports / includes become IMPORTS references resolved against the
/// index later. No call is ever extracted.
pub fn extract_code(store: &Store, path: &str, text: &str, hash: &str, hidden: &[usize]) -> Res<Map<String, Value>> {
    let file_id = ident!("doc", path);
    let lines = splitlines(text, false);
    store.node(&Node {
        id: &file_id,
        kind: "CODE_FILE",
        label: path,
        path,
        span: Some((1, line_no(lines.len()))),
        heading: "",
        hash,
        meta: obj! {},
        confirmed: true,
    })?;
    let (sources, includes) = (strs(&store.cfg, "source_paths"), strs(&store.cfg, "cpp_include_paths"));
    let result = parsers::parse(path, text, Options { source_paths: &sources, include_paths: &includes });
    let page = Page { hidden, store, path, hash };
    let mut ids: HashMap<&str, String> = HashMap::new();
    let mut occurrences: HashMap<&str, usize> = HashMap::new();
    for sym in &result.symbols {
        let label = sym.name.as_str();
        let order = occurrences.entry(label).or_insert(0);
        let id = ident!("symbol", path, label, *order);
        *order += 1;
        let start = line_no(sym.start);
        store.node(&Node {
            id: &id,
            kind: "CODE_SYMBOL",
            label,
            path,
            span: Some((start, line_no(sym.end))),
            heading: label,
            hash,
            meta: if result.language == "python" {
                obj! {"ast_type" => sym.kind.as_str()}
            } else {
                obj! {"kind" => sym.kind.as_str(), "coverage" => result.coverage, "relation_basis" => "static text"}
            },
            confirmed: result.coverage == "FULL",
        })?;
        let parent = sym.parent.as_deref().and_then(|p| ids.get(p)).unwrap_or(&file_id);
        let evidence = sym.start.checked_sub(1).and_then(|i| lines.get(i)).copied().unwrap_or("");
        page.contains(parent, &id, label, start, evidence)?;
        ids.entry(label).or_insert(id);
    }
    for r in &result.references {
        let mut kept: Vec<&String> = r.candidates.iter().filter(|c| store.scope.category(c).is_some()).collect();
        if r.include && kept.is_empty() {
            kept.extend(r.candidates.first()); // kept for the unresolved-include count; no edge is created for it
        }
        for candidate in kept {
            store.reference(&Ref {
                source: &file_id,
                path,
                target_path: candidate,
                anchor: "",
                relation: "IMPORTS",
                start: line_no(r.start),
                end: line_no(r.end),
                evidence: &r.evidence,
                hash,
                written: Some(&r.written),
                order: r.include.then_some(&r.candidates),
            })?;
        }
    }
    let mut meta = Map::new();
    if result.language != "python" && result.coverage == "FILE_ONLY" {
        meta.insert("parser".into(), Value::from("file-only"));
        meta.insert("symbol_coverage".into(), Value::from("UNVERIFIED"));
    } else {
        meta.insert("parser".into(), Value::from(result.parser));
        meta.extend(result.meta);
    }
    meta.insert("language".into(), Value::from(result.language));
    meta.insert("coverage".into(), Value::from(result.coverage));
    Ok(meta)
}

/// At most `width` characters, an ellipsis in place of the rest: `text[:width-1].rstrip() + "…"`.
pub fn shorten_line(text: &str, width: usize) -> String {
    if len(text) <= width {
        return text.to_owned();
    }
    let kept = isize::try_from(width).unwrap_or(isize::MAX) - 1;
    format!("{}…", rstrip(slice(text, 0, Some(kept))))
}
