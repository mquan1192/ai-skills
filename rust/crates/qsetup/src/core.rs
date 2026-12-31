//! Port of shared/aiskills/installer_core.py @8a0e83738692: install record, backup, rollback,
//! settings merge.
//!
//! Rules kept from the Python core: dry run first (`plan_*` never writes); back up first, write after; `rollback`
//! puts every file back byte for byte; a file the user changed is never overwritten (three-way check against the
//! record), a foreign file stops the install unless `adopt`; only the package's own hook entries, allow lines and
//! text blocks are touched; the same install twice = nothing to do; `apply` first checks that the disk is still as
//! the dry run saw it.
//!
//! New in 4.0.0 (Rust): a hook entry is also recognised by `hook <name>`, its record key keeps the
//! old script name so an upgrade reads as `update`; the folder `.claude/qkit/bin/` is shared by the packages
//! (`SHARED`), so one package never removes or downgrades what another one still lists.

pub mod plug;

use qlib::hash::sha256_hex;
use qlib::i18n::{Folder, Strings};
use qlib::pyjson::{self, Map, Value, truthy};
use qlib::time::{Clock, strftime_local};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const SCHEMA: i64 = 1;
pub const RECORD: &str = "install-record.json";
pub const BACKUP: &str = "backup";
pub const PENDING: &str = "pending";
pub const BACKUP_MANIFEST: &str = "backup-manifest.json";
/// In a backup: files the user changed after that run.
pub const CHANGED_AFTER: &str = "changed-after";
pub const SETTINGS: &str = ".claude/settings.json";
/// An older install goes to `VIA_VERSION` first; 3.0.0 was never released.
const OLDEST_UPGRADE: (u64, u64, u64) = (2, 1, 0);
const NOT_UPGRADED: [(u64, u64, u64); 1] = [(3, 0, 0)];
pub const VIA_VERSION: &str = "2.3.1";
/// Files under this prefix belong to every folder-installed package.
pub const SHARED: &str = ".claude/qkit/";
const SUMS: &str = ".claude/qkit/bin/SHA256SUMS";
/// State folders that can hold an install record.
pub const STATE_DIRS: [&str; 4] = [".workflow", ".qkb", ".design", ".writing-style"];

static CORE_I18N: [(&str, &str); 3] = [
    ("vi", include_str!("data/core-i18n/vi.json")),
    ("en", include_str!("data/core-i18n/en.json")),
    ("ja", include_str!("data/core-i18n/ja.json")),
];

/// The core string tables ("op.*", "what.*", "blocked.*", "error.*", ...).
pub fn strings_folder() -> Folder {
    Folder::Embedded(&CORE_I18N)
}

// ---------------------------------------------------------------- operations

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Update,
    Same,
    KeepUser,
    Foreign,
    Adopt,
    Remove,
    KeepOrphan,
}

impl Op {
    pub fn name(self) -> &'static str {
        match self {
            Op::Add => "add",
            Op::Update => "update",
            Op::Same => "same",
            Op::KeepUser => "keep-user",
            Op::Foreign => "foreign",
            Op::Adopt => "adopt",
            Op::Remove => "remove",
            Op::KeepOrphan => "keep-orphan",
        }
    }
    pub fn changing(self) -> bool {
        matches!(self, Op::Add | Op::Update | Op::Adopt | Op::Remove)
    }
}

// ---------------------------------------------------------------- errors

#[derive(Debug, Clone)]
pub enum Field {
    Text(String),
    Error(Box<InstallError>),
}

