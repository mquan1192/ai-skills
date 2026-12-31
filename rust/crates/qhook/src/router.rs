//! Port of shared/aiskills/auto.py @e945067778bf: the q-core router (`q hook`), the switches (`q auto`) and
//! `q selftest`. One quiet reminder line per turn that names the right /plugin:skill.
//!
//! Items (number = priority, the smallest wins, one line per turn at most): 1 kb-first, 2 debug, 3 writing-prompt,
//! 4 figure, 5 review, 6 writing-file, 7 code-check, 8 kb-fresh, 9 context, 10 plugin-hint (module `hint`; its project
//! switch is in `.qkit.json`), 11 lang-rules (module `lang`; at session start or after a tool call).
//! 12 skill-hint (module `skills`) is no reminder: the first file of a kind brings the whole text of the typed skill
//! for it, next to the line of the event and in sub-agents too. 13 kb-code (module `kb_code`): a code file was opened that
//! the KB warns about or that many files use; it goes before lang-rules, which can wait for the next file.
//! Switches: `~/.claude/qkit.auto.json` and `<project>/.claude/qkit.auto.json` (old name `ai-skills.auto.json` read while
//! the new file is missing); an item runs only when no scope says false ("off wins").
//! State: `<claude home>/qkit/state/<hash>.json`, last 50 sessions: item keys, times, session ids, plugin names, turn
//! counters and the code files that item 13 named, never a prompt. A lock file per event keeps a second process for the same event silent.
//! Never blocks a tool, never calls the network, never prints or stores the prompt; any error = no output, exit 0.

mod hint;
mod kb_code;
mod lang;
mod skills;
mod typed;

pub use skills::brought;
pub use typed::typed_text;

use crate::chain;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::config::{self, Style};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::{Re, flags};
use qlib::time::Clock;
use qlib::{fs as qfs, hash, num, obj, out, re_static, text};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Obj = Map<String, Value>;

const RULES_JSON: &str = include_str!("data/auto.rules.json");
/// "Decided by" of an item that no switch file names.
const DEFAULT: &str = "default";
const SWITCH_FILE: &str = "qkit.auto.json";
/// Name before 3.1.0.
const OLD_SWITCH_FILE: &str = "ai-skills.auto.json";
const TIMEOUT: f64 = 2.0;
const KEEP_SESSIONS: usize = 50;
const MAX_LINE: usize = 200;
const INSTALL_RECORD: &str = "install-record.json";
const FOLDER_STATES: [(&str, &str); 4] =
    [(".qkb", "q-kb"), (".workflow", "q-flow"), (".design", "q-design"), (".writing-style", "q-write")];
const LOCK_TTL: f64 = 10.0;
pub const SCOPES: [&str; 2] = ["user", "project"];
/// The plugin whose hooks.json runs the router for every event.
pub const ROUTER: &str = "q-core";
pub const EVENTS: [&str; 4] = ["SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure"];
pub const EDIT_TOOLS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
pub const SHELL_TOOLS: [&str; 2] = ["Bash", "PowerShell"];
const FRESH_SECONDS: f64 = 300.0;
const MAX_COMMAND: usize = 20000;
const MAX_MATCH_TEXT: isize = 4000;
const TAIL_BYTES: u64 = 262_144;

struct Item {
    n: i64,
    key: &'static str,
    plugin: &'static str,
    needs_kb: bool,
}

const fn item(n: i64, key: &'static str, plugin: &'static str, needs_kb: bool) -> Item {
    Item { n, key, plugin, needs_kb }
}

const ITEMS: [Item; 13] = [
    item(1, "kb-first", "q-kb", true),
    item(2, "debug", "q-code", false),
    item(3, "writing-prompt", "q-write", false),
    item(4, "figure", "q-design", false),
    item(5, "review", "q-review", false),
    item(6, "writing-file", "q-write", false),
    item(7, "code-check", "q-code", false),
    item(8, "kb-fresh", "q-kb", true),
    item(9, "context", "q-flow", false),
    item(10, hint::KEY, "", false), // belongs to no plugin: the router itself
    item(11, lang::KEY, "q-code", false),
    item(12, skills::KEY, "", false),
    item(13, kb_code::KEY, "q-kb", false), // the index itself is the sign of a KB
];

/// Items that run only when a switch file turns them on: on requests that nobody had seen, fewer than 90 % of their lines
/// named the right skill (24/12/2026).
const ASLEEP: [&str; 2] = ["kb-first", "review"];

/// The item keys, in the order of `ITEMS`.
pub fn keys() -> Vec<&'static str> {
    ITEMS.iter().map(|i| i.key).collect()
}

/// The plugins that own an item.
pub fn reminder_plugins() -> BTreeSet<&'static str> {
    ITEMS.iter().map(|i| i.plugin).filter(|p| !p.is_empty()).collect()
}

re_static!(WORD_CHAR, r"\w");
re_static!(EXIT_CODE, r"exit code\s+(\d+)", flags::I);

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> [&'static qlib::re::StaticRe; 8] {
    let ([name, runs, remark, write, written], [risk]) = (skills::statics(), kb_code::statics());
    [&WORD_CHAR, &EXIT_CODE, name, runs, remark, write, written, risk]
}

// ---------------------------------------------------------------- small helpers

static NULL: Value = Value::Null;

/// Nested lookup; a missing key gives JSON null.
pub fn jget<'a>(v: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().try_fold(v, |v, k| v.get(*k)).unwrap_or(&NULL)
}

/// The strings of a JSON list.
pub fn strs(v: &Value) -> Vec<&str> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_str).collect())
}

/// `e.setdefault(key, {})`; a value of another type is replaced.
pub fn sub_map<'a>(e: &'a mut Obj, key: &str) -> Option<&'a mut Obj> {
    let v = e.entry(key.to_owned()).or_insert_with(|| Value::Object(Map::new()));
    if !v.is_object() {
        *v = Value::Object(Map::new());
    }
    v.as_object_mut()
}

/// `int(value or 0)`; anything that is no number counts as 0.
pub fn int_of(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().unwrap_or_else(|| n.as_f64().map_or(0, num::trunc)),
        Some(Value::String(s)) => text::py_int(s).unwrap_or(0),
        Some(Value::Bool(true)) => 1,
        _ => 0,
    }
}

pub fn py_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(v) => pyjson::repr(v),
        None => "None".into(),
    }
}

pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|s| !s.is_empty())
}

pub fn now() -> f64 {
    Clock::system().time()
}

pub fn mtime(path: &Path) -> Option<f64> {
    let t = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    epoch(t)
}

fn epoch(t: SystemTime) -> Option<f64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs_f64())
}

/// `os.listdir`; an unreadable folder is empty.
pub fn list_dir(path: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(path) else { return Vec::new() };
    rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

fn norm(s: &str) -> String {
    text::casefold(&text::nfc(s))
}

pub fn sha(s: &str, n: usize) -> String {
    hash::sha256_hex(s.as_bytes()).chars().take(n).collect()
}

pub fn rules() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| pyjson::loads(RULES_JSON).unwrap_or(Value::Null))
}

pub fn claude_home() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join("qhook-test-no-claude-home"); // unit tests never read the user's own switches
    }
    env("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::home_dir().unwrap_or_else(|| PathBuf::from("~")).join(".claude"))
}

fn state_folder() -> PathBuf {
    // AI_SKILLS_STATE_DIR (same variable as the 2.2 hooks) keeps eval and test runs out of the real Claude home
    env("AI_SKILLS_STATE_DIR").map(PathBuf::from).unwrap_or_else(|| claude_home().join("qkit").join("state"))
}

/// The switch file of a scope: where on / off write.
fn switch_path(scope: &str, project: &Path) -> PathBuf {
    if scope == "user" { claude_home().join(SWITCH_FILE) } else { project.join(".claude").join(SWITCH_FILE) }
}

/// The switch file to read: the old name while the new file is missing.
pub fn switch_source(scope: &str, project: &Path) -> PathBuf {
    let path = switch_path(scope, project);
    let old = path.with_file_name(OLD_SWITCH_FILE);
    if !path.is_file() && old.is_file() { old } else { path }
}

fn is_cjk(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff66}'..='\u{ff9f}'))
}

/// `\w` for one character.
pub fn is_word(c: char) -> bool {
    let mut b = [0u8; 4];
    c.is_ascii_alphanumeric() || WORD_CHAR.get().is_some_and(|r| r.is_match(c.encode_utf8(&mut b)))
}

/// How a keyword must end and what may stand next to it.
#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    /// `(?<![\w-])…(?![\w-])` (auto.py)
    Router,
    /// Like `Router`, but a kana beside a Latin word blocks too: for words as short as `auto` and `kb`
    Apart,
    /// `(?<!\w)…(?:s|es)?(?!\w)` (style_remind.py; the plural only after an ASCII keyword)
    Style,
}

impl Edge {
    /// May `c` not stand next to `own`, the outer character of the keyword? In Japanese no space stands between a kana
    /// and a Latin word: `HTMLで` holds the word `html`.
    fn blocks(self, c: char, own: Option<char>) -> bool {
        let japanese = || own.is_some_and(|o| o.is_ascii()) && is_cjk(c.encode_utf8(&mut [0; 4]));
        is_word(c) && !(self == Edge::Router && japanese()) || self != Edge::Style && c == '-'
    }
}

/// Byte length of the match of `parts` joined by `\s+` at the start of `s`.
fn match_parts(s: &str, parts: &[&str]) -> Option<usize> {
    let mut rest = s;
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            let cut = text::lstrip(rest);
            if cut.len() == rest.len() {
                return None;
            }
            rest = cut;
        }
        rest = rest.strip_prefix(part)?;
    }
    Some(s.len() - rest.len())
}

/// One keyword in a normalised text: whole words (CJK: as text). Same result as the pattern `keyword_pattern` of
/// auto.py builds, without compiling about 150 patterns per prompt.
fn has_keyword(low: &str, keyword: &str, edge: Edge) -> bool {
    find_keyword(low, 0, &norm(keyword), edge, edge == Edge::Style).is_some()
}

