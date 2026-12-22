//! Port of plugins/q-flow/scripts/cardflow/trash.py @47b9565541cc (RS-07).
//!
//! Safe clean-up: move files and folders to a trash folder, list them, restore them within the keep window, purge old
//! trash days, and scan for clean-up candidates (read-only). The rules are in `data/help/trash.txt`.

use crate::core;
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Value};
use qlib::re::StaticRe;
use qlib::time::{self, PyDt};
use qlib::{config, fs as qfs, glob, hash, obj, re_static, text};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const CONFIG_REL: &str = core::CFG_REL;
const FLOW_FILES: &[&str] =
    &[".workflow/workflow.config.json", ".workflow/install-record.json", ".workflow/scripts/", ".workflow/backup/"];
const DEFAULT_TRASH: &str = ".workflow/trash";
const OLD_DEFAULT_TRASH: &str = "_trash"; // schema 1 config files
const OLD_DEFAULT_SCRIPTS: &str = "scripts/process";
const DEFAULT_KEEP_DAYS: i64 = 7;
const DEFAULT_OLDER_DAYS: i64 = 14;
const DEFAULT_TEMP: &[&str] = &["*.tmp", "_tmp*", "~$*"];
const DEFAULT_EXTRACTED: &[&str] = &["_extracted"];
const SCAN_DEFAULT_LIMIT: i64 = 20;
const SCREEN_LINES: i64 = 40;
const SCAN_FIXED_LINES: i64 = 6; // summary, header, "more", two "next" lines, "full list"
const JSON_MAX_CHARS: usize = 29000;
const LOG_NAME: &str = "TRASH-LOG.md";
const LOG_HEADER: &str = "# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n\
     | Time | Action | Id | Original path | Trash path | Size | Reason | By |\n|---|---|---|---|---|---|---|---|\n";
/// The log lines of the command that is running now; what a stopped command leaves here is settled by the next one.
const PENDING_NAME: &str = "TRASH-PENDING.md";
/// A copy to another volume grows under this name (+ id) next to its target, and gets its real name when it is whole.
const PART: &str = ".trash-part-";
/// A day folder that is being deleted; from the rename on, none of its items can be restored.
const DOOMED: &str = ".purge-";
/// What a trash folder may hold before its first item.
const OWN_NAMES: &[&str] = &[".gitignore", ".gitkeep", "README.md", ".qkit-trash.lock", PENDING_NAME];
const TIME_FORM: &str = "%Y-%m-%d %H:%M:%S";
const REASON_MAX: usize = 200;
const BY_MAX: usize = 64;

re_static!(DAY_RE, r"^[0-9]{8}$");
re_static!(ID_RE, r"^[0-9]{8}-[0-9]{6}-[0-9]{2,}$");
re_static!(LOG_LINE_RE, r"^\| [0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2} \|");
re_static!(SUFFIX_RE, r" \(([0-9]{1,9})\)");

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&DAY_RE, &ID_RE, &LOG_LINE_RE, &SUFFIX_RE]
}

fn is(re: &'static StaticRe, t: &str) -> bool {
    re.get().is_some_and(|r| r.is_match(t))
}

/// A path, a log entry or the project setup is not accepted; the text is the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<Refused> for QErr {
    fn from(e: Refused) -> QErr {
        QErr::refused(e.0)
    }
}

/// Why a command stopped: a wrong option or config value (exit 2) or a refusal of the setup (exit 1).
enum Stop {
    Usage(String),
    Refused(String),
}

impl From<Refused> for Stop {
    fn from(e: Refused) -> Stop {
        Stop::Refused(e.0)
    }
}

fn usage<T>(why: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Usage(why.into()))
}

fn refuse<T>(why: impl Into<String>) -> Result<T, Refused> {
    Err(Refused(why.into()))
}

/// Text for one output line: a control character becomes `?`.
pub fn shown(arg: &str) -> String {
    arg.chars().map(|c| if c.is_ascii_control() { '?' } else { c }).collect()
}

fn out(line: impl AsRef<str>) {
    core::out(shown(line.as_ref()));
}

/// Python's exception class name for an I/O error, as the messages show it.
fn os_name(e: &io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::NotFound => "FileNotFoundError",
        ErrorKind::PermissionDenied => "PermissionError",
        ErrorKind::AlreadyExists => "FileExistsError",
        ErrorKind::NotADirectory => "NotADirectoryError",
        ErrorKind::IsADirectory => "IsADirectoryError",
        // a file that another program holds open (sharing / lock violation)
        _ if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) => "PermissionError",
        _ => "OSError",
    }
}

/// `exc.strerror`: the words of the system without the number.
fn os_words(e: &io::Error) -> String {
    let full = e.to_string();
    let cut = e.raw_os_error().and_then(|n| full.strip_suffix(&format!(" (os error {n})")).map(str::to_owned));
    cut.unwrap_or(full).trim_end_matches(['.', ' ']).to_owned()
}

// ---------------------------------------------------------------- path rules

/// True for a symbolic link, a junction or any other reparse point; never follows it. Unreadable -> true.
pub fn is_link(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(md) => core::is_link_meta(&md),
        Err(e) => !matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory),
    }
}

/// A folder itself, not a link to one.
fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|md| md.is_dir() && !core::is_link_meta(&md))
}

/// The part of `path` below `prefix` (native separators; '' for `prefix` itself), `None` when `path` is not `prefix`
/// or below it. Both must be `abspath` results. Compared name by name, in any letter case on Windows.
pub fn under(path: &Path, prefix: &Path) -> Option<String> {
    let names = |p: &Path| -> Vec<String> {
        let t = p.to_string_lossy().into_owned();
        t.trim_end_matches(std::path::is_separator).split(std::path::is_separator).map(str::to_owned).collect()
    };
    let (path, prefix) = (names(path), names(prefix));
    let same =
        path.len() >= prefix.len() && path.iter().zip(&prefix).all(|(a, b)| qfs::normcase(a) == qfs::normcase(b));
    let rest = path.get(prefix.len()..).filter(|_| same)?;
    Some(rest.join(std::path::MAIN_SEPARATOR_STR))
}

/// The names of a relative path with '/' or native separators.
fn split(rel: &str) -> Vec<String> {
    rel.split(['/', std::path::MAIN_SEPARATOR]).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

/// Parts of a relative path written with / or \ (config value or log entry); refused when it is not a plain path below
/// the project (absolute, drive letter, '..', empty).
fn clean_parts(value: &str, what: &str) -> Result<Vec<String>, Refused> {
    if text::strip(value).is_empty() {
        return refuse(format!("{what} is empty or not text"));
    }
    let slashed = value.replace('\\', "/");
    let t = text::strip(&slashed);
    let drive = t.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && t.as_bytes().get(1) == Some(&b':');
    if t.starts_with('/') || drive {
        return refuse(format!("{what} is not a relative path"));
    }
    let parts: Vec<String> = t.split('/').filter(|p| !matches!(*p, "" | ".")).map(str::to_owned).collect();
    if parts.is_empty() || parts.iter().any(|p| p == "..") {
        return refuse(format!("{what} is not a path below the project root"));
    }
    Ok(parts)
}

/// `clean_parts` of a config value, which may be of any type.
fn clean_value(value: Option<&Value>, what: &str) -> Result<Vec<String>, Refused> {
    clean_parts(value.and_then(Value::as_str).unwrap_or(""), what)
}

/// One form for all spellings that a file system may take for the same name: letter case (upper, then lower, one
/// character for one, as NTFS does it) and composed / decomposed accents. Two names with one form are treated as one,
/// which can only protect more.
fn fold(name: &str) -> String {
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    fn one(mut c: impl Iterator<Item = char>) -> Option<char> {
        c.next().filter(|_| c.next().is_none())
    }
    let lower = |c: char| {
        let up = one(c.to_uppercase()).unwrap_or(c);
        one(up.to_lowercase()).unwrap_or(up)
    };
    text::nfc(&text::nfc(name).chars().map(lower).collect::<String>())
}

/// `fold` of every name of a '/' path. Windows opens `name.`, `name ` and `name:stream` as `name`: compared as `name`.
fn key(rel: &str) -> String {
    let name = |n: &str| {
        let cut = n.split(':').next().unwrap_or(n).trim_end_matches(['.', ' ']);
        fold(if cfg!(windows) && !cut.is_empty() { cut } else { n })
    };
    rel.trim_end_matches('/').split('/').map(name).collect::<Vec<_>>().join("/")
}

/// `inner` is `outer` or lies below it (both are `key`s).
fn within(inner: &str, outer: &str) -> bool {
    inner.strip_prefix(outer).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// True when `rel` is `entry`, lies below it, or holds it (any letter case, '/' separators).
fn overlaps(rel: &str, entry: &str) -> bool {
    let (r, e) = (key(rel), key(entry));
    within(&r, &e) || within(&e, &r)
}

/// One entry of a protection list: a path (covers itself, everything below it, and a folder that holds it), or a
/// pattern with `*` `?` `[` (covers what it matches and everything below; the literal name with these characters too).
struct Entry {
    text: String,
    key: String,
    glob: Option<glob::Pattern>,
}

impl fmt::Debug for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.text, f)
    }
}

impl Entry {
    fn new(text: &str) -> Entry {
        let e = fold(text.trim_end_matches('/'));
        let glob = e.contains(['*', '?', '[']).then(|| glob::Pattern::new(&e, false));
        Entry { text: text.to_owned(), key: key(text), glob }
    }

    /// `rel` is a `key`.
    fn covers(&self, rel: &str) -> bool {
        let Some(glob) = &self.glob else {
            return within(rel, &self.key) || within(&self.key, rel);
        };
        let ends = rel.match_indices('/').map(|(i, _)| i).chain([rel.len()]);
        within(rel, &self.key) || ends.filter_map(|i| rel.get(..i)).any(|p| glob.matches(p))
    }
}

/// Reason why `rel` ('/' separators) may never be moved or written, else `None`.
pub fn protection(project: &Project, rel: &str) -> Option<String> {
    let hit = |rel: &str| {
        let k = key(rel);
        if k.split('/').any(|p| p == ".git") {
            return Some(".git (version control data)".to_owned());
        }
        if within(&k, &project.trash_key) || within(&project.trash_key, &k) {
            return Some("the trash folder or a folder that holds it".to_owned());
        }
        if let Some(e) = project.flow_files.iter().find(|e| e.covers(&k)) {
            return Some(format!("flow file: {}", e.text));
        }
        project.protected.iter().find(|e| e.covers(&k)).map(|e| format!("protected path: {}", e.text))
    };
    hit(rel).or_else(|| {
        // Windows also opens a file by its short name (GIT~1): ask for the real one
        if !cfg!(windows) || !rel.contains('~') {
            return None;
        }
        let real = under(&qfs::realpath(&core::join(&project.base, rel)), &project.base)?;
        hit(&split(&real).join("/"))
    })
}

/// The `trash.scan.never` entry that covers `rel` ('/' separators), else `None`.
fn never_reason<'a>(project: &'a Project, rel: &str) -> Option<&'a str> {
    let k = key(rel);
    project.never.iter().find(|e| e.covers(&k)).map(|e| e.text.as_str())
}