/// Error with a message key ("error.*" of the core tables). An unknown key is its own text, so an operating system
/// error travels as `key` = its message.
#[derive(Debug, Clone)]
pub struct InstallError {
    pub key: String,
    pub fields: Vec<(&'static str, Field)>,
}

pub type Res<T> = Result<T, InstallError>;
/// Fields of a "what.*" / "blocked.*" line.
pub type Fields = Vec<(&'static str, String)>;

impl InstallError {
    pub fn new(key: &str, fields: &[(&'static str, &str)]) -> InstallError {
        InstallError {
            key: key.to_owned(),
            fields: fields.iter().map(|(k, v)| (*k, Field::Text((*v).to_owned()))).collect(),
        }
    }
    pub fn raw(msg: impl Into<String>) -> InstallError {
        InstallError { key: msg.into(), fields: Vec::new() }
    }
    fn with(mut self, name: &'static str, e: InstallError) -> InstallError {
        self.fields.push((name, Field::Error(Box::new(e))));
        self
    }
    /// The text in the language of `strings`.
    pub fn message(&self, strings: &Strings) -> String {
        let owned: Fields = self
            .fields
            .iter()
            .map(|(k, v)| {
                (*k, match v {
                    Field::Text(t) => t.clone(),
                    Field::Error(e) => e.message(strings),
                })
            })
            .collect();
        strings.t(&self.key, &refs(&owned))
    }
    /// `str(error)`: English.
    pub fn english(&self) -> String {
        self.message(&Strings::new(vec![strings_folder()], "en"))
    }
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.english())
    }
}

impl From<std::io::Error> for InstallError {
    fn from(e: std::io::Error) -> Self {
        InstallError::raw(e.to_string())
    }
}

impl From<qlib::err::QErr> for InstallError {
    fn from(e: qlib::err::QErr) -> Self {
        InstallError::raw(e.msg)
    }
}

impl From<InstallError> for qlib::err::QErr {
    fn from(e: InstallError) -> Self {
        qlib::err::QErr::failed(e.english())
    }
}

pub fn refs(fields: &Fields) -> Vec<(&str, &str)> {
    fields.iter().map(|(k, v)| (*k, v.as_str())).collect()
}

// ---------------------------------------------------------------- package

/// Where the new content of a file comes from.
#[derive(Debug, Clone)]
pub enum Src {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

impl Src {
    pub fn read(&self) -> Res<Vec<u8>> {
        match self {
            Src::Path(p) => read_bytes(p),
            Src::Bytes(b) => Ok(b.clone()),
        }
    }
}

/// A hook script of a package: the file name used up to 3.x / Python 4.0.0 and the name after `q hook`
/// (None: only old installs have it).
#[derive(Debug, Clone, Copy)]
pub struct Owned {
    pub script: &'static str,
    pub hook: Option<&'static str>,
}

/// What one plugin installs into a project.
#[derive(Debug, Clone, Default)]
pub struct Package {
    pub name: String,
    pub version: String,
    /// The plugin's state folder, relative to the project (".qkb", ".workflow", ...).
    pub state_dir: String,
    /// (source, destination relative to the project, "/" separators).
    pub files: Vec<(Src, String)>,
    /// {event: [hook group, ...]} for `.claude/settings.json`.
    pub hooks: Map<String, Value>,
    /// `permissions.allow` lines.
    pub allow: Vec<String>,
    pub owned: Vec<Owned>,
    /// (file relative to the project, text); the text is wrapped in the package markers.
    pub blocks: Vec<(String, String)>,
}

// ---------------------------------------------------------------- helpers

const TEXT_SUFFIXES: [&str; 32] = [
    ".md", ".txt", ".json", ".jsonl", ".py", ".sh", ".ps1", ".psm1", ".bat", ".cmd", ".css", ".scss", ".html", ".htm",
    ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".vue", ".svg", ".xml", ".yml", ".yaml", ".toml", ".ini", ".cfg",
    ".csv", ".tsv", ".sql", ".rst",
];

/// `os.path.splitext(path)[1].lower()`.
fn suffix(path: &str) -> String {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let stem_from = base.len() - base.trim_start_matches('.').len();
    match base.rfind('.') {
        Some(i) if i >= stem_from && i > 0 => base.get(i..).unwrap_or("").to_lowercase(),
        _ => String::new(),
    }
}

/// True for a text file: no NUL byte and, when the path is known, a text suffix.
pub fn is_text(data: &[u8], path: Option<&str>) -> bool {
    !data.contains(&0) && path.is_none_or(|p| TEXT_SUFFIXES.contains(&suffix(p).as_str()))
}

fn lf(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut it = data.iter().peekable();
    while let Some(&b) = it.next() {
        if b != b'\r' || it.peek() != Some(&&b'\n') {
            out.push(b);
        }
    }
    out
}

/// SHA-256 of the content; for a text file CRLF counts as LF.
pub fn content_sha(data: &[u8], path: Option<&str>) -> String {
    if is_text(data, path) { sha256_hex(&lf(data)) } else { sha256_hex(data) }
}

fn content_sha_file(path: &Path, rel: &str) -> Res<String> {
    Ok(content_sha(&read_bytes(path)?, Some(rel)))
}

pub fn read_bytes(path: &Path) -> Res<Vec<u8>> {
    std::fs::read(path).map_err(|e| InstallError::raw(format!("{}: {e}", path.display())))
}

pub fn sha256_file(path: &Path) -> Res<String> {
    Ok(sha256_hex(&read_bytes(path)?))
}

/// Exact SHA-256 of a file in the project, "dir" for a folder, None when nothing is there.
pub fn disk_sha(target: &Path, rel: &str) -> Res<Option<String>> {
    let path = safe_join(target, rel)?;
    if path.is_file() {
        return sha256_file(&path).map(Some);
    }
    Ok(path.exists().then(|| "dir".to_owned()))
}

pub fn canonical(v: &Value) -> String {
    pyjson::dumps(v, pyjson::Opts::utf8().sorted().compact())
}

pub fn sha256_json(v: &Value) -> String {
    sha256_hex(canonical(v).as_bytes())
}

pub fn dump_json(v: &Value) -> Vec<u8> {
    let mut s = pyjson::dumps(v, pyjson::Opts::utf8().indent(2));
    s.push('\n');
    s.into_bytes()
}

/// `s.decode("utf-8-sig")`.
pub fn decode_sig(b: &[u8], what: &str) -> Res<String> {
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b);
    String::from_utf8(b.to_vec()).map_err(|_| InstallError::raw(format!("{what}: not valid UTF-8")))
}

/// The byte order mark that `decode_sig` takes off, as text.
fn bom_of(b: &[u8]) -> &'static str {
    if b.starts_with(b"\xef\xbb\xbf") { "\u{feff}" } else { "" }
}

/// Absolute path of `rel` inside `target`; an error when `rel` leaves `target`.
pub fn safe_join(target: &Path, rel: &str) -> Res<PathBuf> {
    let mut head = rel.chars();
    let drive = head.next().is_some_and(|c| c.is_ascii_alphabetic()) && head.next() == Some(':');
    if rel.is_empty() || rel.starts_with('/') || drive || rel.contains('\\') {
        return Err(InstallError::new("error.bad_path", &[("path", rel)]));
    }
    if rel.split('/').any(|p| matches!(p, "" | "." | "..")) {
        return Err(InstallError::new("error.bad_path", &[("path", rel)]));
    }
    let root = qlib::fs::realpath(target);
    let joined = rel.split('/').fold(root.clone(), |p, part| p.join(part));
    let full = qlib::fs::realpath(&joined);
    let root_n = qlib::fs::normcase(&root.to_string_lossy());
    let full_n = qlib::fs::normcase(&full.to_string_lossy());
    let sep = std::path::MAIN_SEPARATOR;
    let inside = full_n == root_n || full_n.starts_with(&format!("{}{sep}", root_n.trim_end_matches(sep)));
    if !inside {
        return Err(InstallError::new("error.outside", &[("path", rel)]));
    }
    Ok(joined)
}

/// Where the symbolic link at `path` points. Unix only: on Windows a link is replaced by the new file.
fn link_of(path: &Path) -> Option<PathBuf> {
    if cfg!(unix) { std::fs::read_link(path).ok() } else { None }
}

pub fn is_followed(path: &Path) -> bool {
    link_of(path).is_some()
}

/// The file that a write to `path` changes: the end of a symbolic link, else `path`.
fn real_file(path: &Path, shown: &str) -> Res<PathBuf> {
    if !is_followed(path) {
        return Ok(path.to_path_buf());
    }
    std::fs::canonicalize(path).map_err(|_| InstallError::new("error.link_broken", &[("path", shown)]))
}

/// Refuse a `rel` that is a symbolic link out of the project, or to nothing. For writes that do not come from a plan
/// of this module.
pub fn check_link(target: &Path, rel: &str) -> Res<()> {
    let path = rel.split('/').fold(target.to_path_buf(), |p, part| p.join(part));
    if is_followed(&path) {
        real_file(&path, rel)?;
        safe_join(target, rel)?;
    }
    Ok(())
}

/// Every link that a plan writes through can be followed, and no two written paths are one file: the second write
/// would undo the first.
fn check_links(plan: &Plan) -> Res<()> {
    let new = |f: &&FileItem| matches!(f.op, Op::Add | Op::Update | Op::Adopt | Op::Remove);
    let mut rels: Vec<(&str, bool)> =
        plan.files.iter().filter(new).map(|f| (f.dest.as_str(), f.op == Op::Remove)).collect();
    rels.extend(plan.settings.iter().filter(|s| s.data.is_some()).map(|_| (SETTINGS, false)));
    let blocks = plan.blocks.iter().filter(|b| b.data.is_some() || b.delete);
    rels.extend(blocks.map(|b| (b.file.as_str(), b.delete)));
    let paths: Vec<_> = rels.iter().map(|(rel, gone)| Ok((*rel, *gone, safe_join(&plan.target, rel)?))).collect::<Res<_>>()?;
    if !paths.iter().any(|(_, _, p)| is_followed(p)) {
        return Ok(());
    }
    let mut seen: BTreeMap<PathBuf, &str> = BTreeMap::new();
    for (rel, gone, path) in &paths {
        // a delete takes the link, not the file behind it
        let real = if *gone && is_followed(path) { path.clone() } else { real_file(path, rel)? };
        if let Some(other) = seen.insert(real, rel) {
            return Err(InstallError::new("error.same_file", &[("path", rel), ("other", other)]));
        }
    }
    Ok(())
}

/// Make `path` (new) with `data` and the permission bits of `like`; it is never more open than that in between.
#[cfg(unix)]
fn create_like(path: &Path, data: &[u8], like: &Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let bits = like.metadata()?.permissions().mode() & 0o777;
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(bits).open(path)?;
    f.write_all(data)?;
    f.set_permissions(std::fs::Permissions::from_mode(bits)) // the umask can have cut some
}

#[cfg(not(unix))]
fn create_like(path: &Path, data: &[u8], _like: &Path) -> std::io::Result<()> {
    std::fs::write(path, data)
}

/// Write through `<path>.qkit-tmp` and a rename. On Unix a symbolic link stays and its target is written, and a file
/// that is there keeps its permission bits.
pub fn write_bytes(path: &Path, data: &[u8]) -> Res<()> {
    write_like(path, data, None)
}

/// `write_bytes`; a file that is not there gets the permission bits of `like` (Unix).
pub fn write_like(path: &Path, data: &[u8], like: Option<&Path>) -> Res<()> {
    if let Some(folder) = path.parent()
        && !folder.is_dir()
    {
        std::fs::create_dir_all(folder)?;
    }
    let path = real_file(path, &path.to_string_lossy())?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".qkit-tmp");
    let tmp = PathBuf::from(tmp);
    match if path.is_file() { Some(path.as_path()) } else { like } {
        Some(like) => create_like(&tmp, data, like)?,
        None => std::fs::write(&tmp, data)?,
    }
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// Put back a symbolic link that the run deleted (Unix), when it still leads to a file of the project.
#[cfg(unix)]
fn restore_link(target: &Path, rel: &str, to: &str) -> Res<()> {
    let path = safe_join(target, rel)?;
    if path.symlink_metadata().is_ok() {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::os::unix::fs::symlink(to, &path)?;
    if !path.is_file() || safe_join(target, rel).is_err() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn restore_link(_target: &Path, _rel: &str, _to: &str) -> Res<()> {
    Ok(())
}

/// Write (`data`, `write_like`) or delete (None) a file. Windows refuses both for the `q.exe` that is running this
/// command: the old file then moves to `<aside>/in-use/`, inside the backup of this run.
fn replace_file(path: &Path, data: Option<&[u8]>, like: Option<&Path>, aside: &Path) -> Res<()> {
    let act = || match data {
        Some(d) => write_like(path, d, like),
        None => std::fs::remove_file(path).map_err(InstallError::from),
    };
    let Err(first) = act() else { return Ok(()) };
    if !cfg!(windows) || !path.is_file() || path.extension().is_none_or(|e| e != "exe") {
        return Err(first);
    }
    let folder = aside.join("in-use");
    std::fs::create_dir_all(&folder)?;
    let free = (1..1000).map(|n| folder.join(format!("q-{n}.exe"))).find(|p| !p.exists());
    std::fs::rename(path, free.ok_or(first)?)?;
    if data.is_some() { act() } else { Ok(()) }
}

/// The install record in `<target>/<state_dir>`, None when there is none.
pub fn read_record(target: &Path, state_dir: &str) -> Res<Option<Map<String, Value>>> {
    let rel = format!("{state_dir}/{RECORD}");
    let path = safe_join(target, &rel)?;
    if !path.is_file() {
        return Ok(None);
    }
    let text = decode_sig(&read_bytes(&path)?, &rel)
        .ok()
        .and_then(|t| pyjson::loads(&t).ok())
        .ok_or_else(|| InstallError::new("error.record_json", &[("path", &rel)]))?;
    match text {
        Value::Object(m) if m.get("schema").and_then(Value::as_i64) == Some(SCHEMA) => Ok(Some(m)),
        _ => Err(InstallError::new("error.record_format", &[("path", &rel)])),
    }
}

/// True when an install of this version must be taken to `VIA_VERSION` first.
pub fn too_old(version: Option<&str>) -> bool {
    let mut parts = version.unwrap_or("").splitn(3, '.');
    let mut full = || parts.next().filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?.parse::<u64>().ok();
    let (Some(a), Some(b)) = (full(), full()) else { return false };
    let Some(rest) = parts.next() else { return false };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let Ok(c) = digits.parse::<u64>() else { return false };
    (a, b, c) < OLDEST_UPGRADE || NOT_UPGRADED.contains(&(a, b, c))
}

fn list<'a>(m: Option<&'a Map<String, Value>>, key: &str) -> &'a [Value] {
    m.and_then(|m| m.get(key)).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn text_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// {dest: sha256} of a record.
pub fn record_files(record: Option<&Map<String, Value>>) -> BTreeMap<String, String> {
    list(record, "files")
        .iter()
        .filter_map(|e| Some((text_of(e, "dest")?.to_owned(), text_of(e, "sha256").unwrap_or("").to_owned())))
        .collect()
}

/// Files of the record that were the user's before the install: an uninstall or a later version that drops them
/// leaves them in place.
pub fn record_user(record: Option<&Map<String, Value>>) -> BTreeSet<String> {
    list(record, "files")
        .iter()
        .filter(|e| e.get("user").is_some_and(truthy))
        .filter_map(|e| text_of(e, "dest").map(str::to_owned))
        .collect()
}

/// What the other packages' records say about the shared folder: {dest: [sha256, ...]}.
fn others_shared(target: &Path, own_state: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for state in STATE_DIRS.iter().filter(|s| **s != own_state) {
        // A damaged record of another package is that package's problem, not a reason to stop here.
        let Ok(Some(rec)) = read_record(target, state) else { continue };
        for (dest, sha) in record_files(Some(&rec)) {
            if dest.starts_with(SHARED) {
                out.entry(dest).or_default().push(sha);
            }
        }
    }
    out
}

/// True when a shared file is exactly as some Q Kit install wrote it: another record or the `SHA256SUMS` next to
/// it says so (a record can lag behind when another package updated the folder).
fn shared_as_installed(target: &Path, rel: &str, cur: &str, others: &BTreeMap<String, Vec<String>>) -> bool {
    if others.get(rel).is_some_and(|l| l.iter().any(|s| s == cur)) {
        return true;
    }
    let Some(sums) = safe_join(target, SUMS).ok().and_then(|p| std::fs::read_to_string(p).ok()) else { return false };
    let rows: Vec<(&str, &str)> = sums.lines().filter_map(|l| l.split_once("  ")).collect();
    if rel == SUMS {
        return !rows.is_empty() && rows.iter().all(|(h, _)| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    let name = rel.strip_prefix(".claude/qkit/bin/").unwrap_or(rel);
    rows.iter().any(|(h, n)| *h == cur && n.trim_start_matches('*').trim_start_matches("bin/") == name)
}

// ---------------------------------------------------------------- settings.json

/// (script name, text after the script or hook name) when the command calls a script of the package.
fn owned<'a>(command: &'a str, scripts: &[Owned]) -> Option<(&'static str, &'a str)> {
    let hit = |word: &str, before: &[char], after: &[char]| {
        command.match_indices(word).find_map(|(i, _)| {
            let head = command.get(..i)?;
            let tail = command.get(i + word.len()..)?;
            let ok = (head.is_empty() || head.ends_with(before)) && (tail.is_empty() || tail.starts_with(after));
            ok.then_some(tail)
        })
    };
    scripts.iter().find_map(|o| {
        let old = hit(o.script, &['\\', '/', '"', '\'', ' '], &['"', '\'', ' ', '\n']);
        let new = || o.hook.and_then(|h| hit(&format!("hook {h}"), &[' '], &['"', '\'', ' ', ';', '\n']));
        old.or_else(new).map(|tail| (o.script, tail))
    })
}

fn command_of(entry: &Value) -> &str {
    text_of(entry, "command").unwrap_or("")
}

/// (event, group index, entry index, entry) for every hook entry.
fn entries(settings: &Value) -> Vec<(String, usize, usize, Value)> {
    let mut out = Vec::new();
    let Some(hooks) = settings.get("hooks").and_then(Value::as_object) else { return out };
    for (event, groups) in hooks {
        for (gi, group) in groups.as_array().into_iter().flatten().enumerate() {
            for (ei, entry) in group.get("hooks").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if entry.is_object() {
                    out.push((event.clone(), gi, ei, entry.clone()));
                }
            }
        }
    }
    out
}

fn group_at<'a>(settings: &'a Value, event: &str, gi: usize) -> Option<&'a Value> {
    settings.get("hooks")?.get(event)?.get(gi)
}