/// Start and end of the first match at or after `from`. `plural`: an ASCII keyword may end in `s` or `es`.
fn find_keyword(low: &str, mut from: usize, k: &str, edge: Edge, plural: bool) -> Option<(usize, usize)> {
    let k = text::strip(k);
    if k.is_empty() {
        return None;
    }
    if is_cjk(k) {
        return low.get(from..)?.find(k).map(|i| (from + i, from + i + k.len()));
    }
    let parts = text::split_ws(k);
    let first = parts.first()?;
    let latin = k.len() > 1 && !k.ends_with(' ') && k.chars().all(|c| c.is_ascii_lowercase() || c == ' ');
    let tails: &[&str] = if plural && latin { &["s", "es", ""] } else { &[""] };
    let free = |rest: &str| {
        let after = |t: &&&str| rest.strip_prefix(**t).is_some_and(|r| !r.chars().next().is_some_and(|c| edge.blocks(c, k.chars().next_back())));
        tails.iter().find(after).map(|t| t.len())
    };
    while let Some(at) = low.get(from..).and_then(|s| s.find(first)).map(|i| i + from) {
        let (head, tail) = low.split_at(at);
        if !head.chars().next_back().is_some_and(|c| edge.blocks(c, k.chars().next()))
            && let Some(len) = match_parts(tail, &parts)
            && let Some(more) = tail.get(len..).and_then(free)
        {
            return Some((at, at + len + more));
        }
        from = at + tail.chars().next().map_or(1, char::len_utf8);
    }
    None
}

pub fn has_word(s: &str, words: &[&str]) -> bool {
    has_word_at(s, words, Edge::Router)
}

pub fn has_word_at(s: &str, words: &[&str], edge: Edge) -> bool {
    let low = norm(s);
    words.iter().any(|w| has_keyword(&low, w, edge))
}

fn keywords(path: &[&str]) -> Vec<&'static str> {
    strs(jget(jget(rules(), &["keywords"]), path))
}

/// `os.path.splitext(path)[1].lower()`: leading dots of the name are no extension.
pub fn ext_of(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("");
    let body = name.trim_start_matches('.');
    body.rfind('.').and_then(|i| body.get(i..)).unwrap_or("").to_lowercase()
}

/// `datetime.fromtimestamp(ts).astimezone().isoformat(timespec="seconds")`.
fn local_iso(ts: f64) -> String {
    qlib::time::from_timestamp(ts).whole_seconds().isoformat()
}

// ---------------------------------------------------------------- switches

/// `(dict, warning)`. A missing file -> `({}, None)`; a broken file -> `({}, text)`: both count as "nothing switched".
fn read_switch(path: &Path) -> (Obj, Option<String>) {
    let (data, why) = config::read_json(path);
    (data.unwrap_or_default(), why)
}

pub struct Effective {
    pub enabled: bool,
    enabled_by: String,
    session_line: bool,
    pub chain_design: bool,
    /// key, on, decided by; in the order of `ITEMS`.
    items: Vec<(&'static str, bool, String)>,
    pub warnings: Vec<String>,
    paths: Vec<(&'static str, PathBuf)>,
}

impl Effective {
    fn on(&self, key: &str) -> bool {
        self.items.iter().any(|(k, on, _)| *k == key && *on)
    }

    /// Keys of the items that are off, in the order of `ITEMS`.
    pub fn off_keys(&self) -> Vec<&'static str> {
        self.items.iter().filter(|(_, on, _)| !on).map(|(k, _, _)| *k).collect()
    }
}

/// The off-wins rule: an item runs only when no scope holds false for it; one of `ASLEEP` also needs a scope that holds
/// true.
pub fn effective(project: &Path) -> Effective {
    let (mut found, mut warnings, mut paths) = (Vec::new(), Vec::new(), Vec::new());
    for scope in SCOPES {
        let path = switch_source(scope, project);
        let (mut data, warn) = read_switch(&path);
        let common = if scope == "project" { hint::overlay(project, &mut data) } else { None };
        warnings.extend(warn.into_iter().chain(common).map(|w| format!("{scope}: {w}")));
        found.push((scope, Value::Object(data)));
        paths.push((scope, path));
    }
    let scopes = |path: &[&str], want: bool| -> String {
        let hit = found.iter().filter(|(_, d)| jget(d, path).as_bool() == Some(want)).map(|(s, _)| *s);
        hit.collect::<Vec<_>>().join("+")
    };
    let or_default = |s: String| if s.is_empty() { DEFAULT.to_owned() } else { s };
    let items = ITEMS.iter().map(|i| {
        let (on, off) = (scopes(&["items", i.key], true), scopes(&["items", i.key], false));
        if off.is_empty() {
            (i.key, !on.is_empty() || !ASLEEP.contains(&i.key), or_default(on))
        } else {
            (i.key, false, off)
        }
    });
    let items = items.collect();
    let off = scopes(&["enabled"], false);
    let session_line = scopes(&["session_line"], false).is_empty();
    let chain_design = scopes(&["chains", "design"], false).is_empty();
    Effective { enabled: off.is_empty(), enabled_by: or_default(off), session_line, chain_design, items, warnings, paths }
}

fn write_atomic(path: &Path, s: &str) -> Result<(), QErr> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    qfs::atomic_write_with(path, s.as_bytes(), ".auto-")
}

// ---------------------------------------------------------------- state and locks

#[cfg(unix)]
fn make_private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path)
}

#[cfg(not(unix))]
fn make_private(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}

/// Owned by another user? The own uid is read from /proc (no `unsafe`, no libc); without /proc the check is skipped.
#[cfg(unix)]
pub fn foreign_owner(info: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").is_ok_and(|me| me.uid() != info.uid())
}

#[cfg(not(unix))]
pub fn foreign_owner(_info: &std::fs::Metadata) -> bool {
    false
}

/// Make the folder; false when it cannot be made, is a link, or belongs to another user.
fn ensure_folder(path: &Path) -> bool {
    make_private(path).is_ok()
        && std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir() && !foreign_owner(&m))
}

fn create_new(path: &Path) -> std::io::Result<()> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path).map(drop)
}

/// Per-project state file with the last `KEEP_SESSIONS` sessions; read-modify-write under a short mutex.
struct Store {
    folder: PathBuf,
    path: PathBuf,
}

impl Store {
    fn new(project: &Path, folder: Option<&Path>) -> Store {
        let folder = folder.map_or_else(state_folder, Path::to_path_buf);
        let path = folder.join(format!("{}.json", sha(&project.to_string_lossy(), 16)));
        Store { folder, path }
    }

    fn sessions(&self) -> Obj {
        if qfs::is_link(&self.path) {
            return Map::new();
        }
        let data = std::fs::read(&self.path).ok().and_then(|b| pyjson::loads_bytes(&b).ok());
        data.and_then(|d| d.get("sessions").and_then(Value::as_object).cloned()).unwrap_or_default()
    }

    fn session(&self, sid: &str) -> Obj {
        self.sessions().get(sid).and_then(Value::as_object).cloned().unwrap_or_default()
    }

    /// Run `f` on the session entry under the mutex and save; false when it could not be saved.
    fn update<F: FnOnce(&mut Obj)>(&self, sid: &str, f: F) -> bool {
        if !ensure_folder(&self.folder) {
            return false;
        }
        let mut mutex = self.path.clone().into_os_string();
        mutex.push(".mutex");
        let mutex = PathBuf::from(mutex);
        let end = Instant::now() + Duration::from_millis(600);
        let _held = loop {
            match qlib::lock::ExclFile::create(&mutex, Some(Duration::from_secs(5))) {
                Ok(Some(l)) => break l,
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
                _ => return false,
            }
        };
        let mut sessions = self.sessions();
        let mut entry = sessions.get(sid).and_then(Value::as_object).cloned().unwrap_or_default();
        f(&mut entry);
        entry.insert("t".into(), pyjson::f64_value(now()));
        sessions.insert(sid.to_owned(), Value::Object(entry));
        let mut keep: Vec<(String, Value)> = sessions.into_iter().collect();
        let at = |v: &Value| v.get("t").and_then(Value::as_f64).unwrap_or(0.0);
        keep.sort_by(|a, b| at(&a.1).total_cmp(&at(&b.1)));
        let skip = keep.len().saturating_sub(KEEP_SESSIONS);
        let sessions: Obj = keep.into_iter().skip(skip).collect();
        let data = obj! {"schema" => 1, "sessions" => Value::Object(sessions)};
        write_atomic(&self.path, &pyjson::dumps(&data, Opts::default())).is_ok()
    }
}