/// Project root, trash folder and protection lists read from .workflow/workflow.config.json.
#[derive(Debug)]
pub struct Project {
    /// The root as given (absolute) and its real path; `base` is the one files are used through.
    pub root: PathBuf,
    pub base: PathBuf,
    trash_rel: String,
    trash_key: String,
    trash_dir: PathBuf,
    log_path: PathBuf,
    protected: Vec<Entry>,
    flow_files: Vec<Entry>,
    keep_days: i64,
    /// `trash.keep_days` is there but is no whole number of 1 or more: the default holds, and purge wants `--days`.
    keep_wrong: bool,
    scan_raw: Option<Value>,
    tasks_value: String,
    ignore_names: Vec<String>,
    never: Vec<Entry>,
    never_error: Option<String>,
}

/// The folders `parts` below `base` that exist are real folders; else the reason, with `what` in front.
fn real_folders(base: &Path, parts: &[String], what: &str) -> Result<(), Refused> {
    let mut cur = base.to_path_buf();
    for part in parts {
        cur.push(part);
        if is_link(&cur) {
            return refuse(format!("{what} goes through a link (symlink / junction)"));
        }
        if !core::lexists(&cur) {
            break;
        }
        if !is_dir(&cur) {
            return refuse(format!("{what} is not a folder"));
        }
    }
    Ok(())
}

impl Project {
    pub fn new(root: &Path) -> Result<Project, Refused> {
        let root = qfs::abspath(root);
        let base = qfs::realpath(&root);
        let cfg_path = core::join(&base, CONFIG_REL);
        if is_link(&cfg_path) {
            return refuse(format!("{CONFIG_REL} is a link"));
        }
        let data = match config::read_json(&cfg_path) {
            (Some(data), _) => data,
            (None, Some(error)) => return refuse(error),
            (None, None) => return refuse(format!("no {CONFIG_REL} in the project root")),
        };
        let none = Map::new();
        let group = |name: &str| data.get(name).and_then(Value::as_object).unwrap_or(&none);
        let (paths, trash, zones) = (group("paths"), group("trash"), group("zones"));
        let old_layout = core::s(data.get("schema")) == "1"; // a schema 1 file keeps the old default folders

        let default = Value::from(if old_layout { OLD_DEFAULT_TRASH } else { DEFAULT_TRASH });
        let parts = clean_value(paths.get("trash").filter(|v| pyjson::truthy(v)).or(Some(&default)), "paths.trash")?;
        if parts.iter().any(|p| key(p) == ".git") {
            return refuse("paths.trash is inside .git");
        }
        real_folders(&base, &parts, "paths.trash")?;
        let trash_dir = base.join(parts.iter().collect::<PathBuf>());

        let mut protected = Vec::new();
        match data.get("protected_paths") {
            None => {}
            Some(Value::Array(list)) => {
                for entry in list {
                    let Some(e) = entry.as_str() else {
                        return refuse("protected_paths holds a value that is not text");
                    };
                    let slashed = e.replace('\\', "/");
                    let mut e = text::strip(&slashed);
                    while let Some(rest) = e.strip_prefix("./") {
                        e = rest;
                    }
                    let e = e.trim_start_matches('/');
                    if !e.is_empty() {
                        protected.push(Entry::new(e));
                    }
                }
            }
            Some(_) => return refuse("protected_paths is not a list"),
        }

        let mut flow_files: Vec<Entry> = FLOW_FILES.iter().map(|f| Entry::new(f)).collect();
        let scripts = paths.get("scripts").filter(|v| pyjson::truthy(v)).and_then(Value::as_str);
        let scripts = scripts.or(if old_layout { Some(OLD_DEFAULT_SCRIPTS) } else { None });
        if let Some(scripts) = scripts.filter(|t| !text::strip(t).is_empty()) {
            let entry = clean_parts(scripts, "paths.scripts")?.join("/") + "/";
            if !FLOW_FILES.iter().any(|f| core::ieq(f, &entry)) {
                flow_files.push(Entry::new(&entry));
            }
        }

        // a number beyond i64 is a keep window that never ends
        let keep = trash.get("keep_days").map(|v| match v {
            Value::Number(n) if n.is_i64() => n.as_i64().filter(|n| *n >= 1),
            Value::Number(n) => n.as_f64().filter(|n| *n > 1e18).map(|_| i64::MAX),
            _ => None,
        });

        let ignore_names = match zones.get("ignore") {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_lowercase).collect(),
            _ => core::DEFAULT_IGNORE.iter().map(|n| (*n).to_owned()).collect(),
        };
        let scan_raw = trash.get("scan").filter(|v| !v.is_null()).cloned();
        let (never, never_error) = match never_list(scan_raw.as_ref()) {
            Ok(list) => (list, None),
            Err(why) => (Vec::new(), Some(why.0)),
        };
        Ok(Project {
            trash_key: key(&parts.join("/")),
            trash_rel: parts.join("/"),
            log_path: trash_dir.join(LOG_NAME),
            trash_dir,
            protected,
            flow_files,
            keep_days: keep.flatten().unwrap_or(DEFAULT_KEEP_DAYS),
            keep_wrong: keep == Some(None),
            tasks_value: paths.get("tasks").and_then(Value::as_str).unwrap_or("").to_owned(),
            scan_raw,
            ignore_names,
            never,
            never_error,
            root,
            base,
        })
    }

    fn trash_path(&self, trash_rel: &str) -> PathBuf {
        core::join(&self.trash_dir, trash_rel)
    }

    /// The names from the project root to an item of the trash.
    fn trash_parts(&self, trash_rel: &str) -> Vec<String> {
        split(&format!("{}/{trash_rel}", self.trash_rel))
    }
}

/// `trash.scan.never`. Fail closed: an entry that is not a plain path below the project ("", ".", "../x", "/x", "C:x")
/// would protect nothing, so the whole list is a config error and every move, restore and scan is refused.
fn never_list(scan: Option<&Value>) -> Result<Vec<Entry>, Refused> {
    let Some(scan) = scan else { return Ok(Vec::new()) };
    let Some(scan) = scan.as_object() else {
        return refuse(format!("trash.scan is not an object; fix it in {CONFIG_REL}"));
    };
    let wrong = || format!("trash.scan.never must be a list of paths or globs (text); fix it in {CONFIG_REL}");
    let list = match scan.get("never") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(list)) => list,
        Some(_) => return refuse(wrong()),
    };
    let texts: Option<Vec<&str>> = list.iter().map(Value::as_str).collect();
    let Some(texts) = texts else { return refuse(wrong()) };
    let entry = |e: &&str| match clean_parts(e, &format!("trash.scan.never entry '{e}'")) {
        Ok(parts) => Ok(Entry::new(&parts.join("/"))),
        Err(why) => refuse(format!(
            "{why}; write a path below the project root such as \"keep\" or \"**/in\" and fix it in {CONFIG_REL}"
        )),
    };
    texts.iter().map(entry).collect()
}

/// Parts of a command-line path below the project root (relative paths start at `cwd`).
fn arg_parts(project: &Project, arg: &str, cwd: &Path) -> Result<Vec<String>, Refused> {
    if text::strip(arg).is_empty() {
        return refuse("empty path");
    }
    if arg.contains(['*', '?']) {
        return refuse("wildcards are not accepted");
    }
    let full = qfs::abspath(&cwd.join(arg));
    match under(&full, &project.root).or_else(|| under(&full, &project.base)) {
        Some(rel) => Ok(rel.split(std::path::MAIN_SEPARATOR).filter(|p| !p.is_empty()).map(str::to_owned).collect()),
        None => refuse("outside the project root"),
    }
}

/// A name that Windows does not open as written: a trailing dot or space is dropped, `a:b` is a stream of `a`, and a
/// device name is a device with any extension.
fn windows_alias(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    let port = ["COM", "LPT"].iter().find_map(|p| stem.strip_prefix(p));
    name.ends_with(['.', ' '])
        || name.contains(':')
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || port.is_some_and(|n| "1 2 3 4 5 6 7 8 9 \u{b9} \u{b2} \u{b3}".split(' ').any(|d| d == n))
}

/// `(rel, full path)` when the item may be moved from there / to there; refused otherwise. Links are checked on every
/// part that exists; the full path must be the item's real path. `check_never` is false for scan, which tests the
/// never-list itself (to count it).
fn check_parts(
    project: &Project,
    parts: &[String],
    must_exist: bool,
    check_never: bool,
) -> Result<(String, PathBuf), Refused> {
    if parts.is_empty() {
        return refuse("the project root itself");
    }
    if parts.iter().any(|p| p.contains(|c: char| matches!(c, '|' | '\\' | ':') || c.is_ascii_control())) {
        return refuse("unsupported character in the path (| : \\ or a control character)");
    }
    let rel = parts.join("/");
    if text::strip(&rel) != rel {
        return refuse("unsupported name (a space at the start or the end is lost in the log)");
    }
    if cfg!(windows) && parts.iter().any(|p| windows_alias(p)) {
        return refuse("unsupported name (Windows reads it as another name or as a device)");
    }
    if let Some(reason) = protection(project, &rel) {
        return refuse(reason);
    }
    if check_never {
        if let Some(error) = &project.never_error {
            return refuse(error.as_str());
        }
        if let Some(hit) = never_reason(project, &rel) {
            return refuse(format!("never-list (trash.scan.never): {hit}"));
        }
    }
    let mut full = project.base.clone();
    let mut exists = true;
    for (i, part) in parts.iter().enumerate() {
        full.push(part);
        if exists && is_link(&full) {
            let here: Vec<&str> = parts.iter().take(i + 1).map(String::as_str).collect();
            return refuse(format!("link (symlink / junction): {}", here.join("/")));
        }
        exists = exists && core::lexists(&full);
    }
    if must_exist && !exists {
        return refuse("not found");
    }
    let plain = |p: &Path| qfs::normcase(&p.to_string_lossy());
    if exists && plain(&qfs::realpath(&full)) != plain(&full) {
        return refuse("not the real path of the item (short name or link)");
    }
    Ok((rel, full))
}

fn mtime(md: &fs::Metadata) -> f64 {
    md.modified().map_or(0.0, |t| match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64(),
        Err(e) => -e.duration().as_secs_f64(),
    })
}

/// The volume a folder is on (Windows shows a mounted volume as a reparse point, which counts as a link).
fn volume(md: &fs::Metadata) -> u64 {
    #[cfg(unix)]
    return std::os::unix::fs::MetadataExt::dev(md);
    #[cfg(not(unix))]
    {
        let _ = md;
        0
    }
}

struct Tree {
    bytes: u64,
    files: u64,
    /// The newest modification time (seconds) of the item, its folders and files.
    newest: f64,
}