/// Identity of a package hook entry: event + matcher + script (+ first argument).
pub fn entry_key(event: &str, group: Option<&Value>, entry: &Value, scripts: &[Owned]) -> String {
    let matcher = group.and_then(|g| text_of(g, "matcher")).unwrap_or("");
    let (script, tail) = owned(command_of(entry), scripts).unwrap_or(("None", ""));
    let tail = tail.strip_prefix(['"', '\'']).unwrap_or(tail);
    let word = tail.trim_start();
    let arg: String = if word.len() == tail.len() {
        String::new()
    } else {
        word.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
    };
    format!("{event}|{matcher}|{script}|{arg}")
}

fn drop_entries(settings: &mut Value, mut at: Vec<(String, usize, usize)>) {
    at.sort();
    for (event, gi, ei) in at.into_iter().rev() {
        let l = settings
            .get_mut("hooks")
            .and_then(|h| h.get_mut(&event))
            .and_then(|g| g.get_mut(gi))
            .and_then(|g| g.get_mut("hooks"))
            .and_then(Value::as_array_mut);
        if let Some(l) = l
            && ei < l.len()
        {
            l.remove(ei);
        }
    }
    // Groups without entries, events without groups and an empty "hooks" go away.
    let Some(root) = settings.as_object_mut() else { return };
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        for groups in hooks.values_mut().filter_map(Value::as_array_mut) {
            groups.retain(|g| g.get("hooks").and_then(Value::as_array).is_none_or(|l| !l.is_empty()));
        }
        hooks.retain(|_, g| truthy(g));
    }
    if root.get("hooks").is_some_and(|h| !truthy(h)) {
        root.shift_remove("hooks");
    }
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_owned)).collect()
}

fn settings_of(record: Option<&Map<String, Value>>) -> Option<&Map<String, Value>> {
    record.and_then(|r| r.get("settings")).and_then(Value::as_object)
}

fn entries_of(old: Option<&Map<String, Value>>) -> Map<String, Value> {
    old.and_then(|o| o.get("entries")).and_then(Value::as_object).cloned().unwrap_or_default()
}

fn flag(m: Option<&Map<String, Value>>, key: &str) -> bool {
    m.and_then(|m| m.get(key)).is_some_and(truthy)
}

/// Report of a settings change: (operation, entry key or "allow:<line>").
pub type Report = Vec<(Op, String)>;