/// True for the one process that wins the lock of this event (O_CREAT | O_EXCL).
fn claim(folder: &Path, sid: &str, event_key: &str) -> bool {
    let locks = folder.join("locks");
    if !ensure_folder(folder) || !ensure_folder(&locks) {
        return false;
    }
    let path = locks.join(format!("{}-{event_key}.lock", sha(sid, 12)));
    for _ in 0..2 {
        match create_new(&path) {
            Ok(()) => {
                tidy(&locks);
                return true;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // the same event repeated long ago: take over
                if mtime(&path).is_none_or(|t| now() - t <= LOCK_TTL) || std::fs::remove_file(&path).is_err() {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    false
}

/// Drop lock files older than 5 minutes (a few per call).
fn tidy(locks: &Path) {
    let t = now();
    for name in list_dir(locks).iter().take(200).filter(|n| n.ends_with(".lock")) {
        let full = locks.join(name);
        if mtime(&full).is_some_and(|m| t - m > 300.0) {
            let _ = std::fs::remove_file(&full);
        }
    }
}

fn event_key(data: &Obj) -> String {
    let mut parts: Vec<String> = ["hook_event_name", "tool_name", "tool_use_id", "source", "prompt"]
        .iter()
        .map(|k| py_str(data.get(*k)))
        .collect();
    let input = data.get("tool_input").map_or_else(|| "None".to_owned(), pyjson::repr);
    parts.push(text::slice(&input, 0, Some(2000)).to_owned());
    sha(&parts.join("\0"), 16)
}

// ---------------------------------------------------------------- matching

fn line_text(name: &str, lang: &str, fields: &[(&str, &str)]) -> String {
    let table = jget(rules(), &["lines", name]);
    let pick = |l: &str| jget(table, &[l]).as_str().filter(|s| !s.is_empty());
    let mut s = pick(lang).or_else(|| pick("vi")).unwrap_or("").to_owned();
    for (k, v) in fields {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

pub fn fit(s: &str) -> String {
    if text::len(s) <= MAX_LINE { s.to_owned() } else { format!("{}…", text::slice(s, 0, Some(MAX_LINE as isize - 1))) }
}

/// Inside a sub-agent? Only `agent_id` says so: a main session started with `--agent` has an `agent_type` too.
fn agent_session(data: &Obj) -> bool {
    data.get("agent_id").is_some_and(pyjson::truthy)
}

pub fn kb_config(project: &Path) -> Option<Obj> {
    config::read_json(&project.join("kb.config.json")).0
}

pub fn kb_root(cfg: &Obj) -> String {
    cfg.get("kb_root").filter(|v| pyjson::truthy(v)).map_or_else(|| "kb".to_owned(), |v| py_str(Some(v)))
}

/// Lower-case words that mark a project question, from kb.config.json and the KB folder names.
fn kb_words(project: &Path, cfg: &Obj) -> Vec<String> {
    let mut words = Vec::new();
    if let Some(scopes) = cfg.get("project_scopes").and_then(Value::as_object) {
        for scope in scopes.keys() {
            words.extend(scope.to_lowercase().split(['/', '\\']).filter(|w| text::len(w) >= 3).map(str::to_owned));
        }
    }
    let base = project.join(kb_root(cfg).trim_matches('/'));
    let mut names = list_dir(&base);
    names.sort();
    for name in names.into_iter().take(50) {
        let low = name.to_lowercase();
        if !name.starts_with('.')
            && text::len(&name) >= 3
            && !["shared", "rules", "common"].contains(&low.as_str())
            && base.join(&name).is_dir()
        {
            words.push(low);
        }
    }
    let extra = cfg.get("hooks").map_or(&NULL, |h| jget(h, &["route_keywords"]));
    words.extend(strs(extra).into_iter().map(norm));
    words
}

fn match_kb_first(prompt: &str, project: &Path) -> bool {
    let Some(cfg) = kb_config(project) else { return false };
    let hooks = cfg.get("hooks").filter(|h| h.is_object()).unwrap_or(&NULL);
    if jget(hooks, &["mode"]).as_str() == Some("off") || jget(hooks, &["route"]).as_bool() == Some(false) {
        return false;
    }
    let part = text::slice(prompt, 0, Some(MAX_MATCH_TEXT));
    let body = text::strip(part);
    let least = Some(int_of(hooks.get("route_min_chars"))).filter(|n| *n != 0).unwrap_or(8);
    if (text::len(body) as i64) < least || body.starts_with('/') {
        return false;
    }
    let own = kb_words(project, &cfg);
    let mut words = keywords(&["kb-first"]);
    words.extend(own.iter().map(String::as_str));
    if has_word_at(part, &words, Edge::Apart) {
        return true;
    }
    let mut patterns = strs(cfg.get("issue_id_patterns").unwrap_or(&NULL));
    patterns.extend(strs(jget(hooks, &["route_id_patterns"])));
    patterns.iter().take(50).any(|p| Re::new(text::slice(p, 0, Some(200)), 0).is_ok_and(|r| r.is_match(part)))
}

/// Characters of a prompt that decide which skill is named: what the user asks stands at its start.
const MAX_ASK: isize = 2000;

/// The text of a prompt that the rules look at: normalised, without the phrases that only look like a keyword.
fn asked(prompt: &str, drop: &[&str]) -> String {
    let low = norm(text::slice(prompt, 0, Some(MAX_ASK)));
    drop.iter().fold(low, |t, w| without(&t, &norm(w)))
}

/// `low` without a phrase, as whole words. At the start of a file name it stays: "test user_service.py" is no test user.
fn without(low: &str, phrase: &str) -> String {
    let (mut out, mut done, mut from) = (String::new(), 0, 0);
    while let Some((start, end)) = find_keyword(low, from, phrase, Edge::Router, true) {
        from = end;
        let mut rest = low.get(end..).unwrap_or("").chars();
        if !(matches!(rest.next(), Some('.' | '/' | '\\')) && rest.next().is_some_and(is_word)) {
            out.push_str(low.get(done..start).unwrap_or(""));
            out.push(' ');
            done = end;
        }
    }
    out + low.get(done..).unwrap_or("")
}

/// A rule of `auto.rules.json` against the text of `asked`: a word of `any`, one of `with` when the rule has that list,
/// none of `not`. `more`: words of the project that count like `any`.
fn rule_fits(low: &str, rule: &Value, more: &[String]) -> bool {
    let has = |key: &str| strs(jget(rule, &[key])).iter().any(|w| has_keyword(low, w, Edge::Router));
    let own = || more.iter().any(|w| has_keyword(low, w, Edge::Router));
    (has("any") && (rule.get("with").is_none() || has("with")) && !has("not")) || own()
}

/// A pattern of `sure` with its parts in braces filled in from `ask`.
fn sure_pattern(p: &str) -> Option<Re> {
    let parts = jget(rules(), &["keywords", "ask"]).as_object()?;
    let fill = |t: String, (k, v): (&String, &Value)| t.replace(&format!("{{{k}}}"), v.as_str().unwrap_or(""));
    Re::new(&parts.iter().fold(p.to_owned(), fill), 0).ok()
}

/// Does the text ask outright for the thing itself ("write a mail about …")? One of the patterns of the list `sure` says so: the
/// verb opens a clause and the thing is its object. Then words about code further on change nothing. The patterns are
/// compiled only when a word of the list `any` is there.
fn asks_outright(low: &str, rule: &Value, any: &str, sure: &str) -> bool {
    let sure = strs(jget(rule, &[sure]));
    !sure.is_empty()
        && strs(jget(rule, &[any])).iter().any(|w| has_keyword(low, w, Edge::Router))
        && sure.iter().any(|p| sure_pattern(p).is_some_and(|r| r.is_match(low)))
}

/// Is this a request to write a design document (the start of the design chain)?
pub fn asks_for_design(prompt: &str) -> bool {
    let (low, rule) = (asked(prompt, &[]), jget(rules(), &["keywords", "design-chain"]));
    asks_outright(&low, rule, "any", "sure") || rule_fits(&low, rule, &[])
}

/// Skill text for item 3, or ''. What is asked outright comes first; else words about code mean that none is named, and
/// the first rule that fits decides (one without a skill: none). The project's keywords (style file, K-9) join the rule of /q-write:edit, and the project's skill replaces that skill.
fn match_writing(prompt: &str, style: &Style, present: &BTreeSet<String>) -> String {
    let table = jget(rules(), &["keywords", "writing-prompt"]);
    let low = asked(prompt, &strs(jget(table, &["drop"])));
    let all = jget(table, &["rules"]).as_array().map_or(&[][..], Vec::as_slice);
    let outright: Vec<&Value> = all.iter().filter(|r| asks_outright(&low, r, "any", "sure")).take(1).collect();
    let code = outright.is_empty() && about_code(prompt);
    let rest = all.iter().filter(|_| outright.is_empty() && !code);
    for rule in outright.iter().copied().chain(rest) {
        let skill = jget(rule, &["skill"]).as_str().unwrap_or("");
        let edit = skill == "/q-write:edit";
        if !outright.is_empty() || rule_fits(&low, rule, if edit { &style.keywords } else { &[] }) {
            let plugin = skill.trim_start_matches('/').split(':').next().unwrap_or("");
            return match (edit && !style.skill.is_empty(), present.contains(plugin)) {
                (true, _) => style.skill.clone(),
                (false, true) => skill.to_owned(),
                (false, false) => String::new(),
            };
        }
    }
    String::new()
}

/// Is a short passage asked for, by a skill that writes one, without a wish for running text? Then the line also says how items
/// stand: Claude often writes a short text without opening the skill, and takes "one paragraph" for one block of prose.
fn asks_passage(prompt: &str, skill: &str) -> bool {
    matches!(skill, "/q-write:edit" | "/q-write:digest")
        && rule_fits(&asked(prompt, &[]), jget(rules(), &["keywords", "passage"]), &[])
}

/// Do the words talk about a program (its report table, its translation file)? Then no skill for documents is named.
fn about_code(prompt: &str) -> bool {
    let low = asked(prompt, &keywords(&["about-code", "drop"]));
    keywords(&["about-code", "any"]).iter().any(|w| has_keyword(&low, w, Edge::Router))
}

fn match_figure(prompt: &str) -> String {
    // 図 is also a part of words that mean no figure (意図 intent, 地図 map)
    let text = keywords(&["figure", "not"]).iter().fold(prompt.to_owned(), |t, w| t.replace(w, " "));
    let hit = |k: &str| has_word(&text, &keywords(&["figure", k]));
    let found = [("chart", "/q-design:chart"), ("diagram", "/q-design:diagram")];
    // the word alone is no request: "the chart is slow"
    let code = about_code(prompt);
    let low = asked(&text, &[]);
    let outright = |k: &str| asks_outright(&low, jget(rules(), &["keywords", "figure"]), k, &format!("{k}-sure"));
    let hit = |k: &str| (!code && hit(k) && hit("with") || outright(k)) && !(k == "chart" && hit("chart-not"));
    found.iter().filter(|(k, _)| hit(k)).map(|(_, s)| *s).collect::<Vec<_>>().join(" / ")
}

fn match_review_prompt(prompt: &str) -> &'static str {
    let text = asked(prompt, &keywords(&["review", "drop"]));
    let prompt = text.as_str();
    if !has_word(prompt, &keywords(&["review", "outbound"])) || has_word(prompt, &keywords(&["review", "not"])) {
        ""
    } else if has_word(prompt, &keywords(&["review", "code"])) {
        "/q-review:code"
    } else if has_word(prompt, &keywords(&["review", "design"])) {
        "/q-review:design"
    } else {
        "/q-review:doc"
    }
}

/// Longest prompt that can be a question about the reminders themselves; "auto" in a long task text means another thing.
const MAX_CHAT: usize = 100;

/// Does the prompt ask to see or change the auto switches?
fn chat_command(prompt: &str) -> bool {
    let hit = |k: &str| has_word_at(prompt, &keywords(&["chat-command", k]), Edge::Apart);
    text::len(text::strip(prompt)) <= MAX_CHAT && hit("subject") && (hit("switch") || hit("view")) && !about_code(prompt)
}

pub fn tool_path(data: &Obj) -> &str {
    let input = data.get("tool_input").unwrap_or(&NULL);
    ["file_path", "notebook_path", "path"].iter().find_map(|k| jget(input, &[k]).as_str()).unwrap_or("")
}

/// Project-relative path with '/', or '' when path is outside the project, hidden or in a vendor folder.
pub fn rel_inside(project: &Path, path: &str, base: Option<&str>) -> String {
    if path.is_empty() {
        return String::new();
    }
    let from = base.filter(|b| !b.is_empty()).map_or_else(|| project.to_path_buf(), PathBuf::from);
    let full = qfs::abspath(&from.join(path));
    let Ok(rel) = qfs::relpath(&full, project) else { return String::new() };
    let rel = rel.replace('\\', "/");
    let mut parts: Vec<&str> = rel.split('/').collect();
    if parts.first() == Some(&"..") {
        return String::new();
    }
    parts.pop();
    // `.github` holds work of the project, unlike other hidden folders
    if parts.iter().any(|s| s.starts_with('.') && *s != ".github" || ["node_modules", "__pycache__"].contains(s)) {
        return String::new();
    }
    rel
}

/// The paths with one of `exts` inside a shell command. The pattern finds only where a path ends; the rest of it is taken
/// by hand, since a pattern for the whole path backtracks on a long text.
pub fn paths_in<'a>(command: &'a str, exts: &[&str]) -> Vec<&'a str> {
    let ext = exts.iter().map(|e| qlib::re::escape(e)).collect::<Vec<_>>().join("|");
    let Some(end) = Re::new(&format!("(?:{ext})(?![\\w.])"), flags::I).ok().filter(|_| !exts.is_empty()) else { return vec![] };
    let in_path = |c: char| !text::is_space(c) && !"\"'`<>|;&(){}=,".contains(c);
    let mut out = Vec::new();
    let (mut last, mut from) = (0, 0);
    while let Some(m) = end.search_at(command, from) {
        let head = command.get(last..m.start()).unwrap_or("");
        let start = last + head.trim_end_matches(in_path).len();
        if start < m.start() {
            out.extend(command.get(start..m.end()));
            (last, from) = (m.end(), m.end());
        } else {
            // an extension alone is no path, but it can be the start of one
            from = m.start() + command.get(m.start()..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
        }
    }
    out
}

/// Files with one of `exts` named in a shell command and changed in the last `FRESH_SECONDS` seconds.
pub fn command_files(project: &Path, command: &str, exts: &[&str], base: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if command.is_empty() || text::len(command) > MAX_COMMAND || exts.is_empty() {
        return out;
    }
    let t = now();
    for found in paths_in(command, exts) {
        let path = if cfg!(windows) { found.to_owned() } else { found.replace('\\', "/") };
        let rel = rel_inside(project, &path, base);
        if rel.is_empty() || out.contains(&rel) {
            continue;
        }
        let full = project.join(&rel);
        if full.is_file() && mtime(&full).is_some_and(|m| t - m <= FRESH_SECONDS) {
            out.push(rel);
        }
    }
    out
}

pub fn command_text(data: &Obj) -> &str {
    data.get("tool_input").map_or(&NULL, |t| jget(t, &["command"])).as_str().unwrap_or("")
}

/// Exit code of a finished shell command, or None when the input does not say.
fn exit_code(data: &Obj) -> Option<i64> {
    if data.get("hook_event_name").and_then(Value::as_str) == Some("PostToolUseFailure") {
        let error = data.get("error").filter(|v| pyjson::truthy(v)).map_or_else(String::new, |v| py_str(Some(v)));
        let found = EXIT_CODE.get().and_then(|r| r.search(&error).and_then(|m| text::py_int(m.group_str(1))));
        return Some(found.unwrap_or(1));
    }
    let response = data.get("tool_response").unwrap_or(&NULL);
    ["exit_code", "exitCode", "returncode", "code"].iter().find_map(|k| jget(response, &[k]).as_i64())
}

fn rule_match(name: &str, s: &str) -> bool {
    strs(jget(rules(), &["patterns", name])).iter().any(|p| Re::new(p, flags::I).is_ok_and(|r| r.is_match(s)))
}

#[derive(PartialEq, Debug)]
pub enum IndexState {
    Missing,
    Stale,
    Current,
}

fn index_file(project: &Path) -> PathBuf {
    project.join(".qkb").join("cache").join("index.sqlite3")
}

/// The index of `q kb`, for reading only.
fn open_index(project: &Path) -> Option<rusqlite::Connection> {
    let db = index_file(project);
    if !db.is_file() {
        return None;
    }
    let ro = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let con = rusqlite::Connection::open_with_flags(&db, ro).ok()?;
    con.busy_timeout(Duration::from_millis(500)).ok()?;
    Some(con)
}

/// Time of the last index run: None = unsure (unreadable index), Some(None) = no index.
pub fn index_stamp(project: &Path) -> Option<Option<f64>> {
    if !index_file(project).is_file() {
        return Some(None);
    }
    let con = open_index(project)?;
    let stamp: String = con.query_row("SELECT value FROM meta WHERE key='last_indexed'", [], |r| r.get(0)).ok()?;
    Some(Some(qlib::time::parse_at(&stamp)?.timestamp()))
}

pub fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// The last `limit` bytes of a file, and whether something was cut off before them.
pub fn read_tail(path: &str, limit: u64) -> Option<(Vec<u8>, bool)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let start = f.metadata().ok()?.len().saturating_sub(limit);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.take(limit).read_to_end(&mut buf).ok()?;
    Some((buf, start > 0))
}

/// ("warn" | "strong", tokens) from the tail of the transcript, or None.
fn context_level(project: &Path, data: &Obj) -> Option<(&'static str, i64)> {
    let path = data.get("transcript_path").and_then(Value::as_str)?;
    if !path.to_lowercase().ends_with(".jsonl") || !Path::new(path).is_file() {
        return None;
    }
    let raw = config::read_json(&project.join(".workflow").join("workflow.config.json")).0.unwrap_or_default();
    let ctx = raw.get("context").unwrap_or(&NULL);
    if jget(ctx, &["enabled"]).as_bool() == Some(false) {
        return None;
    }
    let num = |key: &str, default: f64| jget(ctx, &[key]).as_f64().unwrap_or(default);
    let window = num("window_tokens", 0.0);
    let limit = |level: &str, default: f64| {
        let percent = num(&format!("{level}_percent"), 0.0);
        if window != 0.0 && percent > 0.0 && percent <= 100.0 {
            (window * percent / 100.0).floor()
        } else {
            num(&format!("{level}_tokens"), default)
        }
    };
    let warn = limit("warn", 200_000.0);
    let strong = limit("strong", 500_000.0).max(warn);
    let (buf, cut) = read_tail(path, TAIL_BYTES)?;
    let lines: Vec<&[u8]> = buf.split(|b| *b == b'\n').skip(usize::from(cut)).collect();
    for line in lines.iter().rev() {
        let boundary = contains(line, b"compact_boundary");
        if !boundary && !(contains(line, b"\"usage\"") && contains(line, b"\"assistant\"")) {
            continue;
        }
        let Ok(entry) = pyjson::loads(&String::from_utf8_lossy(line)) else { continue };
        let is = |k: &str, want: &str| jget(&entry, &[k]).as_str() == Some(want);
        if boundary && is("type", "system") && is("subtype", "compact_boundary") {
            return None;
        }
        if !is("type", "assistant") || jget(&entry, &["isSidechain"]).as_bool() == Some(true) {
            continue;
        }
        let usage = jget(&entry, &["message", "usage"]);
        let sum: f64 = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]
            .iter()
            .filter_map(|k| jget(usage, &[k]).as_f64())
            .sum();
        if sum > 0.0 {
            let total = sum.trunc();
            let level = if total >= strong { "strong" } else { "warn" };
            return (total >= warn).then_some((level, total as i64));
        }
    }
    None
}

// ---------------------------------------------------------------- decision

/// One hook event: its input, the project and the plugins present.
pub struct Ctx<'a> {
    pub data: &'a Obj,
    pub event: &'a str,
    pub project: &'a Path,
    pub present: &'a BTreeSet<String>,
}

impl<'a> Ctx<'a> {
    pub fn cwd(&self) -> Option<&'a str> {
        self.data.get("cwd").and_then(Value::as_str)
    }
}