/// Size of a file or folder tree, walked without following links. Refused when a link or another volume is inside, or
/// (`check_names`) an item that may never be moved.
fn scan_tree(project: &Project, full: &Path, rel: &str, check_names: bool) -> Result<Tree, Refused> {
    let unread = |e: io::Error| Refused(format!("cannot be read ({})", os_name(&e)));
    let top = fs::symlink_metadata(full).map_err(unread)?;
    if core::is_link_meta(&top) {
        return refuse(format!("link (symlink / junction): {rel}"));
    }
    let mut tree = Tree { bytes: 0, files: 0, newest: mtime(&top) };
    if !top.is_dir() {
        return Ok(Tree { bytes: top.len(), files: 1, ..tree });
    }
    let home = fs::symlink_metadata(full.parent().unwrap_or(full)).map_err(unread)?;
    if volume(&home) != volume(&top) {
        return refuse(format!("a mount point: {rel}"));
    }
    let mut stack = vec![(full.to_path_buf(), rel.to_owned())];
    while let Some((folder, frel)) = stack.pop() {
        let mut entries: Vec<fs::DirEntry> = fs::read_dir(&folder).and_then(Iterator::collect).map_err(unread)?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for e in entries {
            let erel = format!("{frel}/{}", e.file_name().to_string_lossy());
            // by path: Windows keeps an old folder time in the listing of the parent folder
            let md = fs::symlink_metadata(e.path()).map_err(unread)?;
            if core::is_link_meta(&md) {
                return refuse(format!("holds a link (symlink / junction): {erel}"));
            }
            if check_names {
                if let Some(reason) = protection(project, &erel) {
                    return refuse(format!("holds {reason}"));
                }
                if let Some(hit) = never_reason(project, &erel) {
                    return refuse(format!("holds never-list (trash.scan.never): {hit}"));
                }
            }
            tree.newest = tree.newest.max(mtime(&md));
            if !md.is_dir() {
                tree.bytes += md.len();
                tree.files += 1;
            } else if volume(&md) != volume(&top) {
                return refuse(format!("holds a mount point: {erel}"));
            } else {
                stack.push((e.path(), erel));
            }
        }
    }
    Ok(tree)
}

/// `os.path.splitext`: dots at the start of the name do not count.
fn splitext(name: &str) -> (&str, &str) {
    let lead = name.len() - name.trim_start_matches('.').len();
    match name.rfind('.') {
        Some(i) if i > lead => name.split_at(i),
        _ => (name, ""),
    }
}

fn suffixed(name: &str, n: u32, is_dir: bool) -> String {
    if n == 1 {
        return name.to_owned();
    }
    let (stem, ext) = if is_dir { (name, "") } else { splitext(name) };
    format!("{stem} ({n}){ext}")
}

/// Free trash path (relative to the trash folder) for an item. `taken` holds the `key`s of the items in the trash and
/// of this call. No item goes below another one or over one that is there: else a restore of the first would bring
/// back more than was moved. A name that is taken gets a suffix, a folder on the way too.
fn plan_target(
    project: &Project,
    parts: &[String],
    is_dir_item: bool,
    day: &str,
    taken: &mut HashSet<String>,
) -> Result<String, Refused> {
    let Some((last, above)) = parts.split_last() else { return refuse("the project root itself") };
    real_folders(&project.trash_dir, &[day.to_owned()], "the trash slot")?;
    let mut rel = day.to_owned();
    'folders: for part in above {
        for n in 1..1000 {
            let next = format!("{rel}/{}", suffixed(part, n, true));
            let full = project.trash_path(&next);
            if is_link(&full) {
                return refuse("the trash slot goes through a link");
            }
            if !taken.contains(&key(&next)) && (is_dir(&full) || !core::lexists(&full)) {
                rel = next;
                continue 'folders;
            }
        }
        return refuse("no free name in the trash");
    }
    for n in 1..1000 {
        let next = format!("{rel}/{}", suffixed(last, n, is_dir_item));
        // is_link: an entry that cannot be read is not free
        let (full, name) = (project.trash_path(&next), key(&next));
        if !core::lexists(&full) && !is_link(&full) && !taken.iter().any(|t| within(t, &name)) {
            taken.insert(name);
            return Ok(next);
        }
    }
    refuse("no free name in the trash")
}

/// True when a trash path is `<yyyyMMdd>/<original path>`, each name with an optional ' (n)'.
fn valid_trash_rel(trash_parts: &[String], orig_parts: &[String]) -> bool {
    let Some((day, trash)) = trash_parts.split_first() else { return false };
    let fits = |(i, (have, name)): (usize, (&String, &String))| {
        let found = SUFFIX_RE.get().map(|r| r.find_iter(have)).unwrap_or_default();
        let mut numbers = found.iter().filter_map(|m| m.group(1)?.parse::<u32>().ok());
        // only the last name may be a file
        let folder = |d: &bool| *d || i + 1 == trash.len();
        have == name
            || numbers.any(|n| [true, false].iter().filter(|d| folder(d)).any(|d| *have == suffixed(name, n, *d)))
    };
    is(&DAY_RE, day)
        && !trash.is_empty()
        && trash.len() == orig_parts.len()
        && trash.iter().zip(orig_parts).enumerate().all(fits)
}

/// The date of a day folder (yyyyMMdd), `None` for any other name.
fn day_date(name: &str) -> Option<PyDt> {
    if !is(&DAY_RE, name) || name.starts_with("0000") {
        return None;
    }
    time::parse_at(name)
}

fn age_days(now: &PyDt, moved: &PyDt) -> i64 {
    (now.naive.date() - moved.naive.date()).num_days()
}

// ---------------------------------------------------------------- moving

type Step<'a> = &'a dyn Fn(&Path, &Path) -> io::Result<()>;
#[cfg(not(windows))]
type TryLock<'a> = &'a dyn Fn(&fs::File) -> Result<(), fs::TryLockError>;

/// The clock, the folder relative paths start at, and the file steps; the tests replace them.
pub(crate) struct Env<'a> {
    pub now: PyDt,
    pub cwd: PathBuf,
    pub link: Step<'a>,
    pub rename: Step<'a>,
    pub same_file: &'a dyn Fn(&Path, &Path) -> bool,
    /// Write the names in a folder to the disk.
    pub flush: &'a dyn Fn(&Path) -> io::Result<()>,
    #[cfg(not(windows))]
    pub try_lock: TryLock<'a>,
    /// How long to wait for another trash command.
    pub wait: Duration,
}

impl Env<'_> {
    pub(crate) fn real(now: PyDt, cwd: PathBuf) -> Env<'static> {
        Env {
            now,
            cwd,
            link: &|a, b| fs::hard_link(a, b),
            rename: &|a, b| fs::rename(a, b),
            same_file: &same_file,
            flush: &flush_folder,
            #[cfg(not(windows))]
            try_lock: &fs::File::try_lock,
            wait: Duration::from_secs(10),
        }
    }
}

/// Windows writes folder changes through its own journal and opens no folder for this.
fn flush_folder(path: &Path) -> io::Result<()> {
    if cfg!(unix) { fs::File::open(path)?.sync_all() } else { Ok(()) }
}

fn same_file(a: &Path, b: &Path) -> bool {
    let len = |p: &Path| fs::symlink_metadata(p).map(|m| m.len()).ok();
    len(a).is_some() && len(a) == len(b) && hash::sha256_file(a).is_ok_and(|h| hash::sha256_file(b) == Ok(h))
}

/// What an item is, to see that the thing that was moved or is deleted is the thing that was checked.
#[derive(Debug, Clone, PartialEq)]
struct Stamp {
    dir: bool,
    len: u64,
    modified: Option<SystemTime>,
    /// Device and inode (Windows: creation time).
    node: (u64, u64),
}

impl Stamp {
    fn new(md: &fs::Metadata) -> Stamp {
        #[cfg(unix)]
        let node = (std::os::unix::fs::MetadataExt::dev(md), std::os::unix::fs::MetadataExt::ino(md));
        #[cfg(windows)]
        let node = (std::os::windows::fs::MetadataExt::creation_time(md), 0);
        Stamp { dir: md.is_dir(), len: md.len(), modified: md.modified().ok(), node }
    }

    /// `None` for a link and for what cannot be read.
    fn of(path: &Path) -> Option<Stamp> {
        fs::symlink_metadata(path).ok().filter(|md| !core::is_link_meta(md)).map(|md| Stamp::new(&md))
    }

    /// The same item at another path. Some network drives number files by path, so an equal time and size will do.
    fn same_item(&self, other: &Stamp) -> bool {
        self.dir == other.dir && (self.node == other.node || (self.modified, self.len) == (other.modified, other.len))
    }
}

#[derive(Debug)]
pub(crate) enum Moved {
    Done,
    /// The item is where it was.
    Failed(String),
    /// The item is at the target; something is left at its old place.
    Partial(String),
}

fn nothing_moved(why: impl fmt::Display) -> Moved {
    Moved::Failed(format!("nothing moved ({why})"))
}

/// The folders that hold `parts` below `base`, made one by one: an existing one must be a real folder, never a link.
/// Returns the full path of `parts`.
fn make_folders(base: &Path, parts: &[String]) -> io::Result<PathBuf> {
    let (mut cur, mut parts) = (base.to_path_buf(), parts.iter().peekable());
    while let Some(part) = parts.next() {
        cur.push(part);
        if parts.peek().is_none() {
            break;
        }
        match fs::create_dir(&cur) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
            Err(_) if is_link(&cur) => return Err(io::Error::other(format!("link on the way: {part}"))),
            Err(e) if !is_dir(&cur) => return Err(e),
            _ => {}
        }
    }
    Ok(cur)
}

/// Give `src` the name `dst`; an existing `dst` is an error. `fs::rename` replaces an existing file, so where the user
/// may make `dst` at any moment (`shared`) a file gets a second name first, which the system refuses when it exists.
/// A drive without hard links falls back to a check and a rename. A folder never replaces a file or a full folder.
fn put(env: &Env, src: &Path, dst: &Path, shared: bool) -> io::Result<()> {
    if let Some(stamp) = Stamp::of(src).filter(|s| shared && !s.dir) {
        match (env.link)(src, dst) {
            Ok(()) => {
                if fs::remove_file(src).is_ok() {
                    return Ok(());
                }
                // src is held by another program or by its folder: take the second name back
                if Stamp::of(dst).is_some_and(|s| s == stamp) {
                    fs::remove_file(dst)?;
                }
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(e),
            Err(_) => {}
        }
    }
    if core::lexists(dst) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    (env.rename)(src, dst)
}

/// Move `src` to `parts` below `base`, never over an existing item. `id` names the copy when the target is on another
/// volume; `placed` is called when that copy has its name and the source is about to be removed.
pub(crate) fn move_item(
    env: &Env,
    src: &Path,
    base: &Path,
    parts: &[String],
    id: &str,
    shared: bool,
    placed: &mut dyn FnMut() -> io::Result<()>,
) -> Moved {
    let dst = match make_folders(base, parts) {
        Ok(dst) => dst,
        Err(e) if e.raw_os_error().is_none() => return nothing_moved(e),
        Err(e) => return nothing_moved(os_name(&e)),
    };
    let Some(before) = Stamp::of(src) else { return nothing_moved("the item is gone or a link") };
    match put(env, src, &dst, shared) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return nothing_moved("the target exists"),
        Err(e) if e.kind() == ErrorKind::CrossesDevices => return copy_move(env, src, base, &dst, id, shared, placed),
        Err(e) => return nothing_moved(os_words(&e)),
        Ok(()) => {}
    }
    if Stamp::of(&dst).is_some_and(|after| before.same_item(&after)) {
        return Moved::Done;
    }
    // between the check and the move something else took the name (a folder on the way became a link): put it back
    match put(env, &dst, src, true) {
        Ok(()) => nothing_moved("the item was replaced while it was moved"),
        Err(_) => Moved::Partial("another item had taken its place and was moved; look at it by hand".into()),
    }
}