/// New settings and a report for one package, plus the settings part of the new record: `{"entries": {key: sha},
/// "allow_added": [...]}` (+ "allow_created" / "permissions_created" when the install made that key).
pub fn merge_settings(
    current: &Value,
    package: &Package,
    record: Option<&Map<String, Value>>,
    adopt: bool,
) -> Res<(Value, Report, Map<String, Value>)> {
    let mut settings = if current.is_object() { current.clone() } else { Value::Object(Map::new()) };
    let old = settings_of(record);
    let old_entries = entries_of(old);
    let mut report: Report = Vec::new();
    let mut wanted: Vec<(String, String, Value, Value, String)> = Vec::new(); // key, event, group, entry, sha
    for (event, groups) in &package.hooks {
        for group in groups.as_array().into_iter().flatten() {
            for entry in group.get("hooks").and_then(Value::as_array).into_iter().flatten() {
                if owned(command_of(entry), &package.owned).is_none() {
                    return Err(InstallError::new("error.hook_not_owned", &[("event", event)]));
                }
                let key = entry_key(event, Some(group), entry, &package.owned);
                let row = (key.clone(), event.clone(), group.clone(), entry.clone(), sha256_json(entry));
                match wanted.iter_mut().find(|w| w.0 == key) {
                    Some(w) => *w = row,
                    None => wanted.push(row),
                }
            }
        }
    }
    let want = |key: &str| wanted.iter().find(|w| w.0 == key);

    let mut kept_user = BTreeSet::new();
    let mut in_place = BTreeSet::new();
    let mut remove: Vec<(String, usize, usize)> = Vec::new();
    let mut removed_keys = BTreeSet::new();
    for (event, gi, ei, entry) in entries(&settings) {
        if owned(command_of(&entry), &package.owned).is_none() {
            continue;
        }
        let key = entry_key(&event, group_at(&settings, &event, gi), &entry, &package.owned);
        let sha = sha256_json(&entry);
        let as_wanted = want(&key).is_some_and(|w| w.4 == sha);
        if as_wanted && !in_place.contains(&key) {
            in_place.insert(key); // already as wanted: keep its place, report nothing
        } else if as_wanted || adopt || old_entries.get(&key).and_then(Value::as_str) == Some(&sha) {
            remove.push((event, gi, ei));
            removed_keys.insert(key);
        } else {
            report.push((Op::KeepUser, key.clone()));
            kept_user.insert(key);
        }
    }
    drop_entries(&mut settings, remove);
    for key in removed_keys {
        if want(&key).is_none() && !kept_user.contains(&key) && !in_place.contains(&key) {
            report.push((Op::Remove, key));
        }
    }

    let mut rec_entries = Map::new();
    let Some(root) = settings.as_object_mut() else { return Err(InstallError::raw("settings: not an object")) };
    for (key, event, group, entry, sha) in &wanted {
        if kept_user.contains(key) {
            continue;
        }
        rec_entries.insert(key.clone(), Value::from(sha.clone()));
        if in_place.contains(key) {
            continue;
        }
        let mut new_group = group.as_object().cloned().unwrap_or_default();
        new_group.shift_remove("hooks");
        new_group.insert("hooks".into(), Value::Array(vec![entry.clone()]));
        let hooks = root.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
        let Some(hooks) = hooks.as_object_mut() else {
            return Err(InstallError::new("error.settings_object", &[("path", SETTINGS)]));
        };
        if let Some(l) = hooks.entry(event.clone()).or_insert_with(|| Value::Array(Vec::new())).as_array_mut() {
            l.push(Value::Object(new_group));
        } else {
            return Err(InstallError::new("error.settings_object", &[("path", SETTINGS)]));
        }
        report.push((if old_entries.contains_key(key) { Op::Update } else { Op::Add }, key.clone()));
    }

    let allow_old = strs(old.and_then(|o| o.get("allow_added")));
    let mut allow_added: Vec<Value> = Vec::new();
    let perms = root.get("permissions").and_then(Value::as_object);
    let had_perms = perms.is_some();
    let had_allow = perms.is_some_and(|p| p.contains_key("allow"));
    let mut allow: Vec<Value> =
        perms.and_then(|p| p.get("allow")).and_then(Value::as_array).cloned().unwrap_or_default();
    for line in &package.allow {
        if !allow.iter().any(|a| a.as_str() == Some(line)) {
            allow.push(Value::from(line.clone()));
            allow_added.push(Value::from(line.clone()));
            report.push((Op::Add, format!("allow:{line}")));
        } else if allow_old.contains(line) {
            allow_added.push(Value::from(line.clone()));
        }
    }
    for line in &allow_old {
        if !package.allow.contains(line)
            && let Some(i) = allow.iter().position(|a| a.as_str() == Some(line))
        {
            allow.remove(i);
            report.push((Op::Remove, format!("allow:{line}")));
        }
    }
    let mut rec = Map::new();
    rec.insert("entries".into(), Value::Object(rec_entries));
    rec.insert("allow_added".into(), Value::Array(allow_added));
    if had_allow || !allow.is_empty() {
        // never add an empty "allow" the user did not have
        if !had_perms || flag(old, "permissions_created") {
            rec.insert("permissions_created".into(), Value::Bool(true));
        }
        if !had_allow || flag(old, "allow_created") {
            rec.insert("allow_created".into(), Value::Bool(true));
        }
        if !had_perms {
            root.insert("permissions".into(), Value::Object(Map::new()));
        }
        if let Some(p) = root.get_mut("permissions").and_then(Value::as_object_mut) {
            p.insert("allow".into(), Value::Array(allow));
        }
    }
    Ok((settings, report, rec))
}

/// Settings without the package's own unchanged entries and added allow lines. An "allow" list or a "permissions"
/// object that the install created goes away again when it is empty.
fn unmerge_settings(current: &Value, package: &Package, record: &Map<String, Value>) -> (Value, Report) {
    let mut settings = if current.is_object() { current.clone() } else { Value::Object(Map::new()) };
    let old = settings_of(Some(record));
    let old_entries = entries_of(old);
    let mut report: Report = Vec::new();
    let mut remove = Vec::new();
    for (event, gi, ei, entry) in entries(&settings) {
        if owned(command_of(&entry), &package.owned).is_none() {
            continue;
        }
        let key = entry_key(&event, group_at(&settings, &event, gi), &entry, &package.owned);
        if old_entries.get(&key).and_then(Value::as_str) == Some(&sha256_json(&entry)) {
            remove.push((event, gi, ei));
            report.push((Op::Remove, key));
        } else {
            report.push((Op::KeepUser, key));
        }
    }
    drop_entries(&mut settings, remove);
    let Some(root) = settings.as_object_mut() else { return (settings, report) };
    let mut empty_perms = false;
    if let Some(perms) = root.get_mut("permissions").and_then(Value::as_object_mut) {
        if let Some(allow) = perms.get_mut("allow").and_then(Value::as_array_mut) {
            for line in strs(old.and_then(|o| o.get("allow_added"))) {
                if let Some(i) = allow.iter().position(|a| a.as_str() == Some(&line)) {
                    allow.remove(i);
                    report.push((Op::Remove, format!("allow:{line}")));
                }
            }
            if allow.is_empty() && flag(old, "allow_created") {
                perms.shift_remove("allow");
            }
        }
        empty_perms = perms.is_empty();
    }
    if empty_perms && flag(old, "permissions_created") {
        root.shift_remove("permissions");
    }
    (settings, report)
}

/// Settings without the hook entries that an install record lists and that are still exactly as that install wrote
/// them, without knowing the package (`q setup … --way plugin`). Returns (settings, removed keys).
pub fn drop_recorded_entries(current: &Value, record: Option<&Map<String, Value>>) -> (Value, Vec<String>) {
    let mut settings = if current.is_object() { current.clone() } else { Value::Object(Map::new()) };
    let mut left: Vec<(String, String)> = entries_of(settings_of(record))
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
        .collect();
    let (mut removed, mut drop) = (Vec::new(), Vec::new());
    for (event, gi, ei, entry) in entries(&settings) {
        let sha = sha256_json(&entry);
        if let Some(i) = left.iter().position(|(k, s)| *s == sha && k.split('|').next() == Some(&event)) {
            drop.push((event, gi, ei));
            removed.push(left.remove(i).0);
        }
    }
    drop_entries(&mut settings, drop);
    removed.sort();
    (settings, removed)
}

// ---------------------------------------------------------------- text blocks

fn begin(name: &str) -> String {
    format!("<!-- BEGIN qkit:{name} -->")
}

fn strip_eol(s: &str) -> &str {
    s.trim_matches(['\r', '\n'])
}

/// (start, end, inner) of the package block; `end` is after the END marker. Markers before 3.1.0 and the 2.x names
/// without "q-" are found too.
fn find_block(text: &str, name: &str) -> Res<Option<(usize, usize, String)>> {
    let old = |n: &str| (format!("<!-- BEGIN ai-skills:{n} -->"), format!("<!-- END ai-skills:{n} -->"));
    let mut marks = vec![(begin(name), format!("<!-- END qkit:{name} -->")), old(name)];
    if let Some(short) = name.strip_prefix("q-") {
        marks.push(old(short));
    }
    let Some((i, b, e)) = marks.into_iter().find_map(|(b, e)| text.find(&b).map(|i| (i, b, e))) else {
        return Ok(None);
    };
    let from = i + b.len();
    let rest = text.get(from..).unwrap_or("");
    let j = rest.find(&e).ok_or_else(|| InstallError::new("error.no_end_marker", &[("name", name)]))?;
    let inner = strip_eol(rest.get(..j).unwrap_or("")).to_owned();
    Ok(Some((i, from + j + e.len(), inner)))
}

/// The block has the line ending of the first line of `text`.
fn put_block(text: &str, name: &str, inner: &str) -> Res<String> {
    let crlf = text.split_once('\n').is_some_and(|(first, _)| first.ends_with('\r'));
    let eol = if crlf { "\r\n" } else { "\n" };
    let mut block = format!("{}\n{}\n<!-- END qkit:{name} -->", begin(name), strip_eol(inner));
    if crlf {
        block = block.replace("\r\n", "\n").replace('\n', eol);
    }
    if let Some((s, e, _)) = find_block(text, name)? {
        return Ok(format!("{}{block}{}", text.get(..s).unwrap_or(""), text.get(e..).unwrap_or("")));
    }
    let mut out = text.to_owned();
    if !out.is_empty() {
        out.push_str(&eol.repeat(if out.ends_with('\n') { 1 } else { 2 }));
    }
    out.push_str(&block);
    out.push_str(eol);
    Ok(out)
}

/// `text` without the package block and the blank line `put_block` added before it.
fn drop_block(text: &str, name: &str) -> Res<String> {
    let Some((s, e, _)) = find_block(text, name)? else { return Ok(text.to_owned()) };
    let (head, tail) = (text.get(..s).unwrap_or(""), text.get(e..).unwrap_or(""));
    // without the blank line at its end
    let cut = head.strip_suffix("\r\n").or_else(|| head.strip_suffix('\n')).filter(|h| h.ends_with('\n'));
    if strip_eol(tail).is_empty() {
        return Ok(cut.unwrap_or(head).to_owned());
    }
    if head.is_empty() || cut.is_some() {
        return Ok(format!("{head}{}", tail.trim_start_matches(['\r', '\n'])));
    }
    Ok(format!("{head}{tail}"))
}

// ---------------------------------------------------------------- plan

#[derive(Debug, Clone)]
pub struct FileItem {
    pub op: Op,
    pub dest: String,
    pub src: Option<Src>,
    pub old: Option<String>,
    pub new: Option<String>,
    pub user: bool,
}