struct Candidate {
    key: &'static str,
    n: i64,
    line: &'static str,
    fields: Vec<(&'static str, String)>,
    /// The project's skill, said instead of /q-write:edit (K-9).
    swap: String,
    /// Key of the "once per session" record, for the context lines.
    once: Option<&'static str>,
    /// Plugin named by the plugin-hint line.
    hinted: Option<&'static str>,
    /// Language named by the lang-rules line.
    lang: Option<&'static str>,
    /// Code file named by the kb-code line.
    code: Option<String>,
}

impl Candidate {
    fn new(key: &'static str, line: &'static str, fields: Vec<(&'static str, String)>) -> Candidate {
        let n = ITEMS.iter().find(|i| i.key == key).map_or(0, |i| i.n);
        Candidate { key, n, line, fields, swap: String::new(), once: None, hinted: None, lang: None, code: None }
    }

    /// The smallest goes out. `lang-rules` comes back with the next file of the language, so it gives way to the line
    /// about this one file.
    fn order(&self) -> i64 {
        if self.lang.is_some() { i64::MAX } else { self.n }
    }

    fn text(&self, lang: &str) -> String {
        let fields: Vec<(&str, &str)> = self.fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let line = line_text(self.line, lang, &fields);
        if self.swap.is_empty() { line } else { line.replace("/q-write:edit", &self.swap) }
    }
}

/// End of the settings key of a plugin that Claude Code synced from the user's claude.ai account.
pub const SYNCED: &str = "@synced";

/// Names of the plugins synced from claude.ai that load here. They are in no settings file and in no install record:
/// each is a folder `plugins/synced/<account>/<any name>/`, on unless its manifest says `defaultEnabled: false` or
/// the nearest settings file (`files`: far to near) sets `<name>@synced`.
pub fn synced_plugins(home: &Path, files: &[PathBuf]) -> BTreeSet<String> {
    let base = home.join("plugins").join("synced");
    let mut state = std::collections::BTreeMap::new();
    for account in list_dir(&base) {
        for dir in list_dir(&base.join(&account)) {
            let file = base.join(&account).join(dir).join(".claude-plugin").join("plugin.json");
            let meta = config::read_json(&file).0.unwrap_or_default();
            if let Some(name) = meta.get("name").and_then(Value::as_str).filter(|n| n.starts_with("q-")) {
                let on = meta.get("defaultEnabled").and_then(Value::as_bool) != Some(false);
                state.insert(name.to_owned(), on);
            }
        }
    }
    if state.is_empty() {
        return BTreeSet::new();
    }
    for path in files {
        let data = config::read_json(path).0.unwrap_or_default();
        for (key, on) in data.get("enabledPlugins").and_then(Value::as_object).into_iter().flatten() {
            let slot = key.strip_suffix(SYNCED).and_then(|n| state.get_mut(n));
            if let (Some(slot), Some(on)) = (slot, on.as_bool()) {
                *slot = on;
            }
        }
    }
    state.into_iter().filter(|(_, on)| *on).map(|(n, _)| n).collect()
}

/// Names of the Q Kit plugins that are on for this project, read from the files (R1): enabledPlugins of the user,
/// project and local settings (the nearest scope that names a plugin decides), the plugins synced from claude.ai and
/// the install record of a folder install. A broken or missing file counts as nothing.
pub fn enabled_plugins(project: &Path) -> BTreeSet<String> {
    enabled_with(&claude_home(), project)
}

fn enabled_with(home: &Path, project: &Path) -> BTreeSet<String> {
    let claude = project.join(".claude");
    let files = [home.join("settings.json"), claude.join("settings.json"), claude.join("settings.local.json")];
    let mut out = BTreeSet::new();
    for path in &files {
        let data = config::read_json(path).0.unwrap_or_default();
        let Some(enabled) = data.get("enabledPlugins").and_then(Value::as_object) else { continue };
        for (key, on) in enabled.iter().filter(|(k, _)| !k.ends_with(SYNCED)) {
            let name = key.split('@').next().unwrap_or("");
            match on.as_bool().filter(|_| name.starts_with("q-")) {
                Some(true) => {
                    out.insert(name.to_owned());
                }
                Some(false) => {
                    out.remove(name);
                }
                None => {}
            }
        }
    }
    out.extend(synced_plugins(home, &files));
    for (folder, name) in FOLDER_STATES {
        if project.join(folder).join(INSTALL_RECORD).is_file() {
            out.insert(name.to_owned());
        }
    }
    out
}

/// Plugins present: recorded at SessionStart (from_settings, or plugins by a 3.x plugin), the caller; a session that
/// recorded nothing is read from the files now.
fn present_plugins(entry: &Obj, caller: &str, project: &Path) -> BTreeSet<String> {
    let mut out: BTreeSet<String> =
        entry.get("plugins").and_then(Value::as_object).map_or_else(BTreeSet::new, |p| p.keys().cloned().collect());
    out.extend(strs(entry.get("from_settings").unwrap_or(&NULL)).into_iter().map(str::to_owned));
    if !out.iter().any(|p| p != caller) {
        out.extend(enabled_plugins(project));
    }
    if !caller.is_empty() {
        out.insert(caller.to_owned());
    }
    out
}

fn item_ready(key: &str, eff: &Effective, present: &BTreeSet<String>, project: &Path) -> bool {
    let Some(need) = ITEMS.iter().find(|i| i.key == key) else { return false };
    eff.on(key) && (need.plugin.is_empty() || present.contains(need.plugin)) && (!need.needs_kb || kb_config(project).is_some())
}

/// Extensions of the writing-file item: the style file's list (K-9) when it sets one, else the rules.
fn file_extensions(style: &Style) -> Vec<&str> {
    match &style.extensions {
        Some(e) => e.iter().map(String::as_str).collect(),
        None => strs(jget(rules(), &["extensions", "writing-file"])),
    }
}

/// All items that match this event (the caller keeps the smallest number).
fn candidates(ctx: &Ctx<'_>, eff: &Effective, entry: &Obj, lang: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    let (data, project) = (ctx.data, ctx.project);
    let turn = int_of(entry.get("turn"));
    let fired = entry.get("fired").unwrap_or(&NULL);
    let ready = |key: &str| {
        item_ready(key, eff, ctx.present, project) && jget(fired, &[key]).as_i64() != Some(turn)
    };
    // The project's writing settings (K-9), read once per event and only when a writing item may run.
    let cell: OnceCell<Style> = OnceCell::new();
    let style = || cell.get_or_init(|| config::load_style(project));

    if ctx.event == "UserPromptSubmit" {
        let prompt = text::strip(data.get("prompt").and_then(Value::as_str).unwrap_or(""));
        if prompt.is_empty() || prompt.starts_with('/') {
            return out;
        }
        if ready("kb-first") && match_kb_first(prompt, project) {
            out.push(Candidate::new("kb-first", "kb-first", vec![]));
        }
        let mut add = |key: &'static str, line: &'static str, skill: String| {
            if !skill.is_empty() {
                out.push(Candidate::new(key, line, vec![("skill", skill)]));
            }
        };
        if ready("writing-prompt") && style().prompt {
            let skill = match_writing(prompt, style(), ctx.present);
            let line = if asks_passage(prompt, &skill) { "writing-passage" } else { "writing-prompt" };
            add("writing-prompt", line, skill);
        }
        if ready("figure") {
            add("figure", "figure", match_figure(prompt));
        }
        if ready("review") {
            add("review", "review", match_review_prompt(prompt).to_owned());
        }
        // K-7: writing-file and code-check are said once per write; the next prompt does not repeat them
        if ready("context")
            && let Some((level, tokens)) = context_level(project, data)
        {
            let (line, once) =
                if level == "warn" { ("context-warn", "context.warn") } else { ("context-strong", "context.strong") };
            if !entry.get("once").and_then(|o| o.get(once)).is_some_and(pyjson::truthy) {
                let mut c = Candidate::new("context", line, vec![("k", (tokens / 1000).to_string())]);
                c.once = Some(once);
                out.push(c);
            }
        }
        if ready(hint::KEY)
            && let Some(h) = hint::next(project, ctx.present, entry)
        {
            let plugin = h.plugin;
            let mut c = Candidate::new(hint::KEY, hint::KEY, hint::fields(project, h));
            c.hinted = Some(plugin);
            out.push(c);
        }
        return out;
    }

    let tool = data.get("tool_name").and_then(Value::as_str).unwrap_or("");
    let after = ctx.event == "PostToolUse";
    if SHELL_TOOLS.contains(&tool) {
        let command = command_text(data);
        if ready("debug") && exit_code(data).is_some_and(|c| c != 0) && rule_match("test-command", command) {
            out.push(Candidate::new("debug", "debug", vec![]));
        }
        if after && ready("kb-fresh") && rule_match("extract-command", command) {
            out.push(Candidate::new("kb-fresh", "kb-fresh", vec![]));
        }
        if after && ready("writing-file") && style().file {
            let docs = command_files(project, command, &file_extensions(style()), ctx.cwd());
            if let Some(doc) = docs.iter().find(|d| config::style_dir_ok(style(), d)) {
                let mut c = Candidate::new("writing-file", "writing-file", vec![("ext", ext_of(doc))]);
                c.swap = style().skill.clone();
                out.push(c);
            }
        }
        return out;
    }
    if after && EDIT_TOOLS.contains(&tool) {
        let rel = rel_inside(project, tool_path(data), None);
        if rel.is_empty() {
            return out;
        }
        let ext = ext_of(&rel);
        let listed = |name: &str| strs(jget(rules(), &["extensions", name])).contains(&ext.as_str());
        if ready("review") && listed("review-file") && rule_match("review-file", &rel) {
            out.push(Candidate::new("review", "review-file", vec![("skill", "/q-review:design".into())]));
        }
        if ready("writing-file")
            && style().file
            && file_extensions(style()).contains(&ext.as_str())
            && config::style_dir_ok(style(), &rel)
        {
            let mut c = Candidate::new("writing-file", "writing-file", vec![("ext", ext.clone())]);
            c.swap = style().skill.clone();
            out.push(c);
        }
        if ready("code-check") && listed("code-check") {
            out.push(Candidate::new("code-check", "code-check", vec![]));
        }
    }
    if after
        && (tool == "Read" || EDIT_TOOLS.contains(&tool))
        && ready(kb_code::KEY)
        && let Some(c) = kb_code::candidate(project, &rel_inside(project, tool_path(data), None), entry, lang)
    {
        out.push(c);
    }
    // once per session and language, so the "once per turn" rule of `ready` does not hold a second language back
    if after
        && (tool == "Read" || EDIT_TOOLS.contains(&tool))
        && item_ready(lang::KEY, eff, ctx.present, project)
        && let Some(l) = lang::of_file(&rel_inside(project, tool_path(data), None), entry)
    {
        out.push(lang::candidate(l));
    }
    out
}

/// Keys of a 3.1.0 re-reminder slot ("pending", kept in old state files) to drop because the work it asks for was done
/// (skill called / tests passed). 4.0.0 writes no new slot (K-7).
fn cleared(ctx: &Ctx<'_>) -> Vec<&'static str> {
    let tool = ctx.data.get("tool_name").and_then(Value::as_str).unwrap_or("");
    if ctx.event != "PostToolUse" {
        return vec![];
    }
    if tool == "Skill" {
        return match ctx.data.get("tool_input").map_or(&NULL, |t| jget(t, &["skill"])).as_str() {
            Some("q-write:edit" | "check") => vec!["writing-file"],
            Some("q-code:change" | "change") => vec!["code-check"],
            _ => vec![],
        };
    }
    let passed = SHELL_TOOLS.contains(&tool)
        && exit_code(ctx.data).is_none_or(|c| c == 0)
        && rule_match("test-command", command_text(ctx.data));
    if passed { vec!["code-check"] } else { vec![] }
}

fn session_line(data: &Obj, eff: &Effective, lang: &str) -> String {
    let mut s = String::new();
    let by_hand = |k: &&str| eff.items.iter().any(|(key, _, by)| key == k && by != DEFAULT);
    let offs: Vec<&str> = eff.off_keys().into_iter().filter(by_hand).collect();
    // a status line in every session pulled skill choice off; say it only when somebody turned an item off
    if eff.session_line && fresh_start(data) && !offs.is_empty() {
        let names = line_text("session-off", lang, &[("names", &offs.join(", "))]);
        let total = eff.items.len();
        let on = (total - eff.off_keys().len()).to_string();
        s = line_text("session", lang, &[("on", &on), ("total", &total.to_string()), ("off", &names)]);
    }
    fit(&s)
}

/// A session that has not seen its start lines; `fork` = split off another one (`/fork`, `/branch`, `--fork-session`).
fn fresh_start(data: &Obj) -> bool {
    matches!(data.get("source").and_then(Value::as_str), Some("startup" | "clear" | "compact" | "fork"))
}

/// Entry of the session record: the running turn was not started by the user, so its tool events get no line either.
const QUIET: &str = "quiet";

/// What to record in the session entry together with the line.
struct Effect {
    best: Option<(&'static str, Option<&'static str>)>,
    /// Plugin named by the line that is printed.
    hinted: Option<&'static str>,
    /// Language named by the line that is printed.
    lang: Option<&'static str>,
    /// Code file named by the line that is printed.
    code: Option<String>,
    clear: Vec<&'static str>,
    chain: Option<chain::ChainFx>,
    turn: i64,
    stamp: f64,
}

impl Effect {
    fn apply(&self, e: &mut Obj) {
        if let Some((key, once)) = self.best {
            if let Some(f) = sub_map(e, "fired") {
                f.insert(key.into(), Value::from(self.turn));
            }
            if let Some(l) = sub_map(e, "last") {
                l.insert(key.into(), pyjson::f64_value(self.stamp));
            }
            if let Some(once) = once
                && let Some(o) = sub_map(e, "once")
            {
                o.insert(once.into(), Value::from(1));
            }
        }
        if let Some(plugin) = self.hinted {
            hint::record(e, [plugin]);
        }
        if let Some(lang) = self.lang {
            lang::record(e, lang);
        }
        if let Some(rel) = &self.code {
            kb_code::record(e, rel);
        }
        if let Some(p) = e.get_mut("pending").and_then(Value::as_object_mut) {
            for key in &self.clear {
                p.shift_remove(*key);
            }
        }
        if let Some(c) = &self.chain {
            c.apply(e, self.stamp);
        }
    }
}

/// The language of the lines: the project's setting, else that of the prompt.
fn language(project: &Path, prompt: Option<&str>) -> String {
    let cfg = config::load(project, None, &Map::new(), &[], config::COMMON_FILE);
    let lang = config::resolve_language(cfg.get_str("language"), prompt);
    if ["vi", "en", "ja"].contains(&lang.as_str()) { lang } else { "vi".into() }
}

/// The line to print (or '') and what to record once it is said.
fn decide(data: &Obj, event: &str, caller: &str, project: &Path, store: &Store, eff: &Effective) -> (String, Option<Effect>) {
    let sid = py_str(data.get("session_id"));
    let prompt = data.get("prompt").and_then(Value::as_str);
    let lang = language(project, prompt);
    let mut entry = store.session(&sid);
    let present = present_plugins(&entry, caller, project);
    let ctx = Ctx { data, event, project, present: &present };
    let stamp = now();
    let silent = (String::new(), None);

    if event == "SessionStart" {
        if !eff.enabled {
            return silent;
        }
        if matches!(data.get("source").and_then(Value::as_str), Some("startup" | "clear")) && eff.on(hint::KEY) {
            let on = hint::auto_enable(project, &present);
            if !on.is_empty() {
                // the file is written, so this line goes out even when the session record cannot be saved
                store.update(&sid, |e| hint::record(e, on.iter().map(|h| h.plugin)));
                let list = |f: fn(&hint::Hint) -> &str| on.iter().map(f).collect::<Vec<_>>().join(", ");
                let fields = [("plugin", list(|h| h.plugin)), ("file", list(|h| &h.file))];
                let fields = fields.each_ref().map(|(k, v)| (*k, v.as_str()));
                return (fit(&line_text("plugin-enabled", &lang, &fields)), None);
            }
        }
        let line = session_line(data, eff, &lang);
        let compact = data.get("source").and_then(Value::as_str) == Some("compact");
        let mark = if eff.chain_design && compact { chain::suffix(&entry, &present, project, &lang) } else { String::new() };
        let line = match (line.is_empty(), mark.is_empty()) {
            (_, true) => line,
            (true, false) => fit(&format!("[qkit] {mark}")),
            (false, false) => fit(&format!("{line} · {mark}")),
        };
        if line.is_empty()
            && item_ready(lang::KEY, eff, &present, project)
            && let Some(l) = lang::of_root(project, &entry)
        {
            let c = lang::candidate(l);
            let turn = int_of(entry.get("turn"));
            let best = Some((c.key, None));
            let fx = Effect { best, hinted: None, lang: c.lang, code: None, clear: vec![], chain: None, turn, stamp };
            return (fit(&c.text(&lang)), Some(fx));
        }
        return (line, None);
    }
    if event == "UserPromptSubmit" {
        let asked = chat_command(prompt.unwrap_or(""));
        if !asked && !eff.enabled {
            return silent;
        }
        let bumped = store.update(&sid, |e| {
            let n = int_of(e.get("turn")) + 1;
            e.insert("turn".into(), Value::from(n));
            e.insert("fired".into(), Value::Object(Map::new()));
            e.shift_remove(QUIET);
        });
        if !bumped {
            return silent;
        }
        if asked {
            return (fit(&line_text("chat-command", &lang, &[])), None); // never a command that writes settings
        }
        entry = store.session(&sid);
    } else if !eff.enabled {
        return silent;
    }
    let found = candidates(&ctx, eff, &entry, &lang);
    let clear = cleared(&ctx);
    let best = found.iter().min_by_key(|c| c.order());
    let turn = int_of(entry.get("turn"));
    // the hints never hold a design-chain line back
    let best_n = best.filter(|b| b.hinted.is_none() && b.lang.is_none() && b.code.is_none()).map_or(0, |b| b.n);
    let (chain_line, chain) = chain::turn(&ctx, &entry, eff, &lang, best_n, turn);
    if entry.get(QUIET).is_some_and(pyjson::truthy) {
        // nobody typed this turn: keep the records right, say nothing
        let chain = chain.map(chain::ChainFx::unsaid);
        return (String::new(), Some(Effect { best: None, hinted: None, lang: None, code: None, clear, chain, turn, stamp }));
    }
    if best.is_none() && chain.is_none() {
        let fx = (!clear.is_empty()).then_some(Effect { best: None, hinted: None, lang: None, code: None, clear, chain: None, turn, stamp });
        return (String::new(), fx);
    }
    // a chain line takes the place of the reminder: the plugin or the language was not named then
    let named = best.filter(|_| chain_line.is_none());
    let (hinted, spoken) = (named.and_then(|b| b.hinted), named.and_then(|b| b.lang));
    let code = named.and_then(|b| b.code.clone());
    let line = chain_line.unwrap_or_else(|| best.map_or_else(String::new, |b| fit(&b.text(&lang))));
    (line, Some(Effect { best: best.map(|b| (b.key, b.once)), hinted, lang: spoken, code, clear, chain, turn, stamp }))
}

/// The line to print (or '') for one hook input; the line is already recorded in the state file.
fn handle(data: &Obj, caller: &str, root_arg: &str, register_only: bool, folder: Option<&Path>) -> String {
    answer(data, caller, root_arg, register_only, folder).unwrap_or_default()
}

/// `handle`; None = this process has no say in the event (another event, a second process for the same one). A sub-agent
/// gets no reminder, only the text of a skill for the files it works on.
fn answer(data: &Obj, caller: &str, root_arg: &str, register_only: bool, folder: Option<&Path>) -> Option<String> {
    let event = data.get("hook_event_name").and_then(Value::as_str).unwrap_or("");
    let sid = data.get("session_id").filter(|v| pyjson::truthy(v)).map_or_else(String::new, |v| py_str(Some(v)));
    let agent = agent_session(data);
    if !EVENTS.contains(&event) || sid.is_empty() || agent && event != "PostToolUse" {
        return None;
    }
    if register_only && (event != "SessionStart" || caller.is_empty()) {
        return None; // --register does nothing on the other events
    }
    let cwd = data.get("cwd").and_then(Value::as_str).unwrap_or("");
    let project = project_of(root_arg, cwd);
    let store = Store::new(&project, folder);
    if event == "SessionStart" && !caller.is_empty() {
        let root = env("CLAUDE_PLUGIN_ROOT").unwrap_or_else(own_root);
        let source = data.get("source").and_then(Value::as_str).unwrap_or("");
        // the router: all plugins that are on
        let derived: Vec<String> =
            if register_only { vec![] } else { enabled_plugins(&project).into_iter().collect() };
        store.update(&sid, |e| {
            if let Some(p) = sub_map(e, "plugins") {
                p.insert(caller.to_owned(), Value::from(root));
            }
            if !register_only {
                e.insert("from_settings".into(), Value::from(derived));
            }
            if source == "clear" || source == "compact" {
                for name in ["fired", "pending", "once", kb_code::SAID] {
                    e.insert(name.into(), Value::Object(Map::new()));
                }
                e.insert("turn".into(), Value::from(0));
                skills::forget(e, source == "clear");
            }
            if source == "clear" {
                e.shift_remove("chain"); // the design chain closes at /clear, not at compact
            }
        });
        if register_only {
            return None;
        }
    }
    let mut own = None; // the input with only the user's own words as its prompt
    if event == "UserPromptSubmit"
        && let Some(prompt) = data.get("prompt").and_then(Value::as_str)
    {
        match typed_text(prompt) {
            None => {
                store.update(&sid, |e| {
                    e.insert(QUIET.into(), Value::from(1));
                });
                return None;
            }
            Some(words) if words != prompt => {
                let mut d = data.clone();
                d.insert("prompt".into(), Value::from(words.into_owned()));
                own = Some(d);
            }
            Some(_) => {}
        }
    }
    let eff = effective(&project);
    if !claim(&store.folder, &sid, &event_key(data)) {
        return None;
    }
    let data = own.as_ref().unwrap_or(data);
    let (mut line, fx) =
        if agent { (String::new(), None) } else { decide(data, event, caller, &project, &store, &eff) };
    if let Some(fx) = fx
        && !store.update(&sid, |e| fx.apply(e))
    {
        return Some(String::new()); // could not record it: stay silent
    }
    if eff.enabled
        && eff.on(skills::KEY)
        && let Some(body) = skills::insertion(data, event, caller, &project, &store, &sid)
    {
        if !line.is_empty() {
            line.push_str("\n\n");
        }
        line.push_str(&body);
    }
    Some(line)
}

/// The nearest folder above this binary that holds `bin/SHA256SUMS` (the Linux binary sits one
/// folder deeper than `q.exe`).
pub fn plugin_root() -> Option<PathBuf> {
    let exe = qlib::proc::self_exe().ok()?;
    exe.ancestors().skip(1).find(|d| d.join("bin").join("SHA256SUMS").is_file()).map(Path::to_path_buf)
}

/// The plugin folder to record for this session; a build without SHA256SUMS counts `<plugin>/bin/q`; '' when unknown.
fn own_root() -> String {
    let near = || Some(qlib::proc::self_exe().ok()?.parent()?.parent()?.to_path_buf());
    plugin_root().or_else(near).map_or_else(String::new, |p| p.to_string_lossy().into_owned())
}

/// The first `q` on PATH when it is another program than this one (`bin/` is the last PATH entry).
pub fn other_q() -> Option<PathBuf> {
    other_on(&std::env::var_os("PATH")?, &qlib::proc::self_exe().ok()?, plugin_root().as_deref())
}

fn other_on(path: &std::ffi::OsStr, me: &Path, own: Option<&Path>) -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["q.exe", "q"] } else { &["q"] };
    let found = std::env::split_paths(path).find_map(|d| names.iter().map(|n| d.join(n)).find(|p| p.is_file()))?;
    let real = |p: &Path| qfs::normcase(&qfs::realpath(p).to_string_lossy());
    let own_bin = own.is_some_and(|r| found.parent().is_some_and(|d| real(d) == real(&r.join("bin"))));
    let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
    let same = || size(&found) == size(me) && hash::sha256_file(&found).ok() == hash::sha256_file(me).ok();
    (!own_bin && real(&found) != real(me) && !same()).then_some(found)
}

/// (state file, [(plugin, folder as recorded)]) of the presence marks, sessions in the order of their ids.
pub fn presence_marks(project: &Path) -> (PathBuf, Vec<(String, Value)>) {
    let store = Store::new(project, None);
    let mut sessions: Vec<(String, Value)> = store.sessions().into_iter().collect();
    sessions.sort_by(|a, b| a.0.cmp(&b.0));
    let marks = sessions.iter().filter_map(|(_, e)| e.get("plugins").and_then(Value::as_object));
    let marks = marks.flatten().map(|(k, v)| (k.clone(), v.clone())).collect();
    (store.path, marks)
}

pub fn project_of(root_arg: &str, cwd: &str) -> PathBuf {
    let pick = [root_arg.to_owned(), env("CLAUDE_PROJECT_DIR").unwrap_or_default(), cwd.to_owned()];
    let path = pick.into_iter().find(|s| !s.is_empty()).map(PathBuf::from);
    qfs::abspath(&path.or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from(".")))
}