/// One copied item of a move to another volume.
struct Copied {
    from: PathBuf,
    to: PathBuf,
    stamp: Stamp,
    rights: fs::Permissions,
}

/// A new folder that only its owner can read while it is filled; it gets the rights of the original at the end.
fn private_folder(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700).create(path);
    #[cfg(not(unix))]
    fs::create_dir(path)
}

/// Copy a file or folder to `to`, a new name; every file is compared with its source after all are copied. Folders
/// come before what is in them.
fn copy_tree(env: &Env, src: &Path, to: &Path) -> io::Result<Vec<Copied>> {
    let mut done = Vec::new();
    let mut stack = vec![(src.to_path_buf(), to.to_path_buf())];
    while let Some((from, to)) = stack.pop() {
        let md = fs::symlink_metadata(&from)?;
        if core::is_link_meta(&md) || !(md.is_dir() || md.is_file()) {
            return Err(io::Error::other("a link or special file cannot be copied"));
        }
        if md.is_dir() {
            private_folder(&to)?;
            for e in fs::read_dir(&from)? {
                let e = e?;
                stack.push((e.path(), to.join(e.file_name())));
            }
        } else {
            fs::copy(&from, &to)?;
            // on the disk before the source goes; on Windows fs::copy keeps the time, and a read-only file cannot be
            // opened for a flush
            if cfg!(unix) {
                let file = fs::File::open(&to)?;
                if let Ok(t) = md.modified() {
                    file.set_modified(t)?;
                }
                file.sync_all()?;
            }
        }
        done.push(Copied { stamp: Stamp::new(&md), rights: md.permissions(), from, to });
    }
    if done.iter().any(|c| !c.stamp.dir && !(env.same_file)(&c.from, &c.to)) {
        return Err(io::Error::other("copy check failed"));
    }
    for c in done.iter().rev().filter(|c| c.stamp.dir) {
        let _ = (env.flush)(&c.to); // a drive may refuse to flush a folder: go on
        if cfg!(unix) {
            fs::set_permissions(&c.to, c.rights.clone())?;
        }
    }
    Ok(done)
}

/// Delete `path`, a file or a folder tree. Links are not followed: `remove_dir_all` takes the link itself away.
fn remove_any(path: &Path) -> io::Result<()> {
    if is_dir(path) { fs::remove_dir_all(path) } else { fs::remove_file(path) }
}

/// Move across volumes: copy, verify every file, give the copy its name, then remove the source.
fn copy_move(
    env: &Env,
    src: &Path,
    base: &Path,
    dst: &Path,
    id: &str,
    shared: bool,
    placed: &mut dyn FnMut() -> io::Result<()>,
) -> Moved {
    let part = dst.with_file_name(format!("{PART}{id}"));
    if core::lexists(&part) {
        return nothing_moved("the target exists");
    }
    let copied = match copy_tree(env, src, &part).and_then(|c| put(env, &part, dst, shared).map(|()| c)) {
        Ok(copied) => copied,
        Err(e) => {
            let left = core::lexists(&part) && remove_any(&part).is_err();
            let left = if left { "; a partial copy is left in the trash" } else { "" };
            let exists = e.kind() == ErrorKind::AlreadyExists;
            let why = if exists { "the target exists".to_owned() } else { os_words(&e) };
            return Moved::Failed(format!("nothing moved{left} ({why})"));
        }
    };
    // the names of the copy are on the disk before the source goes, those of new folders above it too
    for folder in dst.ancestors().skip(1).take_while(|d| under(d, base).is_some()) {
        let _ = (env.flush)(folder);
    }
    if let Err(e) = placed() {
        let why = os_name(&e);
        return Moved::Partial(format!(
            "a verified copy is in place; nothing was removed from the old one ({PENDING_NAME} not written: {why})"
        ));
    }
    // a file that was changed after it was copied stays; so does its folder
    let gone = |c: &Copied| match Stamp::of(&c.from) {
        Some(_) if c.stamp.dir => fs::remove_dir(&c.from).is_ok(),
        Some(now) => now == c.stamp && fs::remove_file(&c.from).is_ok(),
        None => false,
    };
    match copied.iter().rev().filter(|c| !gone(c)).count() {
        0 => Moved::Done,
        n => Moved::Partial(format!(
            "a verified copy is in the trash; {n} item(s) could not be removed from the original place"
        )),
    }
}

/// Remove empty folders from `folder` up to (not including) `stop`.
fn prune_empty(folder: &Path, stop: &Path) {
    let mut cur = Some(folder);
    while let Some(d) = cur.filter(|d| under(d, stop).is_some_and(|r| !r.is_empty())) {
        if fs::remove_dir(d).is_err() {
            return;
        }
        cur = d.parent();
    }
}

// ---------------------------------------------------------------- log

/// Free text as one table cell.
fn cell(value: &str, limit: Option<usize>) -> String {
    let t: String = value.chars().map(|c| if c.is_ascii_control() { ' ' } else { c }).collect();
    let t = text::split_ws(&t.replace('|', "/")).join(" ");
    match limit {
        Some(n) if text::len(&t) > n => format!("{}~", text::slice(&t, 0, Some(n as isize - 1))),
        _ => t,
    }
}

/// One line of TRASH-LOG.md.
#[derive(Debug, Clone, Default)]
struct Row {
    time: String,
    action: String,
    id: String,
    original: String,
    trash: String,
    size: String,
    reason: String,
    by: String,
}

impl Row {
    fn line(&self) -> String {
        // a path is written as it is: `check_parts` keeps | and control characters out, and a name with two spaces or
        // a wide space must come back unchanged
        let path = |p: &str| p.replace('|', "/").chars().filter(|c| !c.is_ascii_control()).collect::<String>();
        let text = |t: &str| cell(t, None);
        let cells = [
            text(&self.time),
            text(&self.action),
            text(&self.id),
            path(&self.original),
            path(&self.trash),
            text(&self.size),
            text(&self.reason),
            text(&self.by),
        ];
        let cells = cells.map(|c| if c.is_empty() { "-".to_owned() } else { c });
        format!("| {} |\n", cells.join(" | "))
    }

    /// `None` for a line in another form.
    fn parse(line: &str) -> Option<Row> {
        if !is(&LOG_LINE_RE, line) {
            return None;
        }
        let cells: Vec<String> =
            text::strip(line).trim_matches('|').split('|').map(|c| text::strip(c).to_owned()).collect();
        let [time, action, id, original, trash, size, reason, by] = <[String; 8]>::try_from(cells).ok()?;
        Some(Row { time, action, id, original, trash, size, reason, by })
    }

    /// Path of the item below the trash folder and below the project, when the two belong together.
    fn places(&self) -> Result<(Vec<String>, Vec<String>), Refused> {
        let original = clean_parts(&self.original, "the original path of the log entry")?;
        let trash = clean_parts(&self.trash, "the trash path of the log entry")?;
        if !valid_trash_rel(&trash, &original) {
            return refuse("the log entry does not match its trash path");
        }
        Ok((trash, original))
    }
}