#[derive(Debug, Clone)]
pub struct SettingsItem {
    pub report: Report,
    /// New bytes, None = no change.
    pub data: Option<Vec<u8>>,
    pub rec: Map<String, Value>,
}

#[derive(Debug, Clone)]
pub struct BlockItem {
    pub op: Op,
    pub file: String,
    pub data: Option<Vec<u8>>,
    pub sha: Option<String>,
    pub created: bool,
    pub delete: bool,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub target: PathBuf,
    pub package: Package,
    pub record: Option<Map<String, Value>>,
    pub uninstall: bool,
    pub files: Vec<FileItem>,
    pub settings: Option<SettingsItem>,
    pub blocks: Vec<BlockItem>,
    /// Reasons that stop `apply` ("blocked.*").
    pub blocked: Vec<(String, Fields)>,
    /// (dest, new bytes) for files the user changed.
    pub pending: Vec<(String, Vec<u8>)>,
    /// `disk_sha` of every path the dry run looked at (checked by `apply`).
    pub disk: BTreeMap<String, Option<String>>,
}

impl Plan {
    fn new(target: &Path, package: &Package, record: Option<Map<String, Value>>, uninstall: bool) -> Plan {
        Plan {
            target: target.to_path_buf(),
            package: package.clone(),
            record,
            uninstall,
            files: Vec::new(),
            settings: None,
            blocks: Vec::new(),
            blocked: Vec::new(),
            pending: Vec::new(),
            disk: BTreeMap::new(),
        }
    }