const HOOK: Spec =
    Spec::new("q hook", &[Opt::value("plugin"), Opt::value("root"), Opt::flag("register")], &[]);

/// The router. Every failure is dropped: a hook never breaks the turn.
fn run_hook(argv: &[String]) {
    let limit = env("AI_SKILLS_AUTO_TIMEOUT").and_then(|s| text::py_float(&s)).unwrap_or(TIMEOUT);
    let limit = Duration::try_from_secs_f64(limit.max(0.0)).unwrap_or(Duration::from_secs(2));
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let seen = done.clone();
    // a hook that hangs says nothing (the threading.Timer of auto.py)
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        if !seen.load(Ordering::SeqCst) {
            std::process::exit(0);
        }
    });
    if let Ok(Some(a)) = args::parse(&HOOK, argv) {
        let said = hook_line(&a);
        done.store(true, Ordering::SeqCst);
        if let Some((data, line)) = said {
            let event = data.get("hook_event_name").and_then(Value::as_str).unwrap_or("").to_owned();
            let note = kb_note(data, a.value("root").unwrap_or(""), a.flag("register"));
            emit_with(&event, &line, note.as_deref());
        }
    }
    done.store(true, Ordering::SeqCst);
}

/// The hook JSON on stdin; None when it is no JSON object.
pub fn read_input() -> Option<Obj> {
    use std::io::Read;
    let mut raw = Vec::new();
    std::io::stdin().lock().read_to_end(&mut raw).ok()?;
    let raw = String::from_utf8_lossy(&raw);
    let raw = raw.trim_matches(['\u{feff}', ' ', '\r', '\n', '\t']);
    match pyjson::loads(raw) {
        Ok(Value::Object(data)) => Some(data),
        _ => None,
    }
}