/// Append one line with one write and flush it to the disk.
fn append_log(project: &Project, row: &Row) -> io::Result<()> {
    if is_link(&project.log_path) {
        return Err(io::Error::other(format!("{LOG_NAME} is a link")));
    }
    let mut file = fs::OpenOptions::new().read(true).append(true).create(true).open(&project.log_path)?;
    let mut data = String::new();
    if file.metadata()?.len() == 0 {
        data.push_str(LOG_HEADER);
    } else {
        // a line that was cut off (power loss, full disk) must not swallow this one
        let mut last = [0u8; 1];
        file.seek(io::SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last != *b"\n" {
            data.push('\n');
        }
    }
    data.push_str(&row.line());
    file.write_all(data.as_bytes())?;
    file.sync_data()
}

fn log_writable(project: &Project) -> bool {
    if is_link(&project.log_path) || (core::lexists(&project.trash_dir) && !is_dir(&project.trash_dir)) {
        return false;
    }
    !core::lexists(&project.log_path) || fs::OpenOptions::new().append(true).open(&project.log_path).is_ok()
}

/// The rows of TRASH-LOG.md or TRASH-PENDING.md; lines in another form are ignored.
fn read_rows(project: &Project, name: &str) -> Result<Vec<Row>, Refused> {
    let path = project.trash_dir.join(name);
    if is_link(&path) {
        return refuse(format!("{name} is a link"));
    }
    match fs::read(&path) {
        // only \n ends a line: a name may hold U+2028
        Ok(data) => Ok(String::from_utf8_lossy(&data).split('\n').filter_map(Row::parse).collect()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => refuse(format!("{name} cannot be read ({})", os_name(&e))),
    }
}

/// The log, with the lines that a stopped command still owes it.
fn read_log(project: &Project) -> Result<Vec<Row>, Refused> {
    let mut rows = read_rows(project, LOG_NAME)?;
    let owed = owed(project, &rows)?;
    rows.extend(owed);
    Ok(rows)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    InTrash,
    /// A verified copy is back; what is left in the trash may not be whole any more.
    RestoredInPart,
    Restored,
    Purged,
}

impl State {
    /// Something of the item may be in the trash.
    fn holds(self) -> bool {
        matches!(self, State::InTrash | State::RestoredInPart)
    }
}

fn first_name(rel: &str) -> &str {
    rel.split('/').next().unwrap_or(rel)
}

/// The moved items in log order.
fn items_in_log(rows: &[Row]) -> Vec<(Row, State)> {
    let mut items: Vec<(Row, State)> = Vec::new();
    let mut at: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for row in rows {
        match row.action.as_str() {
            // Move-Partial: the copy in the trash is whole, something stayed at the old place
            "Move" | "Move-Partial" if is(&ID_RE, &row.id) && !at.contains_key(row.id.as_str()) => {
                at.insert(&row.id, items.len());
                items.push((row.clone(), State::InTrash));
            }
            "Restore" | "Restore-Partial" => {
                if let Some(item) = at.get(row.id.as_str()).and_then(|i| items.get_mut(*i)) {
                    item.1 = if row.action == "Restore" { State::Restored } else { State::RestoredInPart };
                }
            }
            "Purge" => {
                for item in items.iter_mut().filter(|i| i.1.holds() && first_name(&i.0.trash) == row.trash) {
                    item.1 = State::Purged;
                }
            }
            _ => {}
        }
    }
    items
}

fn new_id(now: &PyDt, used: &mut HashSet<String>) -> String {
    let stamp = core::strftime(now, "%Y%m%d-%H%M%S");
    let mut n = 1;
    loop {
        let id = format!("{stamp}-{n:02}");
        if used.insert(id.clone()) {
            return id;
        }
        n += 1;
    }
}

fn human(size: u64) -> String {
    match size {
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / f64::from(1 << 20)),
        n if n >= 1 << 10 => format!("{:.1} KB", n as f64 / f64::from(1 << 10)),
        n => format!("{n} B"),
    }
}

// ---------------------------------------------------------------- a stopped command

/// The lines of TRASH-PENDING.md whose step was done but is not in the log. An item has its final name only when it is
/// whole (see `copy_move`), so what is on the disk says how far the command came.
fn owed(project: &Project, logged: &[Row]) -> Result<Vec<Row>, Refused> {
    let plan = read_rows(project, PENDING_NAME)?;
    if plan.is_empty() {
        return Ok(plan);
    }
    let items = items_in_log(logged);
    let same = |a: &Row, b: &Row| (&a.id, &a.original, &a.trash) == (&b.id, &b.original, &b.trash);
    let waits = |row: &Row| items.iter().any(|(r, s)| *s == State::InTrash && same(r, row));
    let done = |row: &Row| {
        if row.action == "Purge" {
            let here = |r: &Row| first_name(&r.trash) == row.trash;
            return is(&DAY_RE, &row.trash)
                && !core::lexists(&project.trash_path(&row.trash))
                && items.iter().any(|(r, s)| s.holds() && here(r));
        }
        if row.places().is_err() {
            return false;
        }
        let in_trash = core::lexists(&project.trash_path(&row.trash));
        let at_home = core::lexists(&core::join(&project.base, &row.original));
        match row.action.as_str() {
            "Move" => in_trash && !logged.iter().any(|r| r.id == row.id),
            "Restore" => waits(row) && at_home && !in_trash,
            // written when the copy had its name: the temporary one is gone
            "Restore-Partial" => waits(row) && at_home && in_trash && !core::lexists(&part_of(project, row)),
            _ => false,
        }
    };
    Ok(plan.into_iter().filter(done).collect())
}

/// Where the copy of a row grows.
fn part_of(project: &Project, row: &Row) -> PathBuf {
    let target = match row.action.as_str() {
        "Move" => project.trash_path(&row.trash),
        _ => core::join(&project.base, &row.original),
    };
    target.with_file_name(format!("{PART}{}", row.id))
}

/// Finish the bookkeeping of a stopped command: write the lines it owes, remove its half copies.
fn settle(project: &Project) -> Result<(), Refused> {
    let plan = read_rows(project, PENDING_NAME)?;
    let pending = project.trash_dir.join(PENDING_NAME);
    if !core::lexists(&pending) {
        return Ok(());
    }
    let cannot = |e: io::Error| Refused(format!("{LOG_NAME} cannot be written ({})", os_name(&e)));
    for row in owed(project, &read_rows(project, LOG_NAME)?)? {
        append_log(project, &row).map_err(cannot)?;
    }
    for row in plan.iter().filter(|r| is(&ID_RE, &r.id)) {
        let (Ok((trash, original)), part) = (row.places(), part_of(project, row)) else { continue };
        let (base, parts, source) = match row.action.as_str() {
            "Move" => (&project.trash_dir, trash, core::join(&project.base, &row.original)),
            _ => (&project.base, original, project.trash_path(&row.trash)),
        };
        // a half copy goes only when the item it was made from is still there
        if core::lexists(&part) && core::lexists(&source) && real_folders(base, &above(&parts), "").is_ok() {
            let _ = remove_any(&part);
        }
    }
    fs::remove_file(&pending).map_err(cannot)
}

fn above(parts: &[String]) -> Vec<String> {
    parts.split_last().map(|(_, a)| a.to_vec()).unwrap_or_default()
}

/// The plan of the running command, on the disk before its first step. `Drop` leaves the file alone on purpose.
struct Pending {
    path: PathBuf,
    file: fs::File,
}

impl Pending {
    fn new(project: &Project, rows: &[Row]) -> Result<Pending, Refused> {
        let cannot = |e: io::Error| Refused(format!("{PENDING_NAME} cannot be written ({})", os_name(&e)));
        let path = make_folders(&project.base, &project.trash_parts(PENDING_NAME)).map_err(cannot)?;
        let file = fs::OpenOptions::new().append(true).create_new(true).open(&path).map_err(cannot)?;
        let mut p = Pending { path, file };
        rows.iter().try_for_each(|r| p.add(r)).map_err(cannot)?;
        Ok(p)
    }

    fn add(&mut self, row: &Row) -> io::Result<()> {
        self.file.write_all(row.line().as_bytes())?;
        self.file.sync_data()
    }

    /// `all_logged` is false when a done step is not in the log: the file stays, and the next command writes the line.
    fn close(self, all_logged: bool) {
        if all_logged {
            drop(self.file);
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// One command at a time changes the trash of a project: two would give out the same ids and trash names. The system
/// drops the lock when the process ends, however it ends, and no file stays behind. False: this drive knows no locks.
fn lock(project: &Project, env: &Env) -> Result<(fs::File, bool), Refused> {
    let start = Instant::now();
    let folder = project.base.join(".workflow");
    loop {
        #[cfg(windows)]
        let (got, busy, locks) = {
            use std::os::windows::fs::OpenOptionsExt;
            // nobody else may open it, and it goes with the handle (GENERIC_WRITE | DELETE; FILE_FLAG_DELETE_ON_CLOSE |
            // FILE_FLAG_OPEN_REPARSE_POINT). 32 = open elsewhere, 5 = being removed
            let mut o = fs::OpenOptions::new();
            o.write(true).create(true).access_mode(0x4001_0000).share_mode(0).custom_flags(0x0420_0000);
            let got = o.open(folder.join(".qkit-trash.lock"));
            let busy = got.as_ref().is_err_and(|e| matches!(e.raw_os_error(), Some(5 | 32)));
            (got, busy, true)
        };
        #[cfg(not(windows))]
        let (got, busy, locks) = {
            let got = fs::File::open(&folder);
            let locked = got.as_ref().map(|f| (env.try_lock)(f));
            let busy = matches!(locked, Ok(Err(fs::TryLockError::WouldBlock)));
            let locks = !matches!(locked, Ok(Err(fs::TryLockError::Error(_))));
            (got, busy, locks)
        };
        match got {
            Ok(file) if !busy => return Ok((file, locks)),
            Err(e) if !busy || (start.elapsed() >= env.wait && e.raw_os_error() == Some(5)) => {
                return refuse(format!("the trash cannot be locked ({})", os_name(&e)));
            }
            _ if start.elapsed() >= env.wait => {
                return refuse("another trash command is running in this project; try again when it is done");
            }
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// The start of a command that changes the trash.
fn begin(project: &Project, env: &Env) -> Result<fs::File, Refused> {
    let (lock, locks) = lock(project, env)?;
    if !locks && core::lexists(&project.trash_dir.join(PENDING_NAME)) {
        return refuse(format!(
            "this drive has no file locks and {PENDING_NAME} is there: another trash command may be running; if none \
             is, add its lines of items that are in the trash to {LOG_NAME} and delete it"
        ));
    }
    settle(project)?;
    Ok(lock)
}

// ---------------------------------------------------------------- commands

fn or_dash(t: String) -> String {
    if t.is_empty() { "-".into() } else { t }
}

/// The last lines of a command with refused arguments: nothing was done.
fn all_refused(refused: &[(String, String)], total: usize, nothing: &str, what: &str) -> i32 {
    for (arg, why) in refused {
        out(format!("REFUSED: {arg}: {why}"));
    }
    out(format!("Nothing {nothing}: {} of {total} {what}(s) refused.", refused.len()));
    1
}

struct MovePlan {
    parts: Vec<String>,
    row: Row,
    size: u64,
}

/// Refused when the trash folder is one that the user keeps other things in: without a log nothing in it is known.
fn check_own_folder(project: &Project) -> Result<(), Refused> {
    if core::lexists(&project.log_path) || !is_dir(&project.trash_dir) {
        return Ok(());
    }
    for name in names_in(&project.trash_dir)? {
        let full = project.trash_dir.join(&name);
        let found = if OWN_NAMES.iter().any(|n| core::ieq(n, &name)) {
            None
        } else if is(&DAY_RE, &name) && is_dir(&full) {
            // a move that failed leaves empty folders or a half copy
            foreign(&full, &name, &HashSet::new())?.map(|f| format!("{name}/{f}"))
        } else {
            Some(name)
        };
        if let Some(found) = found {
            return refuse(format!(
                "paths.trash ({}) holds {found} but no {LOG_NAME}; choose an empty folder for it in {CONFIG_REL}",
                project.trash_rel
            ));
        }
    }
    Ok(())
}

/// Refused when the clock is more than a day behind the log (time zones and summer time are less): the item would get
/// a day folder of the past, and purge might take it at once.
fn check_clock(rows: &[Row], now: &PyDt) -> Result<(), Refused> {
    match rows.iter().filter_map(|r| time::parse_at(&r.time)).max_by_key(|t| t.naive) {
        Some(newest) if core::seconds_between(&newest, now) > 86400.0 => refuse(format!(
            "the clock is behind: it is {} now, but {LOG_NAME} has a line of {}; set the clock, or correct the time of \
             that line when it is wrong",
            core::strftime(now, TIME_FORM),
            core::strftime(&newest, TIME_FORM)
        )),
        _ => Ok(()),
    }
}

fn cmd_move(project: &Project, args: &Args, env: &Env) -> Result<i32, Stop> {
    let dry = args.flag("dry-run");
    let reason = cell(args.value("reason").unwrap_or(""), Some(REASON_MAX));
    if reason.is_empty() {
        return usage("--reason must not be empty");
    }
    let by = or_dash(cell(args.value("by").unwrap_or(""), Some(BY_MAX)));
    let _lock = if dry { None } else { Some(begin(project, env)?) };
    let rows = read_log(project)?;
    if rows.is_empty() {
        check_own_folder(project)?;
    }
    check_clock(&rows, &env.now)?;
    let mut taken: HashSet<String> =
        items_in_log(&rows).iter().filter(|(_, s)| s.holds()).map(|(r, _)| key(&r.trash)).collect();
    let mut used: HashSet<String> = rows.into_iter().map(|r| r.id).collect();
    let (day, time) = (core::strftime(&env.now, "%Y%m%d"), core::strftime(&env.now, TIME_FORM));
    let paths = args.pos_all("paths");
    let (mut plans, mut refused) = (Vec::<MovePlan>::new(), Vec::new());
    for arg in paths {
        let mut plan = || {
            let parts = arg_parts(project, arg, &env.cwd)?;
            let (rel, full) = check_parts(project, &parts, true, true)?;
            if let Some(other) = plans.iter().map(|p| &p.row.original).find(|o| overlaps(&rel, o)) {
                return refuse(format!("overlaps another path of this call: {other}"));
            }
            let size = scan_tree(project, &full, &rel, true)?.bytes;
            let trash = plan_target(project, &parts, is_dir(&full), &day, &mut taken)?;
            let row = Row {
                time: time.clone(),
                action: "Move".into(),
                id: new_id(&env.now, &mut used),
                original: rel,
                trash,
                size: size.to_string(),
                reason: reason.clone(),
                by: by.clone(),
            };
            Ok(MovePlan { parts, row, size })
        };
        match plan() {
            Ok(p) => plans.push(p),
            Err(why) => refused.push((arg.clone(), why.0)),
        }
    }
    if refused.is_empty() && !dry && !log_writable(project) {
        refused = paths.iter().map(|a| (a.clone(), format!("{LOG_NAME} cannot be written"))).collect();
    }
    if !refused.is_empty() {
        return Ok(all_refused(&refused, paths.len(), "moved", "path"));
    }
    if dry {
        for MovePlan { row, size, .. } in &plans {
            let to = format!("{}/{}", project.trash_rel, row.trash);
            out(format!("Would move  {} -> {to} ({})", row.original, human(*size)));
        }
        out("Dry run: nothing moved.");
        return Ok(0);
    }
    let rows: Vec<Row> = plans.iter().map(|p| p.row.clone()).collect();
    let pending = Pending::new(project, &rows)?;
    let (mut code, mut all_logged) = (0, true);
    for MovePlan { parts, mut row, size } in plans {
        let to = format!("{}/{}", project.trash_rel, row.trash);
        // the checks again, right before the step: the items before this one may have taken a while
        let again = check_parts(project, &parts, true, true)
            .and_then(|(rel, full)| scan_tree(project, &full, &rel, true).map(|_| full));
        let state = match again {
            Ok(full) => {
                let target = project.trash_parts(&row.trash);
                move_item(env, &full, &project.base, &target, &row.id, false, &mut || Ok(()))
            }
            Err(why) => nothing_moved(why),
        };
        let line = match state {
            Moved::Failed(note) => {
                out(format!("FAILED: {}: {note}", row.original));
                code = 1;
                continue;
            }
            Moved::Done => {
                format!("Moved       {} -> {to} ({}) id {}", row.original, human(size), row.id)
            }
            Moved::Partial(note) => {
                code = 1;
                row.action = "Move-Partial".into();
                row.reason = format!("{} - PARTIAL: {note}", row.reason);
                format!("PARTIAL: {}: {note} ({to})", row.original)
            }
        };
        if let Err(e) = append_log(project, &row) {
            let why = os_name(&e);
            out(format!("FAILED: {}: moved to {to} but the log line was not written ({why})", row.original));
            (code, all_logged) = (1, false);
            continue;
        }
        out(line);
    }
    pending.close(all_logged);
    Ok(code)
}

fn cmd_list(project: &Project, args: &Args, now: &PyDt) -> Result<i32, Stop> {
    let days = args.int("days");
    if days.is_some_and(|d| d < 0) {
        return usage("--days must be 0 or more");
    }
    let mut rows = Vec::new();
    for (item, _) in items_in_log(&read_log(project)?).into_iter().filter(|(_, s)| *s == State::InTrash) {
        let Ok(parts) = clean_parts(&item.trash, "trash path") else { continue };
        let Some(moved) = parts.first().and_then(|d| day_date(d)) else { continue };
        let age = age_days(now, &moved);
        if days.is_some_and(|d| age > d) {
            continue;
        }
        let status = if !core::lexists(&project.trash_path(&parts.join("/"))) {
            "missing"
        } else if age <= project.keep_days {
            "restorable"
        } else {
            "expired"
        };
        let first = moved.naive.date();
        let until = first
            .succ_opt()
            .and_then(|next| (next - first).checked_mul(i32::try_from(project.keep_days).ok()?))
            .and_then(|keep| first.checked_add_signed(keep))
            .map_or_else(|| "9999-12-31".into(), |d| d.to_string());
        rows.push(format!("{:<20} {first} {age:>3}d  {until:<16} {status:<10} {}", item.id, item.original));
    }
    if rows.is_empty() {
        out(format!("Trash is empty{}.", days.map_or(String::new(), |d| format!(" for the last {d} day(s)"))));
        return Ok(0);
    }
    out(format!(
        "{:<20} {:<10} {:>4}  {:<16} {:<10} {}",
        "Id", "Moved", "Age", "Restorable until", "Status", "Original path"
    ));
    rows.iter().for_each(out);
    out(format!("{} item(s) in the trash; keep window {} day(s).", rows.len(), project.keep_days));
    Ok(0)
}

fn find_item<'a>(project: &Project, items: &'a [(Row, State)], arg: &str, cwd: &Path) -> Result<&'a Row, Refused> {
    let word = text::strip(arg);
    if word.is_empty() {
        return refuse("empty id or path");
    }
    let active = items.iter().filter(|(_, s)| *s == State::InTrash).map(|(r, _)| r);
    if is(&ID_RE, word) {
        let mut active = active;
        return active.find(|r| r.id == word).ok_or(Refused("no item with this id in the trash".into()));
    }
    let full = qfs::abspath(&cwd.join(word));
    // the project may be reached through a link or a short name: the place in the trash is read from either root
    let Some(rel) = under(&full, &project.root).or_else(|| under(&full, &project.base)) else {
        return refuse("outside the project root");
    };
    let rel = split(&rel).join("/").to_lowercase();
    let trash = format!("{}/", project.trash_rel.to_lowercase());
    let hits: Vec<&Row> = match rel.strip_prefix(&trash) {
        Some(place) => active.filter(|r| r.trash.to_lowercase() == place).collect(),
        None => active.filter(|r| r.original.to_lowercase() == rel).collect(),
    };
    match hits.as_slice() {
        [] => refuse("no item for this path in the trash"),
        [one] => Ok(one),
        many => {
            let ids: Vec<&str> = many.iter().map(|r| r.id.as_str()).collect();
            refuse(format!("{} items match; use one of the ids: {}", many.len(), ids.join(", ")))
        }
    }
}

/// `(trash item path, parts of the original path)` when the item may go back; refused otherwise.
fn check_restore(project: &Project, item: &Row, now: &PyDt) -> Result<(PathBuf, Vec<String>), Refused> {
    let (trash, original) = item.places()?;
    let Some(moved) = trash.first().and_then(|d| day_date(d)) else {
        return refuse("the log entry has no valid day folder");
    };
    if age_days(now, &moved) > project.keep_days {
        return refuse(format!("older than the keep window ({} days)", project.keep_days));
    }
    let mut src = project.trash_dir.clone();
    for part in &trash {
        src.push(part);
        if is_link(&src) {
            return refuse("link in the trash (symlink / junction)");
        }
    }
    if !core::lexists(&src) {
        return refuse("not in the trash any more (purged or removed by hand)");
    }
    let (rel, dst) = check_parts(project, &original, false, true)?;
    if core::lexists(&dst) {
        return refuse("the original path exists again (no overwrite)");
    }
    scan_tree(project, &src, &rel, true)?;
    Ok((src, original))
}

fn cmd_restore(project: &Project, args: &Args, env: &Env) -> Result<i32, Stop> {
    let dry = args.flag("dry-run");
    let _lock = if dry { None } else { Some(begin(project, env)?) };
    let items = items_in_log(&read_log(project)?);
    let words = args.pos_all("items");
    let (mut plans, mut refused) = (Vec::<Row>::new(), Vec::new());
    for arg in words {
        let plan = || {
            let item = find_item(project, &items, arg, &env.cwd)?;
            if plans.iter().any(|p| p.id == item.id) {
                return refuse("named twice in this call");
            }
            let (_, original) = check_restore(project, item, &env.now)?;
            let rel = original.join("/");
            if let Some(other) = plans.iter().map(|p| &p.original).find(|o| overlaps(&rel, o)) {
                return refuse(format!("overlaps another item of this call: {other}"));
            }
            Ok(Row {
                time: core::strftime(&env.now, TIME_FORM),
                action: "Restore".into(),
                original: rel,
                reason: "restore".into(),
                by: "-".into(),
                ..item.clone()
            })
        };
        match plan() {
            Ok(p) => plans.push(p),
            Err(why) => refused.push((arg.clone(), why.0)),
        }
    }
    if refused.is_empty() && !dry && !log_writable(project) {
        refused = words.iter().map(|a| (a.clone(), format!("{LOG_NAME} cannot be written"))).collect();
    }
    if !refused.is_empty() {
        return Ok(all_refused(&refused, words.len(), "restored", "item"));
    }
    if dry {
        for p in &plans {
            out(format!("Would restore {}/{} -> {} id {}", project.trash_rel, p.trash, p.original, p.id));
        }
        out("Dry run: nothing restored.");
        return Ok(0);
    }
    let mut pending = Pending::new(project, &plans)?;
    let (mut code, mut all_logged) = (0, true);
    for mut row in plans {
        let id = row.id.clone();
        let partial = |note: &str| Row {
            action: "Restore-Partial".into(),
            reason: format!("restore - PARTIAL: {note}"),
            ..row.clone()
        };
        let mut placed = || pending.add(&partial("stopped while the trash copy was removed"));
        let state = match check_restore(project, &row, &env.now) {
            Ok((src, original)) => {
                let state = move_item(env, &src, &project.base, &original, &id, true, &mut placed);
                if matches!(state, Moved::Done) {
                    prune_empty(src.parent().unwrap_or(&src), &project.trash_dir);
                }
                state
            }
            Err(why) => nothing_moved(why),
        };
        let line = match state {
            Moved::Failed(note) => {
                out(format!("FAILED: {id}: {note}"));
                code = 1;
                continue;
            }
            Moved::Done => {
                format!("Restored    {}/{} -> {} id {id}", project.trash_rel, row.trash, row.original)
            }
            Moved::Partial(note) => {
                code = 1;
                row = partial(&note);
                format!("PARTIAL: {id}: {note}")
            }
        };
        if let Err(e) = append_log(project, &row) {
            let why = os_name(&e);
            out(format!("FAILED: {id}: restored to {} but the log line was not written ({why})", row.original));
            (code, all_logged) = (1, false);
            continue;
        }
        out(line);
    }
    pending.close(all_logged);
    Ok(code)
}

/// Delete one day folder: first it gets a name that no log line knows (all of its items are gone at once, none can
/// be restored half), then it is removed.
fn purge_day(project: &Project, env: &Env, day: &str, mine: &HashSet<String>) -> Result<(), String> {
    let words = |e: io::Error| os_name(&e).to_owned();
    let full = project.trash_dir.join(day);
    let free = (1..1000).map(|n| project.trash_dir.join(suffixed(&format!("{DOOMED}{day}"), n, true)));
    let doomed = free.into_iter().find(|p| !core::lexists(p)).ok_or("no free name in the trash")?;
    (env.rename)(&full, &doomed).map_err(words)?;
    // nobody finds the old name now: the last look for a file that came after the first one
    if !matches!(foreign(&doomed, day, mine), Ok(None)) {
        (env.rename)(&doomed, &full).map_err(words)?;
        return Err("another file was put into it meanwhile, not deleted".into());
    }
    remove_any(&doomed).map_err(words)
}

/// The names in a folder of the trash, sorted.
fn names_in(folder: &Path) -> Result<Vec<String>, Refused> {
    let unread = |e: io::Error| Refused(format!("the trash folder cannot be read ({})", os_name(&e)));
    let entries: Vec<fs::DirEntry> = fs::read_dir(folder).and_then(Iterator::collect).map_err(unread)?;
    let mut names: Vec<String> = entries.iter().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    Ok(names)
}

/// The first file below `folder` (the items of `day`) that is neither an item in `mine`, nor in one, nor a half copy.
/// Empty folders do not count: a move that failed leaves them.
fn foreign(folder: &Path, day: &str, mine: &HashSet<String>) -> Result<Option<String>, Refused> {
    let mut stack = vec![(folder.to_path_buf(), String::new())];
    while let Some((folder, above)) = stack.pop() {
        for name in names_in(&folder)? {
            let (full, rel) = (folder.join(&name), format!("{above}{name}"));
            let half_copy = name.strip_prefix(PART).is_some_and(|id| is(&ID_RE, id));
            if half_copy || mine.contains(&qfs::normcase(&format!("{day}/{rel}"))) {
                continue;
            }
            if !is_dir(&full) {
                return Ok(Some(rel));
            }
            stack.push((full, format!("{rel}/")));
        }
    }
    Ok(None)
}

/// The day of a folder that `purge_day` renamed and did not get rid of; the log must say that the day was purged.
fn doomed_day(name: &str, rows: &[Row]) -> Option<String> {
    let rest = name.strip_prefix(DOOMED)?;
    let day = rest.get(..8)?;
    let own = (1..1000).any(|n| suffixed(day, n, true) == rest);
    (own && is(&DAY_RE, day) && rows.iter().any(|r| r.action == "Purge" && r.trash == day)).then(|| day.to_owned())
}

fn cmd_purge(project: &Project, args: &Args, env: &Env) -> Result<i32, Stop> {
    let dry = args.flag("dry-run");
    let days = match args.int("days") {
        Some(days) => days,
        // a keep window that cannot be read must not become a shorter one
        None if project.keep_wrong => {
            return usage(format!(
                "trash.keep_days must be a whole number, 1 or more; fix it in {CONFIG_REL} or give --days"
            ));
        }
        None => project.keep_days,
    };
    if days < 1 {
        return usage("--days must be 1 or more");
    }
    if !is_dir(&project.trash_dir) {
        out("Nothing to purge: no trash folder.");
        return Ok(0);
    }
    let _lock = if dry { None } else { Some(begin(project, env)?) };
    let rows = read_log(project)?;
    let items = items_in_log(&rows);
    let (mut code, mut count) = (0, 0);
    let mut pending = None;
    let mut all_logged = true;
    for name in names_in(&project.trash_dir)? {
        if name == LOG_NAME || name == PENDING_NAME {
            continue;
        }
        let full = project.trash_dir.join(&name);
        // left by a purge that was stopped or met a file in use; its log line is written
        let doomed = doomed_day(&name, &rows);
        let Some(moved) = day_date(doomed.as_ref().unwrap_or(&name)) else {
            out(format!("Skipped     {name}: not a day folder"));
            continue;
        };
        if doomed.is_none() && age_days(&env.now, &moved) <= days {
            continue;
        }
        count += 1;
        if !is_dir(&full) {
            out(format!("REFUSED: {name}: a link or not a folder, not deleted"));
            code = 1;
            continue;
        }
        let day = doomed.as_ref().unwrap_or(&name);
        let mine: HashSet<String> = items
            .iter()
            .filter(|(r, s)| (doomed.is_some() || s.holds()) && first_name(&r.trash) == day && r.places().is_ok())
            .map(|(r, _)| qfs::normcase(&r.trash))
            .collect();
        let looked = scan_tree(project, &full, &name, false).and_then(|t| Ok((t, foreign(&full, day, &mine)?)));
        let Tree { bytes, files, .. } = match looked {
            Ok((tree, None)) => tree,
            Ok((_, Some(file))) => {
                out(if mine.is_empty() {
                    format!("Skipped     {name}: {LOG_NAME} has no item in it, not deleted")
                } else {
                    format!("Skipped     {name}: {name}/{file} is no item of {LOG_NAME}, not deleted")
                });
                continue;
            }
            Err(why) => {
                out(format!("REFUSED: {name}: {why}, not deleted"));
                code = 1;
                continue;
            }
        };
        let what = format!("{}/{name} ({files} file(s), {})", project.trash_rel, human(bytes));
        if dry {
            out(format!("Would purge {what}"));
            continue;
        }
        if doomed.is_some() {
            match remove_any(&full) {
                Ok(()) => out(format!("Purged      {what}")),
                Err(e) => {
                    out(format!("FAILED: {name}: {}", os_name(&e)));
                    code = 1;
                }
            }
            continue;
        }
        let row = Row {
            time: core::strftime(&env.now, TIME_FORM),
            action: "Purge".into(),
            trash: name.clone(),
            size: bytes.to_string(),
            reason: format!("older than {days} days"),
            ..Row::default()
        };
        let journal = match &mut pending {
            Some(p) => p,
            none => none.insert(Pending::new(project, &[])?),
        };
        let gone =
            journal.add(&row).map_err(|e| os_name(&e).to_owned()).and_then(|()| purge_day(project, env, day, &mine));
        let deleted = !core::lexists(&full);
        if let Err(why) = &gone {
            out(format!("FAILED: {name}: {why}"));
            code = 1;
        }
        if !deleted {
            continue;
        }
        if let Err(e) = append_log(project, &row) {
            out(format!("FAILED: {name}: purged but the log line was not written ({})", os_name(&e)));
            (code, all_logged) = (1, false);
        } else if gone.is_ok() {
            out(format!("Purged      {what}"));
        }
    }
    if let Some(p) = pending {
        p.close(all_logged);
    }
    if count == 0 {
        out(format!("Nothing to purge: no day folder older than {days} day(s)."));
    } else if dry {
        out("Dry run: nothing deleted.");
    }
    Ok(code)
}

// ---------------------------------------------------------------- scan (read-only)

/// `trash.scan` settings with their defaults; a usage error names the key and how to fix it.
struct ScanConfig {
    older_days: i64,
    temp: Vec<glob::Pattern>,
    extracted: Vec<glob::Pattern>,
    task_segments: Vec<glob::Pattern>,
}

fn any_match(patterns: &[glob::Pattern], name: &str) -> bool {
    let low = name.to_lowercase();
    patterns.iter().any(|p| p.matches(&low))
}

impl ScanConfig {
    fn new(project: &Project, days: Option<i64>) -> Result<ScanConfig, Stop> {
        if let Some(error) = &project.never_error {
            return usage(error.as_str());
        }
        let raw = project.scan_raw.as_ref();
        let get = |key: &str| raw.and_then(|r| r.get(key));
        let older = match get("older_days") {
            None => DEFAULT_OLDER_DAYS,
            Some(v) => match v.as_i64().filter(|n| *n >= 0) {
                Some(n) => n,
                None => {
                    return usage(format!(
                        "trash.scan.older_days must be a whole number, 0 or more; fix it in {CONFIG_REL}"
                    ));
                }
            },
        };
        let temp = text_list(get("temp_patterns"), "temp_patterns", DEFAULT_TEMP, false)?;
        let extracted = text_list(get("extracted_dirs"), "extracted_dirs", DEFAULT_EXTRACTED, true)?;
        let folders = match get("task_folders") {
            None => "",
            Some(Value::String(t)) => t,
            Some(_) => {
                return usage(format!(
                    "trash.scan.task_folders must be text (a glob such as \"work/*/*\"); fix it in {CONFIG_REL}"
                ));
            }
        };
        let blank = |t: &str| text::strip(t).is_empty();
        let task_segments = if !blank(folders) {
            clean_parts(folders, "trash.scan.task_folders")
                .or_else(|e| usage(format!("{e}; fix it in {CONFIG_REL}")))?
        } else if !blank(&project.tasks_value) {
            let mut parts = clean_parts(&project.tasks_value, "paths.tasks")
                .or_else(|e| usage(format!("{e}; fix paths.tasks in {CONFIG_REL}")))?;
            parts.extend(["*".to_owned(), "*".to_owned()]);
            parts
        } else {
            Vec::new()
        };
        let task_segments = task_segments.iter().map(|s| glob::Pattern::new(&s.to_lowercase(), false)).collect();
        Ok(ScanConfig { older_days: days.unwrap_or(older), temp, extracted, task_segments })
    }

    fn is_task(&self, rel: &str) -> bool {
        let low = rel.to_lowercase();
        let parts: Vec<&str> = low.split('/').collect();
        !self.task_segments.is_empty()
            && parts.len() == self.task_segments.len()
            && parts.iter().zip(&self.task_segments).all(|(a, p)| p.matches(a))
    }
}

fn text_list(value: Option<&Value>, key: &str, default: &[&str], names_only: bool) -> Result<Vec<glob::Pattern>, Stop> {
    let good = |t: &&str| !text::strip(t).is_empty() && !(names_only && t.contains(['/', '\\']));
    let list = match value {
        None => Some(default.to_vec()),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().filter(good)).collect(),
        Some(_) => None,
    };
    match list {
        Some(l) => Ok(l.iter().map(|t| glob::Pattern::new(&text::strip(t).to_lowercase(), false)).collect()),
        None => {
            let what = if names_only { "folder names" } else { "name patterns" };
            usage(format!("trash.scan.{key} must be a list of {what} (text); fix it in {CONFIG_REL}"))
        }
    }
}

/// True when a folder holds a file or a link anywhere below it (only folders -> false).
fn holds_file(path: &Path) -> bool {
    let mut stack = vec![path.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for e in fs::read_dir(folder).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(md) if md.is_dir() && !core::is_link_meta(&md) => stack.push(e.path()),
                _ => return true,
            }
        }
    }
    false
}

struct Candidate {
    kind: &'static str,
    path: String,
    bytes: u64,
    age_days: i64,
}

#[derive(Default)]
struct Skipped {
    never: u64,
    protected: u64,
    newer: u64,
}

struct Scan<'a> {
    project: &'a Project,
    cfg: ScanConfig,
    now: f64,
    skipped: Skipped,
    found: Vec<Candidate>,
}

impl Scan<'_> {
    fn consider(&mut self, kind: &'static str, rel: &str, full: &Path) {
        if never_reason(self.project, rel).is_some() {
            self.skipped.never += 1;
            return;
        }
        let tree =
            check_parts(self.project, &split(rel), true, false).and_then(|_| scan_tree(self.project, full, rel, true));
        match tree {
            Err(why) if why.0.starts_with("holds never-list") => self.skipped.never += 1,
            Err(_) => self.skipped.protected += 1,
            Ok(t) if self.now - t.newest <= self.cfg.older_days as f64 * 86400.0 => self.skipped.newer += 1,
            Ok(t) => {
                let age_days = ((self.now - t.newest) / 86400.0).floor() as i64;
                self.found.push(Candidate { kind, path: rel.to_owned(), bytes: t.bytes, age_days });
            }
        }
    }

    /// Candidates older than `older_days` that pass the move rules.
    fn run(&mut self) {
        let trash = self.project.trash_rel.to_lowercase();
        let mut stack = vec![(self.project.base.clone(), String::new())];
        while let Some((folder, frel)) = stack.pop() {
            let Ok(mut entries) = fs::read_dir(&folder).and_then(Iterator::collect::<io::Result<Vec<_>>>) else {
                continue;
            };
            entries.sort_by_key(fs::DirEntry::file_name);
            for e in entries {
                let name = e.file_name().to_string_lossy().into_owned();
                let rel = if frel.is_empty() { name.clone() } else { format!("{frel}/{name}") };
                let low = name.to_lowercase();
                if low == ".git" || self.project.ignore_names.contains(&low) || rel.to_lowercase() == trash {
                    continue;
                }
                let Ok(md) = e.metadata() else { continue };
                let (temp, extracted) = (any_match(&self.cfg.temp, &name), any_match(&self.cfg.extracted, &name));
                if core::is_link_meta(&md) {
                    // never followed; a link that looks like a candidate counts as refused
                    self.skipped.protected += u64::from(temp || extracted || self.cfg.is_task(&rel));
                } else if !md.is_dir() {
                    if temp {
                        self.consider("TEMP", &rel, &e.path());
                    }
                } else if extracted {
                    self.consider("EXTRACTED", &rel, &e.path());
                } else if self.cfg.is_task(&rel) && !holds_file(&e.path()) {
                    self.consider("EMPTY_TASK", &rel, &e.path());
                } else {
                    stack.push((e.path(), rel));
                }
            }
        }
        self.found.sort_by_cached_key(|c| c.path.to_lowercase());
    }

    fn bytes(&self) -> u64 {
        self.found.iter().map(|c| c.bytes).sum()
    }

    fn summary(&self) -> String {
        let s = &self.skipped;
        format!(
            "trash scan: {} candidate(s), {} bytes; skipped: never-list {}, protected {}, newer {}",
            self.found.len(),
            self.bytes(),
            s.never,
            s.protected,
            s.newer
        )
    }

    fn summary_json(&self) -> Value {
        let s = &self.skipped;
        obj! {
            "candidates" => self.found.len(), "bytes" => self.bytes(),
            "skipped" => obj! {"never" => s.never, "protected" => s.protected, "newer" => s.newer},
            "older_days" => self.cfg.older_days,
        }
    }
}