    pub fn block(&mut self, key: &str, fields: &[(&'static str, &str)]) {
        self.blocked.push((key.to_owned(), fields.iter().map(|(k, v)| (*k, (*v).to_owned())).collect()));
    }

    /// Remember the state of `rel` as the dry run saw it.
    pub fn look(&mut self, rel: &str) -> Res<()> {
        let sha = disk_sha(&self.target, rel)?;
        self.disk.insert(rel.to_owned(), sha);
        Ok(())
    }

    /// (old, new) when an install over an older record changes only the version: the record must be written too.
    pub fn version_change(&self) -> Option<(String, String)> {
        let rec = self.record.as_ref().filter(|r| !self.uninstall && !r.is_empty())?;
        let old = rec.get("version").and_then(Value::as_str).unwrap_or("");
        (old != self.package.version)
            .then(|| (if old.is_empty() { "?" } else { old }.to_owned(), self.package.version.clone()))
    }

    pub fn changes(&self) -> usize {
        self.files.iter().filter(|f| f.op.changing()).count()
            + usize::from(self.version_change().is_some())
            + usize::from(self.settings.as_ref().is_some_and(|s| s.data.is_some()))
            + self.blocks.iter().filter(|b| matches!(b.op, Op::Add | Op::Update | Op::Remove)).count()
    }

    /// (operation, string key, fields): what changes, then what stops the run.
    pub fn lines(&self) -> Vec<(&'static str, String, Fields)> {
        let mut out: Vec<(&'static str, String, Fields)> = Vec::new();
        for f in self.files.iter().filter(|f| f.op != Op::Same) {
            out.push((f.op.name(), "what.file".into(), vec![("path", f.dest.clone())]));
        }
        for (op, key) in self.settings.iter().flat_map(|s| &s.report) {
            let path = ("path", SETTINGS.to_owned());
            if let Some(line) = key.strip_prefix("allow:") {
                out.push((op.name(), "what.settings_allow".into(), vec![path, ("line", line.to_owned())]));
            } else {
                // kept on uninstall: the entry calls a script this uninstall removes, the user must delete it
                let kept = *op == Op::KeepUser && self.uninstall;
                let what = if kept { "what.settings_hook_kept" } else { "what.settings_hook" };
                out.push((op.name(), what.into(), vec![path, ("hook", key.clone())]));
            }
        }
        for b in self.blocks.iter().filter(|b| b.op != Op::Same) {
            let fields = vec![("name", self.package.name.clone()), ("path", b.file.clone())];
            out.push((b.op.name(), "what.block".into(), fields));
        }
        if let Some((old, new)) = self.version_change() {
            let path = format!("{}/{RECORD}", self.package.state_dir);
            out.push((Op::Update.name(), "what.record_version".into(), vec![("path", path), ("old", old), ("new", new)]));
        }
        for (key, fields) in &self.blocked {
            out.push(("blocked", key.clone(), fields.clone()));
        }
        out
    }

    /// Remember the state files `apply` writes: the install record and the pending copies.
    fn look_state(&mut self) -> Res<()> {
        let state = self.package.state_dir.clone();
        self.look(&format!("{state}/{RECORD}"))?;
        let dests: Vec<String> = self.pending.iter().map(|(d, _)| d.clone()).collect();
        dests.iter().try_for_each(|d| self.look(&format!("{state}/{PENDING}/{d}")))
    }
}

/// Binaries that `q setup fetch` put into the project's own `bin/`: in no record, but exactly as the `SHA256SUMS`
/// there lists them. They belong to the install, so an update and an uninstall take them along.
fn fetched_binaries(target: &Path, known: &BTreeMap<String, String>) -> Res<Vec<(String, String)>> {
    let path = safe_join(target, SUMS)?;
    if !known.contains_key(SUMS) || !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = read_bytes(&path)?;
    let text = String::from_utf8_lossy(&raw);
    let mut out = Vec::new();
    for (sha, name) in crate::env::sums(&text).filter(|(_, n)| crate::env::is_binary(n)) {
        let dest = format!(".claude/qkit/bin/{name}");
        if !known.contains_key(&dest) && disk_sha(target, &dest)?.as_deref() == Some(sha) {
            out.push((dest, sha.to_owned()));
        }
    }
    Ok(out)
}

/// Recorded binaries of other machines that this kit does not hold but its `SHA256SUMS` lists exactly as they are in
/// the project: an install from a machine that has only its own binary leaves them.
fn same_binaries<'a>(target: &Path, package: &Package, gone: impl Iterator<Item = &'a String>) -> Res<Vec<String>> {
    let Some((src, _)) = package.files.iter().find(|(_, d)| d == SUMS) else { return Ok(Vec::new()) };
    let raw = src.read()?;
    let text = String::from_utf8_lossy(&raw);
    let mut out = Vec::new();
    for dest in gone {
        let name = dest.strip_prefix(".claude/qkit/bin/").filter(|n| crate::env::is_binary(n));
        let Some((want, _)) = name.and_then(|n| crate::env::sums(&text).find(|(_, x)| *x == n)) else { continue };
        if disk_sha(target, dest)?.as_deref() == Some(want) {
            out.push(dest.clone());
        }
    }
    Ok(out)
}

/// Dry run of an install or update. Writes nothing.
pub fn plan_install(target: &Path, package: &Package, adopt: bool) -> Res<Plan> {
    let record = read_record(target, &package.state_dir)?;
    let mut known = record_files(record.as_ref());
    known.extend(fetched_binaries(target, &known)?);
    let users = record_user(record.as_ref());
    let others = others_shared(target, &package.state_dir);
    let mut plan = Plan::new(target, package, record.clone(), false);
    if let Some(rec) = &record {
        let version = rec.get("version").and_then(Value::as_str);
        if too_old(version) && !flag(Some(rec), "from_version_1") {
            let f = [("package", package.name.as_str()), ("version", version.unwrap_or("")), ("oldest", VIA_VERSION)];
            plan.block("blocked.too_old", &f);
        }
    }
    let mut new_dests = BTreeSet::new();
    for (src, dest) in &package.files {
        let path = safe_join(target, dest)?;
        if !new_dests.insert(dest.clone()) {
            return Err(InstallError::new("error.dest_twice", &[("path", dest)]));
        }
        let data = src.read()?;
        let new = content_sha(&data, Some(dest));
        plan.look(dest)?;
        let mut item = FileItem {
            op: Op::Add,
            dest: dest.clone(),
            src: Some(src.clone()),
            old: None,
            new: Some(new.clone()),
            user: users.contains(dest),
        };
        if path.is_file() {
            let cur = content_sha_file(&path, dest)?;
            let shared = dest.starts_with(SHARED) && shared_as_installed(target, dest, &cur, &others);
            if cur == new {
                item.op = Op::Same;
                if !known.contains_key(dest) && !shared {
                    item.user = true; // the user's own file, already the same: not the package's
                }
            } else if shared || known.get(dest) == Some(&cur) {
                item.op = Op::Update;
            } else if known.contains_key(dest) {
                item.op = Op::KeepUser;
                plan.pending.push((dest.clone(), data));
            } else if adopt {
                item.op = Op::Adopt;
                item.user = true;
            } else {
                item.op = Op::Foreign;
                plan.block("blocked.foreign", &[("package", &package.name), ("path", dest)]);
            }
            item.old = Some(cur);
        } else if path.exists() {
            plan.block("blocked.not_file", &[("path", dest)]);
        }
        plan.files.push(item);
    }
    for dest in same_binaries(target, package, known.keys().filter(|d| !new_dests.contains(*d)))? {
        plan.look(&dest)?;
        let sha = known.get(&dest).cloned();
        let user = users.contains(&dest);
        plan.files.push(FileItem { op: Op::Same, dest: dest.clone(), src: None, old: sha.clone(), new: sha, user });
        new_dests.insert(dest);
    }
    plan_leaving(&mut plan, known.iter().filter(|(d, _)| !new_dests.contains(*d)), &users, &others)?;
    plan_settings(&mut plan, adopt)?;
    let old: Vec<Value> = list(record.as_ref(), "blocks").to_vec();
    let of = |rel: &str| old.iter().find(|b| text_of(b, "file") == Some(rel));
    let was = |b: Option<&Value>| {
        let sha = b.and_then(|b| text_of(b, "sha256")).map(str::to_owned);
        (sha, b.and_then(|b| b.get("created")).is_some_and(truthy))
    };
    for (rel, inner) in &package.blocks {
        let (sha, created) = was(of(rel));
        plan_block(&mut plan, rel, Some(inner), sha.as_deref(), created)?;
    }
    for blk in &old {
        let rel = text_of(blk, "file").unwrap_or("");
        if !package.blocks.iter().any(|(r, _)| r == rel) {
            let (sha, created) = was(Some(blk));
            plan_block(&mut plan, rel, None, sha.as_deref(), created)?;
        }
    }
    check_links(&plan)?;
    plan.look_state()?;
    Ok(plan)
}

/// Recorded files that go away: removed when unchanged, else kept. A shared file another package lists stays, with
/// no line in the report.
fn plan_leaving<'a>(
    plan: &mut Plan,
    known: impl Iterator<Item = (&'a String, &'a String)>,
    users: &BTreeSet<String>,
    others: &BTreeMap<String, Vec<String>>,
) -> Res<()> {
    for (dest, sha) in known {
        let path = safe_join(&plan.target, dest)?;
        plan.look(dest)?;
        if !path.is_file() || others.contains_key(dest) {
            continue;
        }
        let cur = content_sha_file(&path, dest)?;
        let own = cur == *sha || (dest.starts_with(SHARED) && shared_as_installed(&plan.target, dest, &cur, others));
        let op = if own && !users.contains(dest) { Op::Remove } else { Op::KeepOrphan };
        let user = users.contains(dest);
        plan.files.push(FileItem { op, dest: dest.clone(), src: None, old: Some(cur), new: None, user });
    }
    Ok(())
}

/// Dry run of an uninstall: unchanged files, own settings entries and unchanged blocks go away.
pub fn plan_uninstall(target: &Path, package: &Package) -> Res<Plan> {
    let record = read_record(target, &package.state_dir)?;
    let mut plan = Plan::new(target, package, record.clone(), true);
    let Some(record) = record else {
        plan.block("blocked.no_record", &[("package", &package.name), ("path", &package.state_dir)]);
        return Ok(plan);
    };
    let others = others_shared(target, &package.state_dir);
    let mut known = record_files(Some(&record));
    if !others.contains_key(SUMS) {
        known.extend(fetched_binaries(target, &known)?);
    }
    plan_leaving(&mut plan, known.iter(), &record_user(Some(&record)), &others)?;
    // `user` hides a kept file from the report of an install; an uninstall names every file it leaves
    plan.files.iter_mut().for_each(|f| f.user = false);
    let path = safe_join(target, SETTINGS)?;
    plan.look(SETTINGS)?;
    if path.is_file() && record.get("settings").is_some_and(truthy) {
        let current = load_settings(&read_bytes(&path)?)?;
        let (new, report) = unmerge_settings(&current, package, &record);
        let data = (new != current).then(|| dump_json(&new));
        plan.settings = Some(SettingsItem { report, data, rec: Map::new() });
    }
    for blk in list(Some(&record), "blocks") {
        let created = blk.get("created").is_some_and(truthy);
        plan_block(&mut plan, text_of(blk, "file").unwrap_or(""), None, text_of(blk, "sha256"), created)?;
    }
    check_links(&plan)?;
    plan.look_state()?;
    Ok(plan)
}

/// `settings.json` as an object; an empty file = {}.
pub fn load_settings(raw: &[u8]) -> Res<Value> {
    if raw.iter().all(u8::is_ascii_whitespace) {
        return Ok(Value::Object(Map::new()));
    }
    let data = decode_sig(raw, SETTINGS)
        .ok()
        .and_then(|t| pyjson::loads(&t).ok())
        .ok_or_else(|| InstallError::new("error.settings_json", &[("path", SETTINGS)]))?;
    if !data.is_object() {
        return Err(InstallError::new("error.settings_object", &[("path", SETTINGS)]));
    }
    Ok(data)
}

fn plan_settings(plan: &mut Plan, adopt: bool) -> Res<()> {
    let recorded = plan.record.as_ref().and_then(|r| r.get("settings")).is_some_and(truthy);
    if plan.package.hooks.is_empty() && plan.package.allow.is_empty() && !recorded {
        return Ok(());
    }
    let path = safe_join(&plan.target, SETTINGS)?;
    plan.look(SETTINGS)?;
    let current = if path.is_file() { load_settings(&read_bytes(&path)?)? } else { Value::Object(Map::new()) };
    let (new, mut report, rec) = merge_settings(&current, &plan.package, plan.record.as_ref(), adopt)?;
    let changed = new != current;
    if !changed {
        report.retain(|(op, _)| *op == Op::KeepUser);
    }
    plan.settings = Some(SettingsItem { report, data: changed.then(|| dump_json(&new)), rec });
    Ok(())
}

/// `inner` None = remove the block. `created`: the install made the file; when removing the block leaves only blank
/// lines, the file itself goes away.
fn plan_block(plan: &mut Plan, rel: &str, inner: Option<&str>, recorded: Option<&str>, created: bool) -> Res<()> {
    let name = plan.package.name.clone();
    let path = safe_join(&plan.target, rel)?;
    plan.look(rel)?;
    let exists = path.is_file();
    if inner.is_some() && path.is_dir() {
        return Err(InstallError::new("error.block_folder", &[("path", rel)]));
    }
    let bytes = if exists { read_bytes(&path)? } else { Vec::new() };
    let mark = bom_of(&bytes);
    let text = decode_sig(&bytes, rel)?;
    let sha = inner.map(|t| content_sha(strip_eol(t).as_bytes(), None));
    let mut item = BlockItem { op: Op::Same, file: rel.to_owned(), data: None, sha, created, delete: false };
    let filled = |t: &str| put_block(&text, &name, t).map(|s| Some((mark.to_owned() + &s).into_bytes()));
    match (find_block(&text, &name)?, inner) {
        (None, None) => {}
        (None, Some(t)) => {
            item.op = Op::Add;
            item.created = !exists;
            item.data = filled(t)?;
        }
        (Some((start, _, found)), _) => {
            let cur = content_sha(found.as_bytes(), None);
            match (inner, recorded) {
                (Some(t), _) if item.sha.as_deref() == Some(&cur) => {
                    if !text.get(start..).unwrap_or("").starts_with(&begin(&name)) {
                        item.op = Op::Update; // same text under the markers before 3.1.0
                        item.data = filled(t)?;
                    }
                }
                (_, Some(r)) if r != cur => {
                    item.op = Op::KeepUser;
                    item.sha = Some(r.to_owned());
                    if let Some(t) = inner {
                        plan.pending.push((format!("{rel}.block.md"), t.as_bytes().to_vec()));
                    }
                }
                (_, None) => {
                    item.op = Op::Foreign;
                    plan.block("blocked.block_foreign", &[("name", &name), ("path", rel)]);
                }
                (None, Some(_)) => {
                    item.op = Op::Remove;
                    let rest = drop_block(&text, &name)?;
                    if created && rest.trim().is_empty() && !is_followed(&path) {
                        item.delete = true;
                    } else {
                        item.data = Some((mark.to_owned() + &rest).into_bytes());
                    }
                }
                (Some(t), Some(_)) => {
                    item.op = Op::Update;
                    item.data = filled(t)?;
                }
            }
        }
    }
    plan.blocks.push(item);
    Ok(())
}

// ---------------------------------------------------------------- apply / rollback

pub fn make_stamp(state_abs: &Path, clock: &Clock) -> Res<String> {
    let base = strftime_local(clock, "%Y%m%d-%H%M%S")?;
    let (mut stamp, mut n) = (base.clone(), 2);
    while state_abs.join(BACKUP).join(&stamp).exists() {
        stamp = format!("{base}-{n}");
        n += 1;
    }
    Ok(stamp)
}

/// Test hook of `apply_with`: called before each write with the write number; an error simulates a crash.
pub type Fault<'a> = &'a mut dyn FnMut(usize) -> Res<()>;

/// Carry out a plan. Returns the backup stamp. On any error the run is rolled back and the error returned.
pub fn apply(plan: &Plan, clock: &Clock) -> Res<String> {
    apply_with(plan, clock, None)
}

pub fn apply_with(plan: &Plan, clock: &Clock, mut fault: Option<Fault<'_>>) -> Res<String> {
    if !plan.blocked.is_empty() {
        return Err(InstallError::new("error.stopped", &[("count", &plan.blocked.len().to_string())]));
    }
    check_unchanged(plan)?;
    let (target, package) = (plan.target.as_path(), &plan.package);
    let state_rel = &package.state_dir;
    let state_abs = safe_join(target, state_rel)?;
    let stamp = make_stamp(&state_abs, clock)?;
    let backup_abs = state_abs.join(BACKUP).join(&stamp);

    let mut writes: Vec<(String, Option<Vec<u8>>, String)> = Vec::new(); // rel, data (None = delete), action
    for f in &plan.files {
        match (f.op, &f.src) {
            (Op::Add | Op::Update | Op::Adopt, Some(src)) => {
                writes.push((f.dest.clone(), Some(src.read()?), f.op.name().into()));
            }
            (Op::Remove, _) => writes.push((f.dest.clone(), None, f.op.name().into())),
            _ => {}
        }
    }
    if let Some(data) = plan.settings.as_ref().and_then(|s| s.data.clone()) {
        writes.push((SETTINGS.into(), Some(data), "settings".into()));
    }
    for b in plan.blocks.iter().filter(|b| b.data.is_some() || b.delete) {
        writes.push((b.file.clone(), b.data.clone(), format!("block-{}", b.op.name())));
    }
    for (dest, data) in &plan.pending {
        writes.push((format!("{state_rel}/{PENDING}/{dest}"), Some(data.clone()), "pending".into()));
    }
    let record = if plan.uninstall { None } else { Some(dump_json(&build_record(plan, &stamp, clock)?)) };
    writes.push((format!("{state_rel}/{RECORD}"), record, "record".into()));

    let mut entries = Vec::new();
    std::fs::create_dir_all(backup_abs.join("files"))?;
    for (rel, data, action) in &writes {
        let path = safe_join(target, rel)?;
        let (mut before, mut link) = (Value::Null, None);
        if path.is_file() {
            let bytes = read_bytes(&path)?;
            let copy = rel.split('/').fold(backup_abs.join("files"), |p, part| p.join(part));
            if let Some(folder) = copy.parent() {
                std::fs::create_dir_all(folder)?;
            }
            create_like(&copy, &bytes, &path)?;
            let sha = sha256_hex(&bytes);
            if sha256_file(&copy)? != sha {
                return Err(InstallError::new("error.backup_differs", &[("path", rel)]));
            }
            before = Value::from(sha);
            link = link_of(&path);
        }
        let after = data.as_ref().map_or(Value::Null, |d| Value::from(sha256_hex(d)));
        let mut entry = object([
            ("path", Value::from(rel.clone())),
            ("before", before),
            ("after", after),
            ("action", Value::from(action.clone())),
        ]);
        if let (Some(e), Some(to)) = (entry.as_object_mut(), link) {
            e.insert("link".into(), Value::from(to.to_string_lossy().into_owned()));
        }
        entries.push(entry);
    }
    let manifest = object([
        ("schema", Value::from(SCHEMA)),
        ("package", Value::from(package.name.clone())),
        ("version", Value::from(package.version.clone())),
        ("created_at", Value::from(strftime_local(clock, "%Y-%m-%dT%H:%M:%S")?)),
        ("uninstall", Value::Bool(plan.uninstall)),
        ("entries", Value::Array(entries)),
    ]);
    write_bytes(&backup_abs.join(BACKUP_MANIFEST), &dump_json(&manifest))?;

    let mut run = || -> Res<()> {
        for (n, (rel, data, _)) in writes.iter().enumerate() {
            if let Some(f) = fault.as_mut() {
                f(n + 1)?;
            }
            let path = safe_join(target, rel)?;
            match data {
                Some(d) => replace_file(&path, Some(d), None, &backup_abs)?,
                None if path.is_file() => {
                    replace_file(&path, None, None, &backup_abs)?;
                    prune_dirs(target, rel);
                }
                None => {}
            }
        }
        set_modes(target)
    };
    if let Err(e) = run() {
        rollback(target, package, &stamp)?;
        return Err(InstallError::new("error.write_failed", &[("stamp", &stamp)]).with("error", e));
    }
    Ok(stamp)
}

fn object<const N: usize>(rows: [(&str, Value); N]) -> Value {
    Value::Object(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Linux: run bit of the copied binaries of a `bin/` folder; no unpack or copy step is trusted with it
///.
#[cfg(unix)]
pub fn set_run_bits(bin: &Path) -> Res<()> {
    use std::os::unix::fs::PermissionsExt;
    for path in [bin.join("q"), bin.join("linux-x64").join("q"), bin.join("linux-arm64").join("q")] {
        if path.is_file() {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn set_run_bits(_bin: &Path) -> Res<()> {
    Ok(())
}

fn set_modes(target: &Path) -> Res<()> {
    set_run_bits(&safe_join(target, ".claude/qkit/bin")?)
}

/// An error (nothing written) when a path the dry run looked at is no longer as it saw it.
fn check_unchanged(plan: &Plan) -> Res<()> {
    for (rel, sha) in &plan.disk {
        if disk_sha(&plan.target, rel)? != *sha {
            return Err(InstallError::new("error.changed_since_dry_run", &[("path", rel)]));
        }
    }
    Ok(())
}

/// Remove the folders above `rel` that are empty now.
pub fn prune_dirs(target: &Path, rel: &str) {
    let mut parts: Vec<&str> = rel.split('/').collect();
    parts.pop();
    while !parts.is_empty() {
        // remove_dir refuses a folder that is not empty
        let gone = safe_join(target, &parts.join("/")).is_ok_and(|p| std::fs::remove_dir(p).is_ok());
        if !gone {
            return;
        }
        parts.pop();
    }
}

fn build_record(plan: &Plan, stamp: &str, clock: &Clock) -> Res<Value> {
    let old = plan.record.as_ref();
    let known = record_files(old);
    let mut files: Vec<(String, Value)> = Vec::new();
    for f in &plan.files {
        let sha = match f.op {
            Op::Add | Op::Update | Op::Adopt | Op::Same => f.new.clone(),
            Op::KeepUser | Op::KeepOrphan => known.get(&f.dest).cloned(),
            Op::Remove | Op::Foreign => continue,
        };
        let mut e = Map::new();
        e.insert("dest".into(), Value::from(f.dest.clone()));
        e.insert("sha256".into(), sha.map_or(Value::Null, Value::from));
        if f.user {
            e.insert("user".into(), Value::Bool(true));
        }
        files.push((f.dest.clone(), Value::Object(e)));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let settings = plan.settings.as_ref().map_or(Value::Null, |s| {
        let mut rec = s.rec.clone();
        if let Some(entries) = rec.get_mut("entries").and_then(Value::as_object_mut) {
            for (k, v) in entries_of(settings_of(old)) {
                if s.report.iter().any(|(op, key)| *op == Op::KeepUser && *key == k) {
                    entries.insert(k, v);
                }
            }
        }
        Value::Object(rec)
    });
    let mut blocks = Vec::new();
    for b in plan.blocks.iter().filter(|b| b.op != Op::Remove) {
        let Some(sha) = &b.sha else { continue };
        let mut e = Map::new();
        e.insert("file".into(), Value::from(b.file.clone()));
        e.insert("sha256".into(), Value::from(sha.clone()));
        if b.created {
            e.insert("created".into(), Value::Bool(true));
        }
        blocks.push(Value::Object(e));
    }
    let mut history: Vec<Value> = list(old, "history").to_vec();
    history.push(Value::from(stamp));
    let from = history.len().saturating_sub(20);
    Ok(object([
        ("schema", Value::from(SCHEMA)),
        ("package", Value::from(plan.package.name.clone())),
        ("version", Value::from(plan.package.version.clone())),
        ("installed_at", Value::from(strftime_local(clock, "%Y-%m-%dT%H:%M:%S")?)),
        ("files", Value::Array(files.into_iter().map(|(_, v)| v).collect())),
        ("settings", settings),
        ("blocks", Value::Array(blocks)),
        ("history", Value::Array(history.split_off(from))),
    ]))
}

/// One entry of a backup manifest.
struct Entry {
    rel: String,
    before: Option<String>,
    after: Option<String>,
}

/// What a rollback did: ("saved" | "removed" | "kept" | "block" | "restored", path).
pub type Done = Vec<(&'static str, String)>;

/// A file with a text block that the user changed after the run: only the block is undone.
struct BlockUndo {
    data: Vec<u8>,
    /// Nothing but blank lines is left of a file that the run made.
    delete: bool,
    /// The user changed the text inside the block too.
    edited: bool,
}

/// Block file → SHA-256 of the block text, from the record on disk and from the one the run replaced.
fn known_blocks(target: &Path, state_dir: &str, backup: &Path) -> Vec<(String, String)> {
    let saved = std::fs::read(backup.join("files").join(state_dir).join(RECORD)).ok();
    let saved = saved.and_then(|b| pyjson::loads(&decode_sig(&b, RECORD).ok()?).ok());
    let disk = read_record(target, state_dir).ok().flatten();
    let mut out = Vec::new();
    for record in [disk.as_ref(), saved.as_ref().and_then(Value::as_object)] {
        for b in list(record, "blocks") {
            if let (Some(file), Some(sha)) = (text_of(b, "file"), text_of(b, "sha256")) {
                out.push((file.to_owned(), sha.to_owned()));
            }
        }
    }
    out
}

/// None: no such file, or a text whose block cannot be found safely: the whole file is undone as before.
fn undo_block(path: &Path, e: &Entry, name: &str, known: &[(String, String)], backup: &Path) -> Option<BlockUndo> {
    if !path.is_file() || !known.iter().any(|(file, _)| *file == e.rel) {
        return None;
    }
    let bytes = read_bytes(path).ok()?;
    let sha = Some(sha256_hex(&bytes));
    if sha == e.before || sha == e.after {
        return None;
    }
    let text = decode_sig(&bytes, &e.rel).ok()?;
    let old = match &e.before {
        Some(sha) => {
            let copy = std::fs::read(e.rel.split('/').fold(backup.join("files"), |p, part| p.join(part))).ok()?;
            decode_sig(&copy, &e.rel).ok().filter(|_| sha256_hex(&copy) == *sha)?
        }
        None => String::new(),
    };
    let before = find_block(&old, name).ok()?;
    let edited = find_block(&text, name).ok()?.is_some_and(|(_, _, inner)| {
        let sha = content_sha(inner.as_bytes(), None);
        !known.iter().any(|(file, s)| *file == e.rel && *s == sha)
    });
    let new = match &before {
        None => drop_block(&text, name).ok()?,
        Some((start, end, inner)) => {
            let put = put_block(&text, name, inner).ok()?;
            let (s, t, _) = find_block(&put, name).ok()??;
            format!("{}{}{}", put.get(..s)?, old.get(*start..*end)?, put.get(t..)?)
        }
    };
    let delete = e.before.is_none() && new.trim().is_empty() && !is_followed(path);
    let mark = bom_of(&bytes);
    Some(BlockUndo { data: format!("{mark}{new}").into_bytes(), delete, edited })
}

/// Copy every file the rollback would overwrite although it holds neither the old nor the installed bytes to
/// `<backup>/changed-after/`, before the first write. A copy kept by an earlier rollback is never replaced. Where only
/// a block is undone, a copy is needed only when the user changed the text inside it.
fn keep_changed(
    target: &Path,
    package: &Package,
    stamp: &str,
    entries: &[Entry],
    blocks: &BTreeMap<String, BlockUndo>,
) -> Res<Done> {
    let mut saved = Vec::new();
    for e in entries {
        let path = safe_join(target, &e.rel)?;
        let block = blocks.get(&e.rel);
        if !path.is_file() || (e.before.is_none() && block.is_none()) || block.is_some_and(|b| !b.edited) {
            continue;
        }
        let keep = || -> Res<Option<String>> {
            let data = read_bytes(&path)?;
            let sha = sha256_hex(&data);
            if Some(&sha) == e.before.as_ref() || Some(&sha) == e.after.as_ref() {
                return Ok(None);
            }
            let mut number = 1;
            loop {
                let folder = if number > 1 { format!("{CHANGED_AFTER}-{number}") } else { CHANGED_AFTER.to_owned() };
                let copy_rel = format!("{}/{BACKUP}/{stamp}/{folder}/{}", package.state_dir, e.rel);
                let copy = safe_join(target, &copy_rel)?;
                let new = copy.symlink_metadata().is_err();
                if new {
                    write_bytes(&copy, &data)?;
                }
                if copy.is_file() && read_bytes(&copy)? == data {
                    return Ok(Some(copy_rel));
                }
                if new {
                    return Err(InstallError::raw(format!("copy differs: {copy_rel}")));
                }
                number += 1;
            }
        };
        match keep() {
            Ok(None) => {}
            Ok(Some(copy_rel)) => saved.push(("saved", format!("{} -> {copy_rel}", e.rel))),
            Err(err) => {
                let f = [("path", e.rel.as_str()), ("stamp", stamp)];
                return Err(InstallError::new("error.keep_failed", &f).with("error", err));
            }
        }
    }
    Ok(saved)
}

/// `^\d{8}-\d{6}(-\d+)?$`
pub fn is_stamp(s: &str) -> bool {
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = s.split('-').collect();
    match parts.as_slice() {
        [d, t] => d.len() == 8 && t.len() == 6 && digits(d) && digits(t),
        [d, t, n] => d.len() == 8 && t.len() == 6 && digits(d) && digits(t) && digits(n),
        _ => false,
    }
}

/// Undo one apply (see `describe_rollback` for the operations). A shared file that another package's record lists
/// stays: with "kept" when this run created it or when it is as that package installed it.
pub fn rollback(target: &Path, package: &Package, stamp: &str) -> Res<Done> {
    let backup_abs = safe_join(target, &package.state_dir)?.join(BACKUP).join(stamp);
    let manifest_path = backup_abs.join(BACKUP_MANIFEST);
    if !is_stamp(stamp) || !manifest_path.is_file() {
        return Err(InstallError::new("error.no_backup", &[("stamp", stamp)]));
    }
    let manifest = pyjson::loads(&decode_sig(&read_bytes(&manifest_path)?, BACKUP_MANIFEST)?)?;
    let sha = |e: &Value, k: &str| text_of(e, k).map(str::to_owned);
    let entries: Vec<Entry> = list(manifest.as_object(), "entries")
        .iter()
        .filter_map(|e| Some(Entry { rel: sha(e, "path")?, before: sha(e, "before"), after: sha(e, "after") }))
        .collect();
    let others = others_shared(target, &package.state_dir);
    for e in list(manifest.as_object(), "entries") {
        if let (Some(rel), Some(to)) = (text_of(e, "path"), text_of(e, "link")) {
            restore_link(target, rel, to)?;
        }
    }
    for e in entries.iter().filter(|e| e.before.is_some()) {
        check_link(target, &e.rel)?;
    }
    let known = known_blocks(target, &package.state_dir, &backup_abs);
    let mut blocks = BTreeMap::new();
    for e in &entries {
        if let Some(b) = undo_block(&safe_join(target, &e.rel)?, e, &package.name, &known, &backup_abs) {
            blocks.insert(e.rel.clone(), b);
        }
    }
    let mut done = keep_changed(target, package, stamp, &entries, &blocks)?;
    for e in entries.iter().rev() {
        let rel = e.rel.as_str();
        let path = safe_join(target, rel)?;
        if let Some(b) = blocks.get(rel) {
            replace_file(&path, (!b.delete).then_some(b.data.as_slice()), Some(&path), &backup_abs)?;
            done.push((if b.delete { "removed" } else { "block" }, rel.to_owned()));
            continue;
        }
        let there = if path.is_file() { Some(sha256_file(&path)?) } else { None };
        let Some(before) = &e.before else {
            if there.is_some() {
                if there == e.after && !others.contains_key(rel) {
                    replace_file(&path, None, None, &backup_abs)?;
                    prune_dirs(target, rel);
                    done.push(("removed", rel.to_owned()));
                } else {
                    done.push(("kept", rel.to_owned()));
                }
            }
            continue;
        };
        if let (Some(cur), Some(l)) = (&there, others.get(rel))
            && cur != before
            && l.contains(cur)
        {
            done.push(("kept", rel.to_owned()));
            continue;
        }
        let copy = rel.split('/').fold(backup_abs.join("files"), |p, part| p.join(part));
        let data = read_bytes(&copy)?;
        if sha256_hex(&data) != *before {
            return Err(InstallError::new("error.backup_damaged", &[("path", rel)]));
        }
        if there.as_ref() != Some(before) {
            replace_file(&path, Some(&data), Some(&copy), &backup_abs)?;
        }
        if sha256_file(&path)? != *before {
            return Err(InstallError::new("error.restore_failed", &[("path", rel)]));
        }
        done.push(("restored", rel.to_owned()));
    }
    set_modes(target)?;
    Ok(done)
}

/// Stamps of the backups, oldest first.
pub fn list_backups(target: &Path, state_dir: &str) -> Res<Vec<String>> {
    let folder = safe_join(target, state_dir)?.join(BACKUP);
    let Ok(rd) = std::fs::read_dir(&folder) else { return Ok(Vec::new()) };
    let mut names: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().join(BACKUP_MANIFEST).is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}

// ---------------------------------------------------------------- report

/// Report lines of a plan in the user's language.
pub fn describe(plan: &Plan, strings: &Strings) -> Vec<String> {
    let mut lines: Vec<String> = plan
        .lines()
        .iter()
        .map(|(op, key, fields)| format!("  {}: {}", strings.t(&format!("op.{op}"), &[]), strings.t(key, &refs(fields))))
        .collect();
    if lines.is_empty() && plan.pending.is_empty() {
        return vec![strings.t("plan.nothing", &[])];
    }
    if !plan.pending.is_empty() {
        let folder = format!("{}/{PENDING}/", plan.package.state_dir);
        lines.push(strings.t("plan.pending", &[("count", &plan.pending.len().to_string()), ("folder", &folder)]));
    }
    lines
}

/// Report lines of `rollback` in the user's language.
pub fn describe_rollback(done: &Done, strings: &Strings) -> Vec<String> {
    done.iter().map(|(op, path)| format!("  {}: {path}", strings.t(&format!("undo.{op}"), &[]))).collect()
}