/// `{"hookSpecificOutput": {"hookEventName": …, "additionalContext": …}}`, ASCII only, no newline.
pub fn emit(event: &str, line: &str) {
    emit_with(event, line, None);
}

/// `emit`, with a note that the user sees too; nothing to say = no output.
fn emit_with(event: &str, line: &str, note: Option<&str>) {
    let all: Vec<&str> = [line, note.unwrap_or("")].into_iter().filter(|s| !s.is_empty()).collect();
    if all.is_empty() {
        return;
    }
    let mut payload = Map::new();
    if let Some(n) = note {
        payload.insert("systemMessage".into(), Value::from(n));
    }
    let inner = obj! {"hookEventName" => event, "additionalContext" => all.join("\n")};
    payload.insert("hookSpecificOutput".into(), inner);
    out::text(&pyjson::dumps(&Value::Object(payload), Opts::default()));
}

fn hook_line(a: &args::Args) -> Option<(Obj, String)> {
    let data = read_input()?;
    let line = answer(&data, a.value("plugin").unwrap_or(""), a.value("root").unwrap_or(""), a.flag("register"), None)?;
    Some((data, line))
}

/// Longest wait for the KB line; it reads the file times of the whole KB.
const KB_WAIT: Duration = Duration::from_millis(2500);