fn scan_row(c: &Candidate) -> String {
    format!("{:<10} {}  {}  {}d", c.kind, c.path, human(c.bytes), c.age_days)
}

fn items_json(list: &[Candidate]) -> Value {
    let item = |c: &Candidate| obj! {"kind" => c.kind, "path" => c.path.as_str(), "bytes" => c.bytes, "age_days" => c.age_days};
    Value::Array(list.iter().map(item).collect())
}

/// First bytes of a list that scan itself wrote.
const OUT_MARKS: [&str; 2] = ["trash scan:", "{\"tool\": \"trash scan\""];

fn written_by_scan(file: &mut fs::File) -> bool {
    let mut head = Vec::new();
    let read = file.take(64).read_to_end(&mut head);
    read.is_ok() && OUT_MARKS.iter().any(|m| head.starts_with(m.as_bytes()))
}

fn not_ours<T>(arg: &str) -> Result<T, Refused> {
    refuse(format!("--out: {} already exists and was not written by trash scan; give a new file name", shown(arg)))
}

/// Full path for `--out`: a file inside the project, reached through no link, not in a place the project protects; an
/// existing file only when scan wrote it before. Refused otherwise (nothing is written).
pub(crate) fn check_out_path(project: &Project, arg: &str, cwd: &Path) -> Result<PathBuf, Refused> {
    if text::strip(arg).is_empty() {
        return refuse("--out is empty");
    }
    let full = qfs::abspath(&cwd.join(arg));
    let below = |base| under(&full, base).map(|rel| (split(&rel), base));
    let Some((parts, base)) = below(&project.root).or_else(|| below(&project.base)) else {
        return refuse("--out must be a file inside the project; give a path such as .workflow/scan.txt");
    };
    if parts.is_empty() {
        return refuse("--out: the project root itself");
    }
    if let Some(reason) = protection(project, &parts.join("/")) {
        return refuse(format!("--out: {reason}"));
    }
    if cfg!(windows) && parts.iter().any(|p| windows_alias(p)) {
        return refuse("--out: Windows reads this name as another name or as a device");
    }
    let mut cur = base.to_path_buf();
    for part in &parts {
        cur.push(part);
        if is_link(&cur) {
            return refuse(format!("--out goes through a link (symlink / junction): {}", shown(arg)));
        }
    }
    if full.is_dir() {
        return refuse("--out is a folder; give a file name");
    }
    if !full.parent().is_some_and(Path::is_dir) {
        return refuse("--out: the folder does not exist");
    }
    // a pipe or device is not opened at all: the open could wait for ever
    if core::lexists(&full) && !(full.is_file() && fs::File::open(&full).is_ok_and(|mut f| written_by_scan(&mut f))) {
        return not_ours(arg);
    }
    Ok(full)
}