/// The KB line of a new session. q-kb has no hook of its own in 4.0.0: the router says the line of `q hook kb-session`
/// while q-kb is on. A folder install writes that hook into the settings of the project, and then the router leaves it.
fn kb_note(data: Obj, root_arg: &str, register_only: bool) -> Option<String> {
    if register_only || !wants_kb_note(&data, root_arg) {
        return None;
    }
    let project = project_of(root_arg, data.get("cwd").and_then(Value::as_str).unwrap_or(""));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(crate::kb::session_note(project, data)));
    rx.recv_timeout(KB_WAIT).ok().flatten()
}

fn wants_kb_note(data: &Obj, root_arg: &str) -> bool {
    if data.get("hook_event_name").and_then(Value::as_str) != Some("SessionStart") || !fresh_start(data) {
        return false;
    }
    let project = project_of(root_arg, data.get("cwd").and_then(Value::as_str).unwrap_or(""));
    if !enabled_plugins(&project).contains("q-kb") {
        return false;
    }
    let claude = project.join(".claude");
    let files = [claude_home().join("settings.json"), claude.join("settings.json"), claude.join("settings.local.json")];
    let own = |path: &PathBuf| {
        let settings = Value::Object(config::read_json(path).0.unwrap_or_default());
        let commands = crate::doctor::commands_of(jget(&settings, &["hooks"]));
        commands.iter().any(|(_, c)| c.contains("kb-session") || c.contains("kb_session.py"))
    };
    !files.iter().any(own)
}

// ---------------------------------------------------------------- selftest

/// (ok, ms, detail): the router path in a temporary state folder and project; reads no user file but the switch files
/// (a chat command about the auto switches gets its line even when they are off).
pub fn selftest() -> (bool, f64, String) {
    let start = Instant::now();
    let (ok, detail) = match qfs::temp_dir("aiskills-selftest-") {
        Ok(folder) => {
            let r = selftest_steps(&folder);
            let _ = std::fs::remove_dir_all(&folder);
            match r {
                Ok(steps) => {
                    let words = steps.iter().map(|(n, ok)| format!("{n} {}", if *ok { "ok" } else { "FAIL" }));
                    (steps.iter().all(|s| s.1), words.collect::<Vec<_>>().join(", "))
                }
                Err(e) => (false, e.msg),
            }
        }
        Err(e) => (false, e.msg),
    };
    (ok, num::round_n(start.elapsed().as_secs_f64() * 1000.0, 1), detail)
}

fn selftest_steps(folder: &Path) -> Result<Vec<(&'static str, bool)>, QErr> {
    let project = folder.join("project");
    std::fs::create_dir_all(&project)?;
    let state = folder.join("state");
    let sid = format!("selftest-{}", std::process::id());
    let root = project.to_string_lossy().into_owned();
    let event = |extra: &[(&str, &str)]| -> Obj {
        let base = [("session_id", sid.as_str()), ("cwd", root.as_str())];
        base.iter().chain(extra).map(|(k, v)| ((*k).to_owned(), Value::from(*v))).collect()
    };
    let start = event(&[("hook_event_name", "SessionStart"), ("source", "startup")]);
    let line = handle(&start, "q-kb", &root, true, Some(&state));
    let store = Store::new(&qfs::abspath(&project), Some(&state));
    let known = store.session(&sid).get("plugins").is_some_and(|p| p.get("q-kb").is_some());
    let prompt = event(&[("hook_event_name", "UserPromptSubmit"), ("prompt", "auto status")]);
    let first = handle(&prompt, ROUTER, &root, false, Some(&state));
    let again = handle(&prompt, ROUTER, &root, false, Some(&state));
    Ok(vec![
        ("register", line.is_empty() && known),
        ("line", first.contains("status --json")),
        ("once", again.is_empty()),
        ("turn", int_of(store.session(&sid).get("turn")) == 1),
    ])
}

const SELFTEST: Spec = Spec::new("q selftest", &[Opt::flag("json")], &[]);