/// Write the list: a new file, or over a list that scan wrote (looked at through the handle that writes).
pub(crate) fn write_list(path: &Path, arg: &str, list: &str) -> Result<io::Result<()>, Refused> {
    let new = fs::OpenOptions::new().write(true).create_new(true).open(path);
    let old = |_| fs::OpenOptions::new().read(true).write(true).open(path);
    let (is_new, file) = (new.is_ok(), new.or_else(old));
    let mut file = match file {
        Ok(file) => file,
        Err(e) => return Ok(Err(e)),
    };
    if !is_new && !written_by_scan(&mut file) {
        return not_ours(arg);
    }
    Ok(file.set_len(0).and_then(|()| file.rewind()).and_then(|()| file.write_all(list.as_bytes())))
}

fn cmd_scan(project: &Project, args: &Args, env: &Env) -> Result<i32, Stop> {
    let days = args.int("days");
    let cfg = ScanConfig::new(project, days)?;
    if cfg.older_days < 0 {
        return usage("--days must be 0 or more");
    }
    let limit = args.int("limit").unwrap_or(SCAN_DEFAULT_LIMIT);
    if limit < 1 {
        return usage("--limit must be 1 or more");
    }
    let offset = args.int("offset").unwrap_or(0);
    if offset < 0 {
        return usage("--offset must be 0 or more");
    }
    let out_arg = args.value("out");
    if let Some(arg) = out_arg {
        check_out_path(project, arg, &env.cwd)?;
    }
    let mut scan = Scan { project, cfg, now: env.now.timestamp(), skipped: Skipped::default(), found: Vec::new() };
    scan.run();
    let found = &scan.found;
    let next = "q flow trash move <paths...> --reason \"<why>\" --dry-run";
    let days_opt = days.map_or(String::new(), |d| format!(" --days {d}"));
    let start = usize::try_from(offset).unwrap_or(usize::MAX).min(found.len());
    let size = usize::try_from(limit.min(SCREEN_LINES - SCAN_FIXED_LINES)).unwrap_or(0);
    let mut page = found.get(start..start.saturating_add(size).min(found.len())).unwrap_or(&[]);
    // (how many are left after `shown` lines, the command that shows them)
    let more = |shown: usize| {
        let left = found.len() - (start + shown).min(found.len());
        let cmd =
            format!("q flow trash scan --offset {} --limit {limit}{days_opt}", offset.saturating_add(shown as i64));
        (left, cmd)
    };
    let (text, full_text);
    if args.flag("json") {
        let render = |page: &[Candidate]| {
            let (left, cmd) = more(page.len());
            let payload = obj! {
                "summary" => scan.summary_json(), "items" => items_json(page), "offset" => offset, "more" => left > 0,
                "more_command" => if left > 0 { Value::from(cmd) } else { Value::Null },
                "next" => if found.is_empty() { Value::Null } else { Value::from(next) },
                "full_list" => out_arg.map_or(Value::Null, |a| Value::from(shown(a))),
            };
            pyjson::dumps(&payload, pyjson::Opts::default())
        };
        let mut body = render(page);
        while text::len(&body) > JSON_MAX_CHARS && !page.is_empty() {
            page = page.split_last().map_or(&[], |(_, rest)| rest);
            body = render(page);
        }
        text = body;
        let full = obj! {"tool" => "trash scan", "summary" => scan.summary_json(), "items" => items_json(found)};
        full_text = pyjson::dumps(&full, pyjson::Opts::default());
    } else {
        let mut lines = vec![scan.summary()];
        if !page.is_empty() {
            lines.push("kind       path  size  age".into());
            lines.extend(page.iter().map(scan_row));
        }
        let (left, cmd) = more(page.len());
        if left > 0 {
            lines.push(format!("more: {left} candidate(s) not shown; next page: {cmd}"));
        }
        if !found.is_empty() {
            lines.push(format!("next: {next}"));
            lines.push("note: move only after the approver confirms.".into());
        }
        text = lines.join("\n");
        full_text = std::iter::once(scan.summary()).chain(found.iter().map(scan_row)).collect::<Vec<_>>().join("\n");
    }
    if let Some(arg) = out_arg {
        // the rules again: the scan may have taken a while
        let path = check_out_path(project, arg, &env.cwd)?;
        if let Err(e) = write_list(&path, arg, &(full_text + "\n"))? {
            out(format!("ERROR: --out cannot be written ({})", os_name(&e)));
            return Ok(1);
        }
    }
    text.split('\n').for_each(out);
    if let Some(arg) = out_arg.filter(|_| !args.flag("json")) {
        out(format!("full list: {}", shown(arg)));
    }
    Ok(0)
}