fn cmd_selftest(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SELFTEST, argv)? else { return Ok(0) };
    let (ok, ms, detail) = selftest();
    let other = other_q().map(|p| format!("another q comes first on PATH: {}", p.display()));
    if a.flag("json") {
        let mut info = obj! {"schema" => 1, "ok" => ok, "ms" => pyjson::f64_value(ms), "detail" => detail};
        if let (Some(o), Some(m)) = (other, info.as_object_mut()) {
            m.insert("warnings".into(), Value::from(vec![o]));
        }
        out::line(&pyjson::dumps(&info, Opts::default()));
    } else {
        out::line(&format!("selftest: {} {ms:.1} ms ({detail})", if ok { "OK" } else { "FAIL" }));
        if let Some(o) = other {
            out::line(&format!("warning: {o}"));
        }
    }
    Ok(if ok { 0 } else { 1 })
}

// ---------------------------------------------------------------- commands

fn last_runs(project: &Path) -> Vec<(String, f64)> {
    let mut last: Vec<(String, f64)> = Vec::new();
    for entry in Store::new(project, None).sessions().values() {
        for (key, ts) in entry.get("last").and_then(Value::as_object).into_iter().flatten() {
            let Some(ts) = ts.as_f64() else { continue };
            match last.iter_mut().find(|(k, _)| k == key) {
                Some(l) => l.1 = l.1.max(ts),
                None => last.push((key.clone(), ts)),
            }
        }
    }
    last
}

fn print_status(project: &Path, as_json: bool) {
    let eff = effective(project);
    let last = last_runs(project);
    let run_of = |key: &str| last.iter().find(|(k, _)| k == key).map(|(_, t)| local_iso(*t));
    let rows = ITEMS.iter().zip(&eff.items);
    if as_json {
        let items: Vec<Value> = rows
            .map(|(i, (key, on, by))| {
                obj! {"key" => *key, "n" => i.n, "on" => *on, "decided_by" => by.clone(), "last_run" => run_of(key)}
            })
            .collect();
        let files: Obj = eff.paths.iter().map(|(s, p)| ((*s).to_owned(), Value::from(p.to_string_lossy()))).collect();
        let info = obj! {
            "schema" => 1, "enabled" => eff.enabled, "enabled_by" => eff.enabled_by.clone(),
            "session_line" => eff.session_line, "items" => items, "warnings" => eff.warnings.clone(),
            "files" => Value::Object(files),
        };
        out::line(&pyjson::dumps(&info, Opts::utf8()));
        return;
    }
    out::line(&format!("auto: {} (decided by {})", if eff.enabled { "on" } else { "OFF" }, eff.enabled_by));
    for (i, (key, on, by)) in rows {
        let state = if *on { "on" } else { "OFF" };
        out::line(&format!("{:<3}{key:<15} {state:<4} {by:<12} {}", i.n, run_of(key).unwrap_or_else(|| "-".into())));
    }
    for warn in &eff.warnings {
        out::line(&format!("warning: {warn}"));
    }
}

/// Write one switch into the file of the chosen scope; the file is created when missing, never replaced when it is
/// broken.
fn switch(project: &Path, on: bool, target: &str, scope: &str, as_json: bool) -> Result<i32, QErr> {
    let keys = keys();
    if target != "all" && !keys.contains(&target) {
        let known = keys.join(", ");
        return Err(QErr::usage(format!("unknown key {}; use one of: {known}, all", text::repr(target))));
    }
    let hint_too = scope == "project" && (target == hint::KEY || target == "all" && on && hint::is_off(project));
    if hint_too {
        hint::set_project(project, on)?;
    }
    if scope == "project" && target == hint::KEY {
        print_status(project, as_json);
        return Ok(0);
    }
    let (mut data, warn) = read_switch(&switch_source(scope, project));
    if let Some(w) = warn {
        return Err(QErr::usage(format!("not written: {w}")));
    }
    data.entry("schema").or_insert_with(|| Value::from(1));
    if let Some(items) = sub_map(&mut data, "items") {
        if target != "all" {
            items.insert(target.to_owned(), Value::from(on));
        } else if on {
            let here = keys.iter().filter(|k| scope == "user" || **k != hint::KEY);
            *items = here.map(|k| ((*k).to_owned(), Value::from(true))).collect();
        }
    }
    if target == "all" {
        data.insert("enabled".into(), Value::from(on));
    }
    let body = pyjson::dumps(&Value::Object(data), Opts::utf8().indent(2)) + "\n";
    write_atomic(&switch_path(scope, project), &body)?;
    print_status(project, as_json);
    Ok(0)
}

const AUTO_OPTS: &[Opt] = &[Opt::value("scope").choices(&SCOPES), Opt::flag("json"), Opt::value("root")];
const AUTO_STATUS: Spec = Spec::new("q auto status", AUTO_OPTS, &[]);
const AUTO_SWITCH: Spec = Spec::new("q auto on|off", AUTO_OPTS, &[Pos::one("target")]);
const AUTO_USAGE: &str = "usage: q auto status|on|off [<key>|all] [--scope user|project] [--json] [--root <project>]";

fn cmd_auto(argv: &[String]) -> Result<i32, QErr> {
    let Some((cmd, rest)) = argv.split_first() else { return Err(QErr::usage(AUTO_USAGE)) };
    let spec = match cmd.as_str() {
        "status" => &AUTO_STATUS,
        "on" | "off" => &AUTO_SWITCH,
        "-h" | "--help" => {
            out::line(AUTO_USAGE);
            return Ok(0);
        }
        _ => return Err(QErr::usage(AUTO_USAGE)),
    };
    let Some(a) = args::parse(spec, rest)? else { return Ok(0) };
    let project = project_of(a.value("root").unwrap_or(""), "");
    if cmd == "status" {
        print_status(&project, a.flag("json"));
        return Ok(0);
    }
    switch(&project, cmd == "on", a.pos("target").unwrap_or(""), a.value("scope").unwrap_or("user"), a.flag("json"))
}

/// `cmd` = the command words after `q` (this module serves several commands).
pub fn run(cmd: &str, argv: &[String]) -> Result<i32, QErr> {
    match cmd {
        "auto" => cmd_auto(argv),
        "selftest" => cmd_selftest(argv),
        _ => {
            run_hook(argv);
            Ok(0)
        }
    }
}

#[cfg(test)]
mod behaviour;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statics_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn paths_of_a_command() {
        let exts = [".md", ".xlsx", ".docx"];
        for (command, want) in [
            ("cat a.md docs/b.MD > out/c.xlsx", &["a.md", "docs/b.MD", "out/c.xlsx"][..]),
            ("x --out=docs/a.md;y 'b c.md' (d.docx)", &["docs/a.md", "c.md", "d.docx"]),
            (r"copy reports\a.xlsx ..\x\b.md", &[r"reports\a.xlsx", r"..\x\b.md"]),
            ("報告/週報.md と a.md", &["報告/週報.md", "a.md"]),
            // an extension that goes on is none; an extension alone is no path
            ("a.mdx a.md.bak a.md5 .md x/.md .md/a.md .md-a.md", &["x/.md", ".md/a.md", ".md-a.md"]),
            ("a.md/b.md a.md-b.md a.md:b", &["a.md", "/b.md", "a.md", "-b.md", "a.md"]),
            ("ls -la", &[]),
        ] {
            assert_eq!(paths_in(command, &exts), want, "{command}");
        }
        assert!(paths_in("a.md", &[]).is_empty());
        for n in [100, 1900] {
            let long = format!("{} > docs/a.md", "abcdefghi/".repeat(n));
            assert_eq!(paths_in(&long, &exts), ["docs/a.md"], "a long run without a path does not stop the search");
        }
    }

    #[test]
    fn synced_plugins_are_on() {
        let top = qfs::temp_dir("qhook-synced-").unwrap();
        let (home, project) = (top.join("home"), top.join("project"));
        let write = |path: PathBuf, body: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        };
        let plugin = |dir: &str, body: &str| {
            write(home.join("plugins/synced/acct").join(dir).join(".claude-plugin/plugin.json"), body);
        };
        plugin("11-aa", r#"{"name": "q-core"}"#);
        plugin("22-bb", r#"{"name": "q-kb"}"#);
        plugin("33-cc", r#"{"name": "q-lab", "defaultEnabled": false}"#);
        plugin("44-dd", r#"{"name": "other"}"#);
        plugin("55-ee", "broken");
        let on = || enabled_with(&home, &project).into_iter().collect::<Vec<_>>();
        assert_eq!(on(), ["q-core", "q-kb"]);
        // each key speaks for its own copy; the nearest scope wins
        let user = r#"{"enabledPlugins": {"q-core@qkit": false, "q-kb@synced": false, "q-lab@synced": true}}"#;
        write(home.join("settings.json"), user);
        assert_eq!(on(), ["q-core", "q-lab"]);
        let near = r#"{"enabledPlugins": {"q-kb@synced": true, "q-flow@synced": true}}"#;
        write(project.join(".claude/settings.json"), near);
        assert_eq!(on(), ["q-core", "q-kb", "q-lab"], "a key without a synced folder turns nothing on");
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn another_q_on_path() {
        let top = qfs::temp_dir("qhook-path-").unwrap();
        let name = if cfg!(windows) { "q.exe" } else { "q" };
        let put = |dir: &str, body: &str| {
            let d = top.join(dir);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(name), body).unwrap();
            d
        };
        let (own, copy, alien) = (put("plugin/bin", "me"), put("copy", "me"), put("alien", "it"));
        let me = own.join(name);
        let find = |dirs: &[&PathBuf], root: Option<&Path>| other_on(&std::env::join_paths(dirs).unwrap(), &me, root);
        assert_eq!(find(&[&alien, &own], None), Some(alien.join(name)));
        assert_eq!(find(&[&own, &alien], None), None);
        assert_eq!(find(&[&copy, &alien], None), None, "the same program under another path");
        assert_eq!(find(&[&alien], Some(&top)), Some(alien.join(name)));
        // the Linux binary in bin/<arch>/ is started through bin/q: that file is ours although it differs
        std::fs::write(own.join(name), "stub").unwrap();
        let deep = put("plugin/bin/x64", "me").join(name);
        assert_eq!(other_on(own.as_os_str(), &deep, Some(&top.join("plugin"))), None);
        assert_eq!(find(&[&top], None), None);
        std::fs::remove_dir_all(&top).unwrap();
    }
}