// ---------------------------------------------------------------- command line

type Run = fn(&Project, &Args, &Env) -> Result<i32, Stop>;

const DRY: Opt = Opt::flag("dry-run");
const DAYS: Opt = Opt::value("days").int();

const COMMANDS: &[(&str, Spec, Run)] = &[
    (
        "move",
        Spec::new("q flow trash move", &[Opt::value("reason"), Opt::value("by"), DRY], &[Pos::one_or_more("paths")]),
        cmd_move,
    ),
    ("list", Spec::new("q flow trash list", &[DAYS], &[]), |p, a, env| cmd_list(p, a, &env.now)),
    ("restore", Spec::new("q flow trash restore", &[DRY], &[Pos::one_or_more("items")]), cmd_restore),
    ("purge", Spec::new("q flow trash purge", &[DAYS, DRY], &[]), cmd_purge),
    (
        "scan",
        Spec::new(
            "q flow trash scan",
            &[DAYS, Opt::value("limit").int(), Opt::value("offset").int(), Opt::flag("json"), Opt::value("out")],
            &[],
        ),
        cmd_scan,
    ),
];

fn parse(argv: &[String]) -> Result<(Args, Run), QErr> {
    let Some((word, rest)) = argv.split_first() else {
        return Err(QErr::usage("q flow trash: the following arguments are required: command"));
    };
    let Some((name, spec, run)) = COMMANDS.iter().find(|(name, ..)| name == word) else {
        let known: Vec<String> = COMMANDS.iter().map(|(name, ..)| format!("'{name}'")).collect();
        let (word, known) = (text::repr(word), known.join(", "));
        return Err(QErr::usage(format!(
            "q flow trash: argument command: invalid choice: {word} (choose from {known})"
        )));
    };
    let args = args::parse(spec, rest)?.unwrap_or_default();
    if *name == "move" && args.value("reason").is_none() {
        return Err(QErr::usage("q flow trash move: the following arguments are required: --reason"));
    }
    Ok((args, *run))
}

/// Run one trash command for the project at `root`. Exit code: 0 done, 1 refused or failed, 2 wrong usage.
pub(crate) fn command(argv: &[String], root: &Path, env: &Env) -> i32 {
    let (args, run) = match parse(argv) {
        Ok(found) => found,
        Err(e) => return qlib::err::finish(Err(e)),
    };
    match Project::new(root).map_err(Stop::from).and_then(|p| run(&p, &args, env)) {
        Ok(code) => code,
        Err(Stop::Usage(why)) => {
            out(format!("USAGE: {why}"));
            2
        }
        Err(Stop::Refused(why)) => {
            out(format!("ERROR: {why}"));
            1
        }
    }
}

fn run(argv: &[String], root: &Path) -> Result<i32, QErr> {
    if argv.iter().any(|w| w == "-h" || w == "--help") {
        qlib::out::text(include_str!("data/help/trash.txt"));
        return Ok(0);
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| root.to_path_buf());
    Ok(command(argv, root, &Env::real(core::now(), cwd)))
}

/// `q flow trash …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    crate::cli::run_module(argv, run)
}
