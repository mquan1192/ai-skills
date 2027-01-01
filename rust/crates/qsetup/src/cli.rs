//! Port of tools/install/qkit_setup.py @720f6eb6561b: install or upgrade Q Kit in one project folder.
//!
//! ```text
//! q setup plan     --target <project> [--from …] [--way plugin|folder] [--env local|cloud] [--enable …]
//! q setup apply    --target <project> (same options) [--expect <plan digest>]
//! q setup rollback --target <project> [--backup <stamp>] [--apply]
//! q setup backups  --target <project>
//! q setup config   --target <project> [--apply]
//! ```
//!
//! Dry run first; every path that changes is copied to `<project>/.qkit-backup/<stamp>/before/`; `rollback` puts it
//! back byte for byte and moves what the run created into the backup, nothing is deleted. A failure inside `apply`
//! rolls back by itself. Exit: 0 done · 1 refused · 2 bad arguments · 3 the disk or the arguments changed after
//! `plan`, or during `apply` · 5 the rollback does not match. Messages are Vietnamese without diacritics, as before.
//!
//! 4.0.0 (Rust): there is one router, so `--router` takes only `auto`; the package installers run in this process;
//! `plan` also lists the lines of the user's files that still call an old Python script, and its notes
//! (`plan_notes`) come from the string tables.

use crate::core::plug;
use crate::core::{self, InstallError};
use crate::env::Machine;
use crate::flow;
use crate::guide;
use qlib::args::{Args, Opt, Spec};
use qlib::err::{QErr, finish};
use qlib::hash::sha256_hex;
use qlib::i18n::Strings;
use qlib::pyjson::{self, Map, Value, truthy};
use qlib::time::{Clock, strftime_local};
use qlib::{fs as qfs, obj, out};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const TOOL: &str = "qkit_setup";
const MARKET: &str = "qkit";
const OLD_MARKET: &str = "ai-skills";
const CORE: &str = "q-core";
const MARKET_REL: &str = ".claude/qkit";
const PREV_REL: &str = ".claude/ai-skills";
const STATE_NAME: &str = "qkit-install.json";
const BACKUP_REL: &str = ".qkit-backup";
const SETTINGS: &str = core::SETTINGS;
const CONFIG: &str = flow::CONFIG;
const OLD2: [&str; 6] = ["2.1.0", "2.2.0", "2.2.1", "2.3.0", "2.3.1", "2.4.0"];
/// Installs by script since 3.0.1: version, folder of that version, SHA-256 list of its files (from 4.0.0 on with the
/// programs in `q-core/bin/`). Every Release adds the version before it.
const PREV3: [(&str, &str, &str); 5] = [
    ("3.0.1", ".claude/ai-skills/v3.0.1", include_str!("data/sha-3.0.1.txt")),
    ("3.1.0", ".claude/qkit/v3.1.0", include_str!("data/sha-3.1.0.txt")),
    ("4.0.0", ".claude/qkit/v4.0.0", include_str!("data/sha-4.0.0.txt")),
    ("4.1.0", ".claude/qkit/v4.1.0", include_str!("data/sha-4.1.0.txt")),
    ("4.2.0", ".claude/qkit/v4.2.0", include_str!("data/sha-4.2.0.txt")),
];
/// Marks that the start program (`boot/q-boot.*`) writes next to the program: no edit of the user.
const BOOT_MARKS: [&str; 2] = ["q-core/bin/.q-boot.checked", "q-core/bin/.q-boot.failed"];
const RENAME_SINCE: &str = "3.0.0";
const RENAMES: [(&str, &str); 2] =
    [(".claude/ai-skills.auto.json", ".claude/qkit.auto.json"), (".ai-skills.json", ".qkit.json")];
const L4_SKILLS: [&str; 2] = ["q-design:extract", "q-design:liquid-glass"];
const ROUTER_EVENTS: [&str; 4] = ["SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure"];
const ROUTER_CALL: &str = "hook --plugin q-core";
const SKIP_DIRS: [&str; 2] = ["__pycache__", ".pytest_cache"];
const FOLDER_STATES: [(&str, &str); 4] =
    [(".qkb", "q-kb"), (".workflow", "q-flow"), (".design", "q-design"), (".writing-style", "q-write")];
const FOLDER_INSTALLERS: [&str; 3] = ["q-kb", "q-flow", "q-design"];
/// Plugin way over a folder record of these: their installer runs again.
const REFRESH_INSTALLERS: [&str; 2] = ["q-kb", "q-flow"];
/// Version 1 records.
const OLD_TRACES: [&str; 2] = [".qkb/install/installed.json", ".webdesign/install-record.json"];
const REFUSED: i32 = 1;
const CHANGED: i32 = qlib::exit::SETUP_CHANGED;
const MISMATCH: i32 = qlib::exit::SETUP_ROLLBACK_MISMATCH;
/// Lines that still call a Python script: this many are shown per run, the rest is only counted.
const MAX_CALLS: usize = 200;
/// Folders read for lines that still call an old Python script, next to the top-level Markdown files.
const SCAN_TOPS: [&str; 4] = [".claude", ".github/workflows", "scripts", "tools"];

/// Refusal or failure: exit code and one message line. `soft` = an unexpected error (disk, JSON), not a decision.
#[derive(Debug)]
pub struct Stop {
    code: i32,
    msg: String,
    soft: bool,
}

type Out<T> = Result<T, Stop>;

fn stop<T>(code: i32, msg: impl Into<String>) -> Out<T> {
    Err(Stop { code, msg: msg.into(), soft: false })
}

impl From<InstallError> for Stop {
    fn from(e: InstallError) -> Self {
        Stop { code: REFUSED, msg: e.english(), soft: true }
    }
}
impl From<QErr> for Stop {
    fn from(e: QErr) -> Self {
        Stop { code: REFUSED, msg: e.msg, soft: true }
    }
}
impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Self {
        Stop { code: REFUSED, msg: e.to_string(), soft: true }
    }
}

// ---------------------------------------------------------------- small helpers

fn rel_join(root: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(root.to_path_buf(), |p, part| p.join(part))
}

fn show(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn norm(p: &Path) -> String {
    qfs::normcase(&show(&qfs::abspath(p)))
}

fn same_path(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

fn is_under(path: &Path, root: &Path) -> bool {
    let (p, r) = (norm(path), norm(root));
    let sep = std::path::MAIN_SEPARATOR;
    p != r && p.starts_with(&format!("{}{sep}", r.trim_end_matches(sep)))
}

fn read_json(path: &Path) -> Out<Value> {
    Ok(pyjson::load_file_sig(path)?)
}

fn write_text(path: &Path, text: &str) -> Out<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(std::fs::write(path, text)?)
}

fn at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(v, |n, k| n.get(k))
}

fn text_at<'a>(v: &'a Value, path: &[&str]) -> &'a str {
    at(v, path).and_then(Value::as_str).unwrap_or("")
}

fn array_at<'a>(v: &'a Value, path: &[&str]) -> &'a [Value] {
    at(v, path).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn words(v: &[String]) -> Value {
    Value::Array(v.iter().map(|s| Value::from(s.clone())).collect())
}

fn has(list: &[String], s: &str) -> bool {
    list.iter().any(|x| x == s)
}

/// ", ".join(list) or "-".
fn joined(list: &[String]) -> String {
    if list.is_empty() { "-".to_owned() } else { list.join(", ") }
}

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn is_version(v: &str) -> bool {
    let p: Vec<&str> = v.split('.').collect();
    p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
}

fn head(s: &str, n: usize) -> &str {
    qlib::text::slice(s, 0, Some(n as isize))
}

fn now(fmt: &str) -> Out<String> {
    Ok(strftime_local(&Clock::system(), fmt)?)
}

/// Relative paths ("/") of every file under `root` without caches; and the empty folders.
fn walk_files(root: &Path) -> (Vec<String>, Vec<String>) {
    let (mut files, mut empty) = (Vec::new(), Vec::new());
    qfs::walk(root, &mut |w| {
        w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
        w.dirs.sort();
        let rel = w.dir.strip_prefix(root).map(qfs::as_posix).unwrap_or_default();
        if w.dirs.is_empty() && w.files.is_empty() && !rel.is_empty() {
            empty.push(rel.clone());
        }
        files.extend(w.files.iter().map(|n| if rel.is_empty() { n.clone() } else { format!("{rel}/{n}") }));
    });
    files.sort();
    (files, empty)
}

/// Manifest of a group of paths: `<sha256>  <rel>` per file, `D  <rel>` empty folder, `-  <rel>` missing; sorted.
/// Returns (SHA-256 of the text, text).
fn manifest(root: &Path, rels: &[String]) -> Out<(String, String)> {
    manifest_but(root, rels, None)
}

/// `manifest`; `guide` = the file behind `CLAUDE.md` when the run writes a block into it. Another name of that file
/// (`AGENTS.md -> CLAUDE.md`, `.claude/CLAUDE.md`) gets the line `L  <rel>` instead of its bytes.
fn manifest_but(root: &Path, rels: &[String], guide: Option<&Path>) -> Out<(String, String)> {
    let other_name = |p: &Path| guide.is_some_and(|g| (p.file_name() == g.file_name() || qfs::is_link(p)) && leads_to(p, root, g));
    let mut lines = Vec::new();
    for rel in rels {
        let full = rel_join(root, rel);
        if other_name(&full) {
            lines.push(format!("L  {rel}\n"));
        } else if full.is_file() {
            lines.push(format!("{}  {rel}\n", core::sha256_file(&full)?));
        } else if full.is_dir() {
            let (files, empty) = walk_files(&full);
            if files.is_empty() && empty.is_empty() {
                lines.push(format!("D  {rel}\n"));
            }
            lines.extend(empty.iter().map(|e| format!("D  {rel}/{e}\n")));
            for f in files {
                let path = rel_join(&full, &f);
                let mark = if other_name(&path) { "L".to_owned() } else { core::sha256_file(&path)? };
                lines.push(format!("{mark}  {rel}/{f}\n"));
            }
        } else {
            lines.push(format!("-  {rel}\n"));
        }
    }
    lines.sort();
    let text = lines.concat();
    Ok((sha256_hex(text.as_bytes()), text))
}

/// The file that a write to `path` changes, also when it is still to be made.
fn end_of(path: &Path) -> PathBuf {
    links(path).pop().unwrap_or_default()
}

/// `path` and what each symbolic link on the way leads to; every folder is the real one.
fn links(path: &Path) -> Vec<PathBuf> {
    let real = |p: &Path| p.parent().map(qfs::realpath).unwrap_or_default().join(p.file_name().unwrap_or_default());
    let mut all = vec![real(path)];
    while let Some(to) = all.last().filter(|_| all.len() < 40).and_then(|p| Some(p.parent()?.join(std::fs::read_link(p).ok()?))) {
        all.push(real(&to));
    }
    all
}

/// Is `path` another name of `guide` or a link to the `CLAUDE.md` of the project?
fn leads_to(path: &Path, root: &Path, guide: &Path) -> bool {
    let all = links(path);
    all.last().is_some_and(|p| same_path(p, guide)) || all.contains(&qfs::realpath(root).join("CLAUDE.md"))
}

/// Manifest digest of one folder.
fn folder_digest(dir: &Path) -> Out<String> {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(manifest(dir.parent().unwrap_or(dir), &[name])?.0)
}

/// Copy a folder without caches and without the sub-folders in `exclude`; every file is checked by SHA-256.
fn copy_tree(src: &Path, dst: &Path, exclude: &[String]) -> Out<usize> {
    let (files, empty) = walk_files(src);
    std::fs::create_dir_all(dst)?;
    for e in empty {
        std::fs::create_dir_all(rel_join(dst, &e))?;
    }
    let mut n = 0;
    for f in files.iter().filter(|f| !exclude.iter().any(|x| *f == x || f.starts_with(&format!("{x}/")))) {
        let (s, d) = (rel_join(src, f), rel_join(dst, f));
        copy_any(&s, &d)?;
        if core::sha256_file(&s)? != core::sha256_file(&d)? {
            return stop(CHANGED, format!("chep {f}: file khac nguon"));
        }
        n += 1;
    }
    Ok(n)
}

fn copy_any(src: &Path, dst: &Path) -> Out<()> {
    if src.is_dir() {
        return Ok(qfs::copy_tree(src, dst, false)?);
    }
    if let Some(folder) = dst.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::copy(src, dst)?;
    Ok(())
}

/// Rename; a folder that cannot be renamed as a whole (Windows: this very `q.exe` runs inside it) moves entry by
/// entry, which Windows allows for a running program too.
fn move_path(src: &Path, dst: &Path) -> Out<()> {
    let Err(e) = std::fs::rename(src, dst) else { return Ok(()) };
    if !src.is_dir() || qfs::is_link(src) {
        return Err(e.into());
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)?.flatten() {
        move_path(&entry.path(), &dst.join(entry.file_name()))?;
    }
    Ok(std::fs::remove_dir(src)?)
}

/// `dst`; when it exists, with -1, -2 …
fn free_path(dst: &Path) -> PathBuf {
    let free = |i: usize| if i == 0 { dst.to_path_buf() } else { PathBuf::from(format!("{}-{i}", show(dst))) };
    (0..).map(free).find(|p| !p.exists()).unwrap_or_else(|| dst.to_path_buf())
}

/// Move `src` to `free_path(dst)`. Returns the destination used.
fn move_into(src: &Path, dst: &Path) -> Out<PathBuf> {
    let to = free_path(dst);
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    move_path(src, &to)?;
    Ok(to)
}

fn last_line(text: &str) -> &str {
    text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("")
}

/// The names in a folder, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    l.sort();
    l
}

/// Run a package installer in this process: (exit code, stderr then stdout).
fn installer(plugin: &str, args: &[String]) -> (i32, String) {
    let entry = match plugin {
        "q-kb" => crate::kb::main,
        "q-flow" => flow::main,
        "q-design" => crate::design::main,
        guide::NAME => guide::main,
        _ => return (2, format!("{plugin}: khong co bo cai chep thu muc")),
    };
    let (o, e, code) = out::capture(|| finish(entry(args)));
    (code, e + &o)
}

/// "kb" of "q-kb": the word after `q setup plugin`.
fn word(plugin: &str) -> &str {
    plugin.strip_prefix("q-").unwrap_or(plugin)
}

// ---------------------------------------------------------------- reading the project

/// (settings, raw bytes); (None, empty) when there is no file.
fn load_settings(target: &Path) -> Out<(Option<Value>, Vec<u8>)> {
    let path = rel_join(target, SETTINGS);
    if !path.is_file() {
        return Ok((None, Vec::new()));
    }
    let raw = std::fs::read(&path)?;
    if raw.starts_with(b"\xef\xbb\xbf") {
        return stop(REFUSED, "settings.json co BOM; khong xu ly");
    }
    match pyjson::loads_bytes(&raw) {
        Ok(v) if v.is_object() => Ok((Some(v), raw)),
        Ok(_) => stop(REFUSED, "settings.json khong phai mot doi tuong JSON"),
        Err(e) => stop(REFUSED, format!("settings.json khong phai JSON hop le ({}); sua roi chay lai", e.msg)),
    }
}

/// Folder of a marketplace in settings.json: None when absent, "" when it is not a folder.
fn market_path(settings: Option<&Value>, name: &str) -> Option<String> {
    let m = settings?.get("extraKnownMarketplaces")?.get(name)?;
    Some(text_at(m, &["source", "path"]).to_owned())
}

/// Plugins of a marketplace that are on, and the others.
fn on_plugins(settings: Option<&Value>, market: &str) -> (Vec<String>, Vec<String>) {
    let (mut on, mut off) = (Vec::new(), Vec::new());
    let keys = settings.and_then(|s| s.get("enabledPlugins")).and_then(Value::as_object);
    for (k, v) in keys.into_iter().flatten() {
        if let Some(name) = k.strip_suffix(&format!("@{market}")) {
            if *v == Value::Bool(true) { &mut on } else { &mut off }.push(name.to_owned());
        }
    }
    (on, off)
}

/// One folder install of the project.
struct Record {
    state: &'static str,
    plugin: &'static str,
    version: String,
    skills: Vec<String>,
    hooks: usize,
    record: Map<String, Value>,
}

fn folder_records(target: &Path) -> Out<Vec<Record>> {
    let mut out = Vec::new();
    for (state, plugin) in FOLDER_STATES {
        let path = rel_join(target, state).join(core::RECORD);
        if !path.is_file() {
            continue;
        }
        let Ok(rec) = read_json(&path) else {
            return stop(REFUSED, format!("{state}/{} khong doc duoc", core::RECORD));
        };
        let Some(record) = rec.as_object().filter(|r| r.contains_key("schema")).cloned() else {
            let msg = format!("ban ghi cai dat version 1 ({state}/{}): len 2.3.1 truoc", core::RECORD);
            return stop(REFUSED, msg);
        };
        let skill = |dest: &String| {
            let parts: Vec<&str> = dest.split('/').collect();
            (dest.starts_with(".claude/skills/") && parts.len() > 3).then(|| parts.get(..3).unwrap_or(&[]).join("/"))
        };
        let skills: BTreeSet<String> = core::record_files(Some(&record)).keys().filter_map(skill).collect();
        out.push(Record {
            state,
            plugin,
            version: text_at(&rec, &["version"]).to_owned(),
            skills: skills.into_iter().collect(),
            hooks: at(&rec, &["settings", "entries"]).and_then(Value::as_object).map_or(0, Map::len),
            record,
        });
    }
    Ok(out)
}

fn old_traces(target: &Path) -> Option<String> {
    if let Some(rel) = OLD_TRACES.iter().find(|r| rel_join(target, r).exists()) {
        return Some(format!("ban ghi cai dat version 1 ({rel})"));
    }
    let old = |n: &String| n.strip_prefix('v').is_some_and(|v| is_version(v) && !PREV3.iter().any(|(p, _, _)| *p == v));
    names(&rel_join(target, PREV_REL)).into_iter().find(old).map(|n| format!("thu muc {PREV_REL}/{n}"))
}

/// `<root>/.claude/(ai-skills|qkit)/v<ver>` → (root, ver).
fn split_install_dir(path: &Path) -> Option<(PathBuf, String)> {
    let ver = path.file_name()?.to_str()?.strip_prefix('v').filter(|v| is_version(v))?;
    let market = path.parent()?;
    let claude = market.parent()?;
    let ok = matches!(market.file_name()?.to_str()?, "ai-skills" | "qkit") && claude.file_name()? == ".claude";
    ok.then(|| Some((claude.parent()?.to_path_buf(), ver.to_owned())))?
}

fn plugin_version(folder: &Path) -> String {
    let path = folder.join(".claude-plugin").join("plugin.json");
    read_json(&path).map(|v| text_at(&v, &["version"]).to_owned()).unwrap_or_default()
}

/// True when every router event of q-core's hooks.json runs `q hook --plugin q-core`.
fn router_ok(hooks_json: &Path) -> bool {
    let Ok(data) = read_json(hooks_json) else { return false };
    ROUTER_EVENTS.iter().all(|ev| {
        array_at(&data, &["hooks", ev]).iter().flat_map(|g| array_at(g, &["hooks"])).any(|h| {
            let c = text_at(h, &["command"]);
            // the command up to 4.0.0-dev names `…/bin/<file>`; now `…/bin"` and, at SessionStart, the bootstrap
            let place = ["/bin/", "/bin\"", "/boot/q-boot.sh\""].iter().any(|p| c.contains(p));
            c.contains(ROUTER_CALL) && place && !c.contains(".py ")
        })
    })
}

// ---------------------------------------------------------------- the plan

/// The options of plan / apply / config.
#[derive(Default)]
struct Given {
    apply: bool,
    from: String,
    way: Option<String>,
    /// local unless given; the way and the plan use it.
    env: String,
    env_given: Option<String>,
    enable: Vec<String>,
    timeout_ms: u64,
    log: Option<String>,
    expect: Option<String>,
    /// `--manager-folder`, handed to the q-kb installer as it is.
    manager_folder: Option<String>,
    /// `--no-claude-md`: leave the Q Kit block of `CLAUDE.md` as it is.
    no_claude_md: bool,
}

/// An install by script of a version in `PREV3`.
struct Prev {
    dir: PathBuf,
    version: String,
    plugins: Vec<String>,
    enabled: Vec<String>,
    sums: &'static str,
    changed: Vec<String>,
    alias: Option<PathBuf>,
}

/// A 2.x marketplace.
struct Old2 {
    dir: PathBuf,
    on: Vec<String>,
    off: Vec<String>,
}

#[derive(Default)]
struct Plan {
    args: Given,
    target: PathBuf,
    source: PathBuf,
    log: Vec<String>,
    changes: Vec<String>,
    warnings: Vec<String>,
    dropped_keys: usize,
    /// Relative paths this run may change (backup + rollback).
    touched: Vec<String>,
    created_dirs: Vec<String>,
    /// Skill folders of `--way plugin` that move into the backup.
    moves: Vec<String>,
    folder_steps: Vec<String>,
    created_states: Vec<String>,
    /// Plugin way: recorded folder installs that run again, with their extra arguments.
    refresh: Vec<(String, Vec<String>)>,
    refresh_dirs: bool,
    /// Arguments of the installer that writes the Q Kit block into `CLAUDE.md`; None = nothing to write.
    guide: Option<Vec<String>>,
    settings: Option<Value>,
    settings_raw: Vec<u8>,
    settings_new: Value,
    /// Folder of the new version; None when shared with a parent project or not used.
    new_dir: Option<PathBuf>,
    market_value: String,
    config: Option<Map<String, Value>>,
    /// Lines that `.gitignore` lacks.
    gitignore_add: Vec<String>,
    // source
    /// `bin/` of q-core, as a folder install copies it.
    bin: Vec<(core::Src, String)>,
    mp_names: Vec<String>,
    optional: Vec<String>,
    version: String,
    rename_plugins: Vec<(String, String)>,
    rename_skills: Vec<(String, String)>,
    // project
    kind: String,
    current_dir: PathBuf,
    records: Vec<Record>,
    prev: Option<Prev>,
    prev_keep: String,
    shared_parent: Option<PathBuf>,
    old2: Option<Old2>,
    // choice
    way: String,
    enable: Vec<String>,
    install: Vec<String>,
    enabled: Vec<String>,
    plug_off: Vec<String>,
    skill_off: Vec<String>,
    dup: Vec<String>,
    renames: Vec<(&'static str, &'static str)>,
    untouched: Vec<String>,
    /// The file behind `CLAUDE.md`, when an installer of this run writes its block.
    guide_file: Option<PathBuf>,
    keep_digest: String,
    before_digest: String,
    before_text: String,
    src_digest: String,
    digest: String,
}

/// The repository this `q` belongs to: `<repo>/plugins/q-core/bin/…`.
fn own_source() -> Option<PathBuf> {
    let core_dir = Machine::current().root()?;
    let repo = core_dir.parent()?.parent()?;
    (repo.join("plugins").is_dir() && repo.join(".claude-plugin").join("marketplace.json").is_file())
        .then(|| repo.to_path_buf())
}

impl Plan {
    fn new(args: Given, target: &Path, source: Option<&str>) -> Out<Plan> {
        let given = source.map(|s| qfs::abspath(Path::new(s)));
        let Some(source) = given.or_else(own_source) else {
            return stop(REFUSED, "khong thay bo Q Kit canh lenh q nay; chay q cua bo da tai ve hoac them --source <thu muc>");
        };
        Ok(Plan { args, target: target.to_path_buf(), source, ..Plan::default() })
    }

    fn note(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }
    fn change(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.log.push(format!("  + {line}"));
        self.changes.push(line);
    }
    fn warn(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.log.push(format!("  CANH BAO {line}"));
        self.warnings.push(line);
    }
    fn plugin_dir(&self, name: &str) -> PathBuf {
        self.source.join("plugins").join(name)
    }
    fn fresh_or_folder(&self) -> bool {
        matches!(self.kind.as_str(), "fresh" | "folder")
    }
    /// `--env` for q-flow: only when the user gave it.
    fn env_args(&self) -> Vec<String> {
        self.args.env_given.iter().flat_map(|e| ["--env".to_owned(), e.clone()]).collect()
    }
    fn installer_args(&self, extra: &[String]) -> Vec<String> {
        let mut l = vec!["--source".to_owned(), show(&self.source), "--target".to_owned(), show(&self.target)];
        l.extend_from_slice(extra);
        l
    }
    /// Extra arguments of a folder install.
    fn folder_args(&self, plugin: &str) -> Vec<String> {
        let recorded = self.records.iter().any(|r| r.plugin == plugin);
        let mut l = if plugin == "q-flow" && !recorded { owned(&["--folder"]) } else { Vec::new() };
        if plugin == "q-flow" {
            l.extend(self.env_args());
        }
        if plugin == "q-kb" {
            l.extend(self.kb_args());
        }
        l
    }
    /// `--manager-folder` for q-kb: only when the user gave it.
    fn kb_args(&self) -> Vec<String> {
        self.args.manager_folder.iter().flat_map(|f| ["--manager-folder".to_owned(), f.clone()]).collect()
    }
}

fn read_source(plan: &mut Plan) -> Out<()> {
    let src = show(&plan.source);
    let path = plan.source.join(".claude-plugin").join("marketplace.json");
    if !path.is_file() {
        return stop(REFUSED, format!("nguon {src} khong co .claude-plugin/marketplace.json"));
    }
    let mp = read_json(&path)?;
    let name = text_at(&mp, &["name"]);
    if name != MARKET {
        return stop(REFUSED, format!("nguon khong phai Q Kit: marketplace.json ten '{name}'"));
    }
    for p in array_at(&mp, &["plugins"]) {
        let name = text_at(p, &["name"]).to_owned();
        // the tag is the form before 4.0.0
        let tagged = array_at(p, &["tags"]).iter().any(|t| t.as_str() == Some("optional"));
        if tagged || p.get("defaultEnabled") == Some(&Value::Bool(false)) {
            plan.optional.push(name.clone());
        }
        plan.mp_names.push(name);
    }
    if !has(&plan.mp_names, CORE) || has(&plan.optional, CORE) {
        let msg = format!("marketplace.json cua nguon thieu {CORE} (hoac {CORE} la goi tuy chon)");
        return stop(REFUSED, msg);
    }
    plan.version = plugin_version(&plan.plugin_dir(CORE));
    if !is_version(&plan.version) {
        return stop(REFUSED, format!("khong doc duoc ban cua plugins/{CORE}/.claude-plugin/plugin.json"));
    }
    for name in &plan.mp_names {
        let v = plugin_version(&plan.plugin_dir(name));
        if v != plan.version {
            return stop(REFUSED, format!("plugins/{name} ban '{v}', can {}", plan.version));
        }
    }
    if !router_ok(&plan.plugin_dir(CORE).join("hooks").join("hooks.json")) {
        let events = ROUTER_EVENTS.join(", ");
        return stop(REFUSED, format!("hooks.json cua q-core thieu lenh router o mot trong {events}"));
    }
    plan.bin = plug::bin_files(Some(&src)).or_else(|e| {
        stop(REFUSED, format!("plugins/{CORE}/bin cua nguon khong dung: {}", e.english()))
    })?;
    let rm = plan.source.join("shared").join("rename-map.json");
    if rm.is_file() {
        for e in array_at(&read_json(&rm)?, &["entries"]) {
            if text_at(e, &["since"]) != RENAME_SINCE {
                continue;
            }
            let pair = (text_at(e, &["old"]).to_owned(), text_at(e, &["new"]).to_owned());
            match text_at(e, &["kind"]) {
                "plugin" => plan.rename_plugins.push(pair),
                "skill" => plan.rename_skills.push(pair),
                _ => {}
            }
        }
    }
    Ok(())
}

/// (sha256, path) rows of a released version.
fn sums_rows(sums: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    sums.lines().filter_map(|l| l.split_once("  ")).filter(|(h, _)| h.len() == 64)
}

/// Files in the package folders of such an install that differ from the released version (user edits).
fn prev_changed(dir: &Path, plugins: &[String], version: &str, sums: &'static str) -> Out<Vec<String>> {
    let want: std::collections::HashMap<&str, &str> = sums_rows(sums).map(|(h, p)| (p, h)).collect();
    let mut out = Vec::new();
    for p in plugins {
        let root = dir.join(format!("{p}-v{version}"));
        for f in walk_files(&root).0 {
            if ["q.exe.ok", "q.exe.bad", "q.exe.off"].contains(&f.rsplit('/').next().unwrap_or("")) {
                continue;
            }
            let rel = format!("{p}/{f}");
            if BOOT_MARKS.contains(&rel.as_str()) {
                continue;
            }
            match want.get(rel.as_str()) {
                None => out.push(format!("them: {rel}")),
                Some(h) if **h != core::sha256_file(&rel_join(&root, &f))? => out.push(format!("sua: {rel}")),
                _ => {}
            }
        }
    }
    Ok(out)
}

/// Fill `plan.kind` and what the kind needs.
fn detect(plan: &mut Plan) -> Out<()> {
    let t = plan.target.clone();
    let (settings, raw) = load_settings(&t)?;
    plan.settings_raw = raw;
    plan.records = folder_records(&t)?;
    let s = settings.as_ref();
    let qk = market_path(s, MARKET);
    let old = market_path(s, OLD_MARKET);
    let (old_on, old_off) = on_plugins(s, OLD_MARKET);
    let (qk_on, qk_off) = on_plugins(s, MARKET);
    plan.settings = settings;
    let full = |p: &str| PathBuf::from(qfs::normpath(&show(&t.join(p))));
    if let Some(qk) = qk {
        return detect_3x(plan, &qk, old.as_deref(), qk_on, &full);
    }
    if let Some(old) = old {
        return detect_2x(plan, &old, &old_on, &old_off, &full);
    }
    if let Some(k) = old_on.iter().chain(&old_off).chain(&qk_on).chain(&qk_off).next() {
        return stop(
            REFUSED,
            format!(
                "settings.json co khoa goi ({k}) nhung khong co marketplace tro thu muc: cai bang claude plugin -> \
                 chay install-cli.ps1, roi 'q setup config'"
            ),
        );
    }
    if let Some(trace) = old_traces(&t) {
        return stop(REFUSED, format!("co ban cu hon hoac cai do: {trace}. Ban 1, 2.0.x, 3.0.0: len 2.3.1 truoc"));
    }
    plan.kind = if plan.records.is_empty() { "fresh" } else { "folder" }.to_owned();
    Ok(())
}

fn detect_3x(
    plan: &mut Plan,
    qk: &str,
    old: Option<&str>,
    qk_on: Vec<String>,
    full: &dyn Fn(&str) -> PathBuf,
) -> Out<()> {
    let known: Vec<&str> = PREV3.iter().map(|p| p.0).collect();
    let dir = full(qk);
    let place = if qk.is_empty() { None } else { split_install_dir(&dir) };
    let state = dir.join(STATE_NAME);
    let installed = !qk.is_empty() && state.is_file();
    if installed && place.as_ref().is_some_and(|(_, v)| *v == plan.version) {
        plan.kind = "current".to_owned();
        plan.current_dir = dir;
        return Ok(());
    }
    let Some((root, ver)) = place.filter(|_| installed) else {
        if plan.args.way.as_deref() == Some("folder") || plan.args.env == "cloud" {
            plan.kind = if plan.records.is_empty() { "fresh" } else { "folder" }.to_owned();
            return Ok(());
        }
        return stop(
            REFUSED,
            format!(
                "marketplace '{MARKET}' ({qk}) khong phai ban do bo cai script cai; cai bang claude plugin: chay \
                 install-cli.ps1, roi 'q setup config'"
            ),
        );
    };
    let Ok(st) = read_json(&state) else {
        return stop(REFUSED, format!("{} khong phai JSON hop le", show(&state)));
    };
    let psv = text_at(&st, &["version"]).to_owned();
    let Some((_, rel_dir, sums)) = PREV3.iter().find(|(v, _, _)| *v == psv && psv == ver).copied() else {
        return stop(
            REFUSED,
            format!(
                "marketplace '{MARKET}' ban '{psv}' tai {qk}; nhan {}. Ban 1, 2.0.x, 3.0.0: len 2.3.1 truoc",
                known.join(", ")
            ),
        );
    };
    if !same_path(&root, &plan.target) {
        if !is_under(&plan.target, &root) {
            return stop(REFUSED, format!("thu muc goi {} khong thuoc du an nay hay du an cha", show(&dir)));
        }
        plan.shared_parent = Some(root.clone());
    }
    if !same_path(&dir, &rel_join(&root, rel_dir)) {
        return stop(REFUSED, format!("ban {psv} phai nam o {rel_dir}, khong phai {}", show(&dir)));
    }
    let mpj = dir.join(".claude-plugin").join("marketplace.json");
    let Ok(pj) = read_json(&mpj) else { return stop(REFUSED, format!("khong doc duoc {}", show(&mpj))) };
    if text_at(&pj, &["name"]) != MARKET || text_at(&pj, &["metadata", "version"]) != psv {
        return stop(REFUSED, format!("{} ten/ban khong khop {MARKET} {psv}", show(&mpj)));
    }
    let plugins: Vec<String> =
        array_at(&pj, &["plugins"]).iter().map(|p| text_at(p, &["name"]).to_owned()).collect();
    if let Some(p) = plugins.iter().find(|p| plugin_version(&dir.join(format!("{p}-v{psv}"))) != psv) {
        return stop(REFUSED, format!("goi {p}-v{psv} khong phai ban {psv}"));
    }
    let alias = PathBuf::from(format!("{}-alias", show(&dir)));
    if let Some(old) = old
        && !same_path(&full(old), &alias)
    {
        return stop(REFUSED, format!("marketplace '{OLD_MARKET}' tro '{old}', khong phai bi danh cua {psv}"));
    }
    plan.kind = psv.clone();
    plan.prev = Some(Prev {
        changed: prev_changed(&dir, &plugins, &psv, sums)?,
        alias: Some(alias).filter(|a| a.is_dir() && is_under(a, &plan.target)),
        dir,
        version: psv,
        plugins,
        enabled: qk_on,
        sums,
    });
    Ok(())
}

fn detect_2x(plan: &mut Plan, old: &str, on: &[String], off: &[String], full: &dyn Fn(&str) -> PathBuf) -> Out<()> {
    let dir = full(old);
    let omp = dir.join(".claude-plugin").join("marketplace.json");
    if old.is_empty() || !omp.is_file() {
        return stop(
            REFUSED,
            format!(
                "marketplace '{OLD_MARKET}' khong tro thu muc co .claude-plugin/marketplace.json ('{old}'); cai bang \
                 claude plugin: install-cli.ps1"
            ),
        );
    }
    let oj = read_json(&omp)?;
    if on.is_empty() && off.is_empty() {
        let msg = format!("settings.json co marketplace '{OLD_MARKET}' nhung khong co khoa <goi>@{OLD_MARKET}");
        return stop(REFUSED, msg);
    }
    if plan.rename_plugins.is_empty() {
        return stop(REFUSED, format!("nguon thieu shared/rename-map.json (dong plugin since {RENAME_SINCE})"));
    }
    let mut kind = text_at(&oj, &["metadata", "version"]).to_owned();
    let mut o = Old2 { dir: dir.clone(), on: Vec::new(), off: Vec::new() };
    for (p, is_on) in on.iter().map(|p| (p, true)).chain(off.iter().map(|p| (p, false))) {
        let Some(new) = plan.rename_plugins.iter().find(|(a, _)| a == p).map(|(_, b)| b.clone()) else {
            return stop(REFUSED, format!("goi '{p}@{OLD_MARKET}' khong co trong rename-map; gop bang tay"));
        };
        let rows: Vec<&Value> =
            array_at(&oj, &["plugins"]).iter().filter(|x| text_at(x, &["name"]) == p.as_str()).collect();
        let source = match rows.as_slice() {
            [one] => one.get("source").and_then(Value::as_str),
            _ => None,
        };
        let Some(source) = source else {
            return stop(REFUSED, format!("{} khong co goi '{p}' (source thu muc)", show(&omp)));
        };
        let pv = plugin_version(Path::new(&qfs::normpath(&show(&dir.join(source)))));
        if kind.is_empty() {
            kind.clone_from(&pv);
        }
        if pv != kind {
            return stop(REFUSED, format!("goi {p} ban '{pv}', khac ban '{kind}' cua marketplace"));
        }
        if is_on { &mut o.on } else { &mut o.off }.push(new);
    }
    if !OLD2.contains(&kind.as_str()) {
        let prev: Vec<&str> = PREV3.iter().map(|p| p.0).collect();
        return stop(
            REFUSED,
            format!(
                "marketplace '{OLD_MARKET}' ban '{kind}'; chi nang thang tu {}, {}. Ban 1, 2.0.x, 3.0.0: len 2.3.1 truoc",
                OLD2.join(", "),
                prev.join(", ")
            ),
        );
    }
    plan.kind = kind;
    plan.old2 = Some(o);
    Ok(())
}

/// Way, packages to install, keys to set.
fn choose(plan: &mut Plan) -> Out<()> {
    let a = &plan.args;
    let folder_first = a.env == "cloud" || plan.kind == "folder";
    let way = a.way.clone().unwrap_or_else(|| if folder_first { "folder" } else { "plugin" }.to_owned());
    if a.env == "cloud" && way == "plugin" {
        let msg = "--env cloud dung --way folder (skill cua plugin trong phien cloud chua kiem: A-11)";
        return stop(REFUSED, msg);
    }
    let empty_folder = a.from == "fresh" && plan.kind == "folder" && plan.records.is_empty();
    if a.from != "auto" && a.from != plan.kind && !empty_folder {
        return stop(REFUSED, format!("--from {} nhung du an dang o '{}'", a.from, plan.kind));
    }
    let enable: Vec<String> =
        a.enable.iter().flat_map(|c| c.split(',')).map(|x| x.trim().to_owned()).filter(|x| !x.is_empty()).collect();
    let mut valid = plan.mp_names.clone();
    valid.extend(owned(&L4_SKILLS));
    if let Some(e) = enable.iter().find(|e| !valid.contains(e)) {
        let list = valid.join(", ");
        return stop(REFUSED, format!("--enable '{e}' khong phai goi hay skill cua nguon ({list})"));
    }
    let extra = |n: &String| enable.contains(n);
    let optional = |n: &String| plan.optional.contains(n);
    let pick = |f: &dyn Fn(&String) -> bool, l: &[String]| l.iter().filter(|n| f(n)).cloned().collect::<Vec<_>>();
    let all = &plan.mp_names;
    let (install, mut enabled) = if let Some(o) = &plan.old2 {
        let renamed = |n: &String| plan.rename_plugins.iter().any(|(_, new)| new == n);
        let i = pick(&|n| !renamed(n) || o.on.contains(n) || o.off.contains(n) || extra(n), all);
        let e = pick(&|n| o.on.contains(n) || extra(n) || (!renamed(n) && !optional(n)), &i);
        (i, e)
    } else if let Some(p) = &plan.prev {
        let known: BTreeSet<&str> = sums_rows(p.sums).filter_map(|(_, f)| f.split('/').next()).collect();
        let i = pick(&|n| p.plugins.contains(n) || !known.contains(n.as_str()) || extra(n), all);
        let e = pick(&|n| p.enabled.contains(n) || extra(n) || (!p.plugins.contains(n) && !optional(n)), &i);
        (i, e)
    } else {
        (all.clone(), pick(&|n| !optional(n) || extra(n), all))
    };
    // folder way: the packages with a folder installer go through it; their plugin keys are off
    let folder_pk: Vec<String> = if way != "folder" {
        Vec::new()
    } else if plan.records.is_empty() {
        owned(&FOLDER_INSTALLERS).into_iter().filter(|p| all.contains(p)).collect()
    } else {
        let have = plan.records.iter().map(|r| r.plugin).filter(|p| FOLDER_INSTALLERS.contains(p));
        have.map(str::to_owned).collect()
    };
    enabled.retain(|n| !folder_pk.contains(n));
    let mut skill_off = Vec::new();
    for s in L4_SKILLS {
        let Some((p, k)) = s.split_once(':') else { continue };
        let in_source = plan.plugin_dir(p).join("skills").join(k).is_dir();
        let had = |v: &Prev| v.dir.join(format!("{p}-v{}", v.version)).join("skills").join(k).is_dir();
        if !has(&enable, s) && has(&enabled, p) && in_source && !plan.prev.as_ref().is_some_and(had) {
            skill_off.push(s.to_owned());
        }
    }
    // both ways at once (doctor D6): folder skills / hooks next to the q-core plugin
    let busy = plan.records.iter().filter(|r| !r.skills.is_empty() || r.hooks > 0).map(|r| r.plugin.to_owned());
    let mut dup: Vec<String> = if has(&enabled, CORE) { busy.collect() } else { Vec::new() };
    dup.retain(|p| way != "folder" || !folder_pk.contains(p));
    plan.plug_off = install.iter().filter(|n| !enabled.contains(n)).cloned().collect();
    plan.way = way;
    plan.enable = enable;
    plan.install = install;
    plan.enabled = enabled;
    plan.folder_steps = folder_pk;
    plan.skill_off = skill_off;
    plan.dup = dup;
    Ok(())
}

/// Plugin part: new version folder, settings keys, renames.
fn plan_market(plan: &mut Plan) -> Out<()> {
    let t = plan.target.clone();
    let rel_new = format!("{MARKET_REL}/v{}", plan.version);
    let uses_market = !plan.enabled.is_empty() || !plan.fresh_or_folder() || plan.way == "plugin";
    if plan.way == "folder" && plan.args.env == "cloud" {
        // the Q Kit repository sits inside the project; the marketplace path is relative (no machine path)
        if !is_under(&plan.source, &t) {
            let msg = format!("--env cloud: repo Q Kit ({}) phai nam trong du an", show(&plan.source));
            return stop(REFUSED, msg);
        }
        plan.market_value = format!("./{}", qfs::relpath(&plan.source, &t)?.replace('\\', "/"));
    } else {
        let shared = plan.shared_parent.as_ref().map(|p| rel_join(p, &rel_new));
        let (use_shared, line) = match &shared {
            Some(s) if s.join(STATE_NAME).is_file() => {
                (true, Some(format!("du an cha da co ban {}: dung chung {}", plan.version, show(s))))
            }
            Some(_) => (false, Some(format!("du an cha chua co ban {}: chep rieng vao {rel_new}", plan.version))),
            None => (false, None),
        };
        if let Some(l) = line {
            plan.note(l);
        }
        let own = rel_join(&t, &rel_new);
        plan.market_value = show(shared.as_ref().filter(|_| use_shared).unwrap_or(&own));
        if !use_shared {
            if own.exists() {
                return stop(
                    REFUSED,
                    format!(
                        "{} da co nhung settings chua tro toi (lan cai truoc dung giua chung? chay rollback)",
                        show(&own)
                    ),
                );
            }
            plan.new_dir = Some(own);
        }
    }
    if !t.join(".claude").is_dir() {
        plan.created_dirs.push(".claude".to_owned());
    }
    if plan.new_dir.is_some() {
        plan.touched.push(rel_new.clone());
        if !rel_join(&t, MARKET_REL).is_dir() {
            plan.created_dirs.push(MARKET_REL.to_owned());
        }
        for p in plan.install.clone() {
            plan.change(format!("chep {p}-v{} vao {rel_new}", plan.version));
        }
    }
    plan.touched.push(SETTINGS.to_owned());
    if let Some(alias) = plan.prev.as_ref().and_then(|p| p.alias.clone()) {
        plan.touched.push(qfs::relpath(&alias, &t)?.replace('\\', "/"));
        let name = alias.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        plan.change(format!("chuyen {name} vao sao luu (bi danh 2.x het han)"));
    }
    if !plan.fresh_or_folder() {
        for (old, new) in RENAMES {
            if !rel_join(&t, old).is_file() {
                continue;
            }
            if rel_join(&t, new).exists() {
                plan.warn(format!("co ca {old} va {new}: giu file moi, file cu khong con duoc doc"));
            } else {
                plan.renames.push((old, new));
                plan.touched.extend(owned(&[old, new]));
                plan.change(format!("doi ten file trang thai {old} -> {new}"));
            }
        }
    }
    plan_settings(plan, uses_market);
    Ok(())
}

/// The new settings.json: only `extraKnownMarketplaces` and `enabledPlugins` change.
fn plan_settings(plan: &mut Plan, uses_market: bool) {
    let mut s = plan.settings.as_ref().and_then(Value::as_object).cloned().unwrap_or_default();
    let mut take = |k: &str| match s.get(k) {
        Some(Value::Object(m)) => m.clone(),
        _ => {
            s.insert(k.to_owned(), obj! {});
            Map::new()
        }
    };
    let mut markets = take("extraKnownMarketplaces");
    let mut keys = take("enabledPlugins");
    if !plan.fresh_or_folder() {
        if markets.shift_remove(OLD_MARKET).is_some() {
            plan.change(format!("bo marketplace '{OLD_MARKET}'"));
        }
        let gone: Vec<String> = keys.keys().filter(|k| k.ends_with(&format!("@{OLD_MARKET}"))).cloned().collect();
        for k in gone {
            keys.shift_remove(&k);
            plan.change(format!("bo khoa {k}"));
        }
    }
    if uses_market && market_path(plan.settings.as_ref(), MARKET).as_ref() != Some(&plan.market_value) {
        let source = obj! {"source" => "directory", "path" => plan.market_value.clone()};
        markets.insert(MARKET.to_owned(), obj! {"source" => source});
        plan.change(format!("marketplace '{MARKET}' -> {}", plan.market_value));
    }
    for p in plan.enabled.clone() {
        let key = format!("{p}@{MARKET}");
        if keys.get(&key) != Some(&Value::Bool(true)) {
            plan.change(format!("bat {key}"));
            keys.insert(key, Value::Bool(true));
        }
    }
    let off_keep = plan.old2.as_ref().map(|o| o.off.clone()).unwrap_or_default();
    for p in plan.install.clone().iter().filter(|p| !plan.enabled.contains(p)).cloned().collect::<Vec<_>>() {
        let key = format!("{p}@{MARKET}");
        let off = off_keep.contains(&p) || (plan.folder_steps.contains(&p) && keys.contains_key(&key));
        if off && keys.get(&key) != Some(&Value::Bool(false)) {
            plan.change(format!("tat {key}"));
            keys.insert(key, Value::Bool(false));
        }
    }
    s.insert("extraKnownMarketplaces".into(), Value::Object(markets));
    s.insert("enabledPlugins".into(), Value::Object(keys));
    plan.settings_new = Value::Object(s);
}

/// `--way plugin` with folder skills / hooks: recorded hooks out of settings.json, skill folders into the backup.
/// The skill folders of a package that is not enabled as a plugin in this run stay: nothing else would hold them.
fn plan_dup(plan: &mut Plan) {
    if plan.dup.is_empty() {
        return;
    }
    plan.warn(format!(
        "hai cach cai cung luc ({} chep thu muc + plugin q-core): moi cau nhac ra 2 lan (doctor D6)",
        plan.dup.join(", ")
    ));
    if plan.args.way.as_deref() != Some("plugin") {
        return;
    }
    let (mut lines, mut kept) = (Vec::new(), Vec::new());
    for r in plan.records.iter().filter(|r| plan.dup.iter().any(|d| d == r.plugin)) {
        let (new, removed) = core::drop_recorded_entries(&plan.settings_new, Some(&r.record));
        plan.settings_new = new;
        lines.extend(removed.iter().map(|k| format!("bo hook chep thu muc {k} ({})", r.state)));
        // the package is not on as a plugin in this run: its folder skills are the only ones, they stay
        if !plan.enabled.iter().any(|e| e == r.plugin) {
            if r.skills.iter().any(|sk| rel_join(&plan.target, sk).is_dir()) {
                kept.push(r.plugin);
            }
            continue;
        }
        for sk in r.skills.iter().filter(|sk| rel_join(&plan.target, sk).is_dir()) {
            plan.moves.push(sk.clone());
            plan.touched.push(sk.clone());
            lines.push(format!("chuyen skill chep thu muc {sk} vao sao luu"));
        }
    }
    lines.into_iter().for_each(|l| plan.change(l));
    for p in kept {
        plan.warn(format!(
            "{p}: plugin {p} chua bat nen skill chep thu muc o lai (khong chuyen vao sao luu); them --enable {p} vao \
             lenh nay (da apply thi rollback truoc)"
        ));
    }
}

fn str_rows(info: &Map<String, Value>, key: &str) -> Vec<Vec<String>> {
    let cell = |v: &Value| v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned);
    let row = |v: &Value| v.as_array().map_or_else(|| vec![cell(v)], |l| l.iter().map(cell).collect());
    info.get(key).and_then(Value::as_array).into_iter().flatten().map(row).collect()
}

fn plan_config(plan: &mut Plan) -> Out<()> {
    if !rel_join(&plan.target, CONFIG).is_file() {
        if let Some(env) = plan.args.env_given.clone().filter(|_| !has(&plan.folder_steps, "q-flow")) {
            plan.warn(format!(
                "chua co {CONFIG}: environment.kind ghi khi cai q-flow (q setup plugin flow --env {env})"
            ));
        }
        return Ok(());
    }
    let src = show(&plan.source);
    let m = flow::migrate_only(Some(&src), &plan.target, plan.args.env_given.as_deref(), false, None)?;
    let info = m.info;
    if m.code != 0 {
        let why = info.get("reason").and_then(Value::as_str).unwrap_or("");
        return stop(REFUSED, format!("cau hinh {CONFIG}: {why}"));
    }
    if let Some(q) = info.get("env_question").and_then(Value::as_str) {
        plan.warn(q);
    }
    let dropped = str_rows(&info, "dropped");
    plan.dropped_keys = dropped.len();
    for r in str_rows(&info, "moved") {
        if let [old, new, value] = r.as_slice() {
            plan.note(format!("  cau hinh: chuyen {old} -> {new} = {value}"));
        }
    }
    for r in dropped {
        if let [old, value] = r.as_slice() {
            plan.note(format!("  cau hinh: bo {old} = {value}"));
        }
    }
    for k in str_rows(&info, "unknown").concat() {
        plan.note(format!("  WARN unknown key {k} (giu)"));
    }
    if info.get("changed").is_some_and(truthy) {
        plan.touched.push(CONFIG.to_owned());
        let num = |k: &str| info.get(k).map(|v| v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned));
        let (a, b) = (num("from_schema").unwrap_or_default(), num("to_schema").unwrap_or_default());
        plan.change(format!("cau hinh {CONFIG}: lop do {a} -> {b}"));
    }
    plan.config = Some(info);
    Ok(())
}

/// Dry run of a package installer; every line of it goes to the log, so the log names each file of the package.
fn try_installer(plan: &Plan, p: &str, extra: &[String]) -> Out<(String, Vec<String>)> {
    let (code, out) = installer(p, &plan.installer_args(extra));
    let last = last_line(&out).to_owned();
    if code != 0 {
        let msg = format!("q setup plugin {} chay thu khong dat (exit {code}): {}", word(p), head(&last, 120));
        return stop(REFUSED, msg);
    }
    let lines: Vec<&str> = out.lines().collect();
    let tail = lines.iter().map(|l| format!("    {l}")).collect();
    Ok((head(&last, 100).to_owned(), tail))
}

fn plan_folder(plan: &mut Plan) -> Out<()> {
    let new_state = |st: &str| !rel_join(&plan.target, st).exists();
    let steps = |p: &str| has(&plan.folder_steps, p);
    let states = FOLDER_STATES.iter().filter(|(st, p)| steps(p) && new_state(st));
    plan.created_states = states.map(|(st, _)| (*st).to_owned()).collect();
    for p in plan.folder_steps.clone() {
        let (last, tail) = try_installer(plan, &p, &plan.folder_args(&p))?;
        plan.change(format!("cai chep thu muc {p}: {last}"));
        plan.log.extend(tail);
    }
    Ok(())
}

/// Plugin way over a folder record of q-kb / q-flow: their installer runs again with the recorded options, so the
/// copied data comes from the new version and the old Python scripts go (backed up). Not for a record whose skills
/// or hooks this run removes.
fn plan_refresh(plan: &mut Plan) -> Out<()> {
    if plan.way != "plugin" {
        return Ok(());
    }
    let rows: Vec<(&'static str, &'static str, String, bool, bool)> = plan
        .records
        .iter()
        .filter(|r| REFRESH_INSTALLERS.contains(&r.plugin))
        .map(|r| (r.plugin, r.state, r.version.clone(), !r.skills.is_empty(), r.hooks > 0))
        .collect();
    for (p, state, version, skills, hooks) in rows {
        if has(&plan.dup, p) {
            plan.warn(format!(
                "{p}: ban chep thu muc trong {state}/ khong chay lai (hai cach cai cung luc); sau khi cai chay \
                 q setup plugin {} --target <du an> --apply",
                word(p)
            ));
            continue;
        }
        let extra = match p {
            "q-kb" if !skills => [owned(&["--init-data"]), plan.kb_args()].concat(),
            "q-kb" => plan.kb_args(),
            "q-flow" => plan.env_args(),
            _ => Vec::new(),
        };
        let (last, tail) = try_installer(plan, p, &extra)?;
        plan.refresh.push((p.to_owned(), extra));
        plan.refresh_dirs |= skills || hooks;
        let from = if version.is_empty() { "?" } else { &version };
        plan.change(format!("lam moi ban chep thu muc {p} ({state}/, ban {from} -> {}): {last}", plan.version));
        plan.log.extend(tail);
    }
    Ok(())
}

/// The Q Kit block of `CLAUDE.md`. It names what is on after this run. A block that cannot be written (the file is a
/// broken link, a block of another install) is a warning: the rest of the kit works without it.
fn plan_guide(plan: &mut Plan) {
    if plan.args.no_claude_md {
        return;
    }
    let mut extra = vec!["--plugins".to_owned(), plan.enabled.join(",")];
    if has(&plan.folder_steps, "q-design") {
        extra.extend(owned(&["--folder-plugins", "q-design"]));
    }
    let (code, out) = installer(guide::NAME, &plan.installer_args(&extra));
    let lines: Vec<&str> = out.lines().filter(|l| !l.trim().is_empty()).collect();
    if code != 0 {
        let why = lines.join(" ");
        plan.warn(format!("khoi Q Kit trong CLAUDE.md khong ghi duoc, phan con lai van cai: {}", head(why.trim(), 200)));
        return;
    }
    let word = |l: &str| Strings::new(vec![core::strings_folder()], l).t("plan.dry_run", &[]);
    if !["vi", "en", "ja"].iter().any(|l| out.contains(&word(l))) {
        return; // nothing to write
    }
    if !rel_join(&plan.target, guide::STATE).exists() {
        plan.created_states.push(guide::STATE.to_owned());
    }
    plan.change("khoi Q Kit trong CLAUDE.md: hop viec thi mo skill cua bo (khong muon: --no-claude-md)");
    plan.log.extend(lines.iter().map(|l| format!("    {l}")));
    plan.guide = Some(extra);
}

/// `--manager-folder` goes to the q-kb installer only: without a run of it the option has no effect.
fn plan_unused_folder(plan: &mut Plan) {
    let runs = has(&plan.folder_steps, "q-kb") || plan.refresh.iter().any(|(p, _)| p == "q-kb");
    let Some(folder) = plan.args.manager_folder.clone().filter(|_| !runs) else { return };
    let why = if has(&plan.dup, "q-kb") {
        "q-kb dang co hai cach cai"
    } else {
        "q-kb khong co ban chep thu muc trong du an"
    };
    plan.warn(format!("--manager-folder {folder} khong duoc dung: lan nay bo cai q-kb khong chay ({why})"));
}

/// The backups never belong in git. The copy of the packages does not either on a local machine: about 20 MB with the
/// program, and `settings.json` names it by an absolute path. `--env cloud` is the way that is made to be committed.
fn plan_gitignore(plan: &mut Plan) {
    if !plan.target.join(".git").is_dir() {
        return;
    }
    let text = std::fs::read(plan.target.join(".gitignore")).unwrap_or_default();
    let text = String::from_utf8_lossy(&text).into_owned();
    let listed = |rel: &str| text.lines().any(|l| l.trim().trim_matches('/') == rel);
    let cloud = plan.args.env == "cloud";
    if cloud && listed(MARKET_REL) {
        plan.warn(format!(".gitignore co dong {MARKET_REL}/: bo dong do, neu khong phien cloud khong co chuong trinh q"));
    }
    let copy = (!cloud && plan.new_dir.is_some()).then_some(MARKET_REL);
    for rel in [Some(BACKUP_REL), copy].into_iter().flatten().filter(|r| !listed(r)) {
        plan.gitignore_add.push(format!("{rel}/"));
        plan.change(format!("them dong {rel}/ vao .gitignore"));
    }
    if !plan.gitignore_add.is_empty() {
        plan.touched.push(".gitignore".to_owned());
    }
}

/// Paths that must stay as they are: the children of `.claude`, `.claude/qkit`, `.claude/ai-skills` (and
/// `.claude/skills` when skill folders move) except the touched ones, plus CLAUDE.md and AGENTS.md. What a folder
/// installer changes itself is left out.
fn untouched_paths(plan: &Plan) -> Vec<String> {
    let t = &plan.target;
    let mut skip = plan.touched.clone();
    skip.extend(owned(&[MARKET_REL, PREV_REL, ".claude/ai-skills/state", BACKUP_REL]));
    let mut tops = vec![".claude", PREV_REL, MARKET_REL];
    if !plan.moves.is_empty() {
        skip.push(".claude/skills".to_owned());
        tops.push(".claude/skills");
    }
    let steps = !plan.folder_steps.is_empty();
    if steps || !plan.refresh.is_empty() {
        skip.push(format!("{MARKET_REL}/bin"));
    }
    if steps || plan.refresh_dirs {
        skip.extend(owned(&[".claude/skills", ".claude/hooks", ".claude/settings.local.json"]));
    }
    let mut out = Vec::new();
    for top in tops {
        for name in names(&rel_join(t, top)) {
            let rel = format!("{top}/{name}");
            if !skip.contains(&rel) && !plan.moves.iter().any(|m| rel.starts_with(&format!("{m}/"))) {
                out.push(rel);
            }
        }
    }
    // the q-flow installer keeps its CLAUDE.md block
    if !steps && !plan.refresh.iter().any(|(p, _)| p == "q-flow") {
        let files = if plan.guide.is_some() { &["AGENTS.md"][..] } else { &["CLAUDE.md", "AGENTS.md"] };
        out.extend(owned(files).into_iter().filter(|f| rel_join(t, f).exists()));
    }
    out
}

/// Lines of the user's own files that still call an old Python script, with the new command. Read only:
/// top-level Markdown files and the folders of `SCAN_TOPS`, without the Q Kit folders and the recorded files.
fn old_calls(plan: &Plan) -> Vec<String> {
    let rows = pyjson::loads(include_str!("data/text-rewrites.json")).unwrap_or(Value::Null);
    let mut rules = Vec::new();
    for r in rows.as_array().into_iter().flatten() {
        if let Ok(re) = qlib::re::Re::new(text_at(r, &["pattern"]), 0) {
            rules.push((re, text_at(r, &["replace"]).to_owned()));
        }
    }
    let recorded: BTreeSet<String> =
        plan.records.iter().flat_map(|r| core::record_files(Some(&r.record)).into_keys()).collect();
    let mut files: Vec<String> = names(&plan.target).into_iter().filter(|n| n.to_lowercase().ends_with(".md")).collect();
    for top in SCAN_TOPS {
        for f in walk_files(&rel_join(&plan.target, top)).0 {
            let rel = format!("{top}/{f}");
            let kit = [MARKET_REL, PREV_REL].iter().any(|m| rel.starts_with(&format!("{m}/")));
            if !kit && !recorded.contains(&rel) && core::is_text(b"", Some(&rel)) {
                files.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    for rel in files {
        let path = rel_join(&plan.target, &rel);
        if !path.is_file() || path.metadata().map_or(true, |m| m.len() > 1024 * 1024) {
            continue;
        }
        let text = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        for (n, line) in text.lines().enumerate().filter(|(_, l)| l.contains(".py")) {
            let hit = rules.iter().find_map(|(re, new)| re.search(line).map(|m| (m.as_str().to_owned(), new)));
            if let Some((old, new)) = hit {
                out.push(format!("{rel}:{}: {old} -> {new}", n + 1));
            }
        }
    }
    out
}

fn build_plan(args: Given, target: &Path, source: Option<&str>) -> Out<Plan> {
    if !target.is_dir() {
        return stop(REFUSED, format!("khong thay thu muc {}", show(target)));
    }
    let mut plan = Plan::new(args, target, source)?;
    read_source(&mut plan)?;
    detect(&mut plan)?;
    if plan.kind == "current" {
        return Ok(plan);
    }
    choose(&mut plan)?;
    plan_market(&mut plan)?;
    plan_dup(&mut plan);
    plan_config(&mut plan)?;
    plan_folder(&mut plan)?;
    plan_refresh(&mut plan)?;
    plan_unused_folder(&mut plan);
    plan_guide(&mut plan);
    plan_gitignore(&mut plan);
    let link = |r: &&String| qfs::is_link(&rel_join(&plan.target, r));
    if let Some(rel) = plan.touched.iter().chain(&owned(&[".claude", MARKET_REL])).find(link) {
        return stop(REFUSED, format!("{rel} la link; khong xu ly"));
    }
    plan.untouched = untouched_paths(&plan);
    let flow = has(&plan.folder_steps, "q-flow") || plan.refresh.iter().any(|(p, _)| p == "q-flow");
    plan.guide_file = (flow || plan.guide.is_some()).then(|| end_of(&plan.target.join("CLAUDE.md")));
    plan.keep_digest = manifest_but(&plan.target, &plan.untouched, plan.guide_file.as_deref())?.0;
    (plan.before_digest, plan.before_text) = manifest(&plan.target, &plan.touched)?;
    let mut rels: Vec<String> = plan.install.iter().map(|p| format!("plugins/{p}")).collect();
    rels.push(".claude-plugin/marketplace.json".to_owned());
    plan.src_digest = manifest(&plan.source, &rels)?.0;
    let mut touched = plan.touched.clone();
    touched.sort();
    let refresh = plan.refresh.iter().map(|(p, a)| Value::Array(vec![Value::from(p.clone()), words(a)])).collect();
    let opts = obj! {
        "kind" => plan.kind.clone(), "way" => plan.way.clone(), "env" => plan.args.env.clone(),
        "enable" => words(&plan.enable), "router" => "auto", "install" => words(&plan.install),
        "enabled" => words(&plan.enabled), "touched" => words(&touched), "refresh" => Value::Array(refresh),
        "manager_folder" => plan.args.manager_folder.clone().unwrap_or_default(),
        "guide" => words(plan.guide.as_deref().unwrap_or_default()),
    };
    // the installer of the block writes this file: a change after `plan` counts, as in a file of `touched`
    let guided = if plan.guide.is_some() { manifest(&plan.target, &owned(&["CLAUDE.md"]))?.0 } else { String::new() };
    let all = Value::Array(vec![
        Value::from(guided),
        Value::from(plan.before_digest.clone()),
        Value::from(plan.keep_digest.clone()),
        Value::from(plan.src_digest.clone()),
        Value::from(sha256_hex(&plan.settings_raw)),
        opts,
    ]);
    plan.digest = sha256_hex(pyjson::dumps(&all, pyjson::Opts::default().sorted()).as_bytes());
    let calls = old_calls(&plan);
    plan.note(format!("  vung tim loi goi script Python cu: *.md o goc, {}", SCAN_TOPS.join(", ")));
    if !calls.is_empty() {
        plan.warn(format!(
            "{} dong trong file cua du an con goi script Python cu; sua tay theo danh sach trong log",
            calls.len()
        ));
        for c in calls.iter().take(MAX_CALLS) {
            plan.note(format!("  can sua {c}"));
        }
    }
    describe(&mut plan)?;
    Ok(plan)
}

fn describe(plan: &mut Plan) -> Out<()> {
    let word = if plan.args.apply { "APPLY" } else { "PLAN" };
    let changed: Vec<String> = plan
        .prev
        .iter()
        .flat_map(|p| p.changed.iter().map(move |c| (p.version.clone(), c)))
        .map(|(v, c)| format!("file da sua trong v{v} (khong mang sang {}): {c}", plan.version))
        .collect();
    changed.into_iter().for_each(|l| plan.warn(l));
    let p = &*plan;
    let mut l = vec![
        format!("{TOOL} {word} - {}", now("%Y-%m-%d %H:%M:%S")?),
        format!("du an: {}", show(&p.target)),
        format!("nguon: {} (ban {}, digest {})", show(&p.source), p.version, head(&p.src_digest, 12)),
        format!("ban cu: {}; cach cai: {}; moi truong: {}", p.kind, p.way, p.args.env),
    ];
    if let Some(s) = &p.shared_parent {
        l.push(format!("du an cha da nhan (K-3): {}", show(s)));
    }
    if let Some(v) = &p.prev {
        let on = joined(&v.enabled);
        l.push(format!("ban {} tai {}: goi {}; dang bat {on}", v.version, show(&v.dir), v.plugins.join(", ")));
    }
    if let Some(o) = &p.old2 {
        l.push(format!("ban 2.x {}: bat {}; tat (giu tat) {}", show(&o.dir), joined(&o.on), joined(&o.off)));
        for (old, new) in &p.rename_skills {
            let plugin = old.split(':').next().unwrap_or("");
            if p.rename_plugins.iter().any(|(a, b)| a == plugin && p.install.contains(b)) {
                l.push(format!("  ten skill: /{old} -> /{new}"));
            }
        }
    }
    let copied: Vec<String> = p.install.iter().map(|x| format!("{x}-v{}", p.version)).collect();
    l.push(format!("se chep: {}", if p.new_dir.is_some() { copied.join(", ") } else { "-".to_owned() }));
    l.push(format!("bat (@{MARKET}): {}", joined(&p.enabled)));
    l.push(format!("tat: goi {}; skill khong chep {}", joined(&p.plug_off), joined(&p.skill_off)));
    if !p.folder_steps.is_empty() {
        l.push(format!("cai chep thu muc (q setup plugin): {}", p.folder_steps.join(", ")));
    }
    if !p.refresh.is_empty() {
        let args = |a: &[String]| if a.is_empty() { "-".to_owned() } else { a.join(" ") };
        let runs: Vec<String> = p.refresh.iter().map(|(x, a)| format!("{x} {}", args(a))).collect();
        let who: Vec<String> = p.refresh.iter().map(|(x, _)| x.clone()).collect();
        l.push(format!("lam moi ban chep thu muc (q setup plugin {}): {}", runs.join("; "), who.join(", ")));
    }
    if !p.dup.is_empty() && p.args.way.is_none() {
        l.push(format!(
            "HAI CACH CAI TRUNG NHAU: chon --way plugin (bo hook va skill chep thu muc) hoac --way folder (tat khoa \
             plugin trung). Goi y: {}",
            hint(&p.args.env)
        ));
    }
    l.push(format!("giu nguyen: {} duong dan (van tay {})", p.untouched.len(), head(&p.keep_digest, 12)));
    l.push(format!("digest plan: {}", p.digest));
    l.append(&mut plan.log);
    plan.log = l;
    Ok(())
}

fn hint(env: &str) -> &'static str {
    // a cloud session does not load the marketplace of the plugin way
    if env == "cloud" || Machine::current().cloud() { "folder" } else { "plugin" }
}

// ---------------------------------------------------------------- apply

fn new_stamp(target: &Path) -> Out<String> {
    let base = now("%Y%m%d-%H%M%S")?;
    let root = target.join(BACKUP_REL);
    let free = |i: usize| if i == 0 { base.clone() } else { format!("{base}-{i}") };
    Ok((0..).map(free).find(|s| !root.join(s).exists()).unwrap_or(base.clone()))
}

/// `state.json` of a run: what `rollback` needs.
struct State {
    path: PathBuf,
    data: Map<String, Value>,
}

impl State {
    fn save(&self) -> Out<()> {
        write_text(&self.path, &plug::dump(&Value::Object(self.data.clone())))
    }
    fn set(&mut self, key: &str, v: Value) {
        self.data.insert(key.to_owned(), v);
    }
    fn push(&mut self, key: &str, v: Value) {
        if let Some(l) = self.data.get_mut(key).and_then(Value::as_array_mut) {
            l.push(v);
        }
    }
    fn step(&mut self, name: &str) -> Out<()> {
        self.set("step", Value::from(name));
        self.save()
    }
    fn text(&self, key: &str) -> &str {
        self.data.get(key).and_then(Value::as_str).unwrap_or("")
    }
    fn strs(&self, key: &str) -> Vec<String> {
        let l = self.data.get(key).and_then(Value::as_array);
        l.into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
    }
    fn folders(&self) -> Vec<Value> {
        self.data.get("folder").and_then(Value::as_array).cloned().unwrap_or_default()
    }
}

/// `<copied q> selftest --json`, when it is the same file as the running one; another binary (`--source` of another
/// build) is not run.
fn selftest(core_dir: &Path, timeout_ms: u64) -> Out<Value> {
    let bin = core_dir.join("bin");
    let exe = if cfg!(windows) {
        bin.join("q.exe")
    } else if cfg!(target_arch = "aarch64") {
        bin.join("linux-arm64").join("q")
    } else {
        bin.join("linux-x64").join("q")
    };
    let sha = if exe.is_file() { core::sha256_file(&exe)? } else { String::new() };
    let row = |ok: bool, reason: &str, line: &str| {
        obj! {"ok" => ok, "reason" => reason, "line" => line, "choice" => "q", "exe_sha" => sha.clone()}
    };
    if sha.is_empty() {
        return Ok(row(false, "missing", ""));
    }
    if core::sha256_file(&qlib::proc::self_exe()?)? != sha {
        return Ok(row(true, "not-run", "khac ban q dang chay"));
    }
    let time = std::time::Duration::from_millis(timeout_ms.max(1));
    let o = qlib::proc::Opts { timeout: Some(time), ..Default::default() };
    Ok(match qlib::proc::run(&exe, &["selftest", "--json"], &o) {
        Ok(r) if r.timed_out => row(false, "timeout", ""),
        Ok(r) => {
            let text = String::from_utf8_lossy(&r.stdout).into_owned();
            let ok = r.code == Some(0);
            row(ok, if ok { "ok" } else { "fail" }, head(last_line(&text), 200))
        }
        Err(e) => row(false, "blocked", head(&e.msg, 120)),
    })
}

fn apply_plan(plan: &mut Plan, backup: &Path, state: &mut State) -> Out<()> {
    let t = plan.target.clone();
    // 1. backup of every touched path, checked
    for rel in &plan.touched {
        let full = rel_join(&t, rel);
        if full.exists() {
            copy_any(&full, &rel_join(backup, &format!("before/{rel}")))?;
            state.push("existed", Value::from(rel.clone()));
        }
    }
    write_text(&backup.join("manifest-before.txt"), &plan.before_text)?;
    let disk = manifest(&t, &plan.touched)?.0;
    if manifest(&backup.join("before"), &plan.touched)?.0 != disk {
        return stop(CHANGED, "ban sao before/ khac ban goc");
    }
    if disk != plan.before_digest {
        return stop(CHANGED, "dia da doi tu luc lap plan (duong dan se doi)");
    }
    state.step("snapshot")?;
    for d in plan.created_dirs.iter().filter(|d| !rel_join(&t, d).is_dir()) {
        state.push("created_dirs", Value::from(d.clone()));
    }
    // 2. packages into the new version folder
    if let Some(new_dir) = plan.new_dir.clone() {
        copy_packages(plan, &new_dir, state)?;
    }
    // 3. alias, renames, skill folders
    if let Some(alias) = plan.prev.as_ref().and_then(|p| p.alias.clone()) {
        let to = move_into(&alias, &backup.join("old").join(alias.file_name().unwrap_or_default()))?;
        state.push("moved", Value::from(show(&to)));
    }
    for (old, new) in &plan.renames {
        std::fs::rename(rel_join(&t, old), rel_join(&t, new))?;
    }
    for rel in &plan.moves {
        let to = move_into(&rel_join(&t, rel), &rel_join(backup, &format!("moved/{rel}")))?;
        state.push("moved", Value::from(show(&to)));
    }
    state.step("state")?;
    // 4. settings.json: only the two plugin keys (and the recorded folder hooks of --way plugin)
    if plan.settings.as_ref() != Some(&plan.settings_new) {
        let mut allowed = vec!["extraKnownMarketplaces", "enabledPlugins"];
        if !plan.moves.is_empty() || !plan.dup.is_empty() {
            allowed.push("hooks");
        }
        let rest = |s: Option<&Value>| {
            let mut m = s.and_then(Value::as_object).cloned().unwrap_or_default();
            m.retain(|k, _| !allowed.contains(&k.as_str()));
            Value::Object(m)
        };
        if core::canonical(&rest(plan.settings.as_ref())) != core::canonical(&rest(Some(&plan.settings_new))) {
            return stop(CHANGED, "settings moi khac settings cu ngoai cac khoa duoc doi");
        }
        core::write_bytes(&rel_join(&t, SETTINGS), plug::dump(&plan.settings_new).as_bytes())?;
    }
    state.step("settings")?;
    // 5. config to schema 3
    if plan.config.as_ref().and_then(|c| c.get("changed")).is_some_and(truthy) {
        let src = show(&plan.source);
        let env = plan.args.env_given.clone();
        let m = flow::migrate_only(Some(&src), &t, env.as_deref(), true, Some(&backup.join("config")))?;
        let line = pyjson::dumps(&Value::Object(m.info), pyjson::Opts::utf8());
        plan.note(format!("  migrate-only: exit {} {}", m.code, head(&line, 200)));
        if m.code != 0 {
            return stop(CHANGED, format!("chuyen cau hinh khong dat (exit {})", m.code));
        }
        state.step("config")?;
    }
    // 6. .gitignore
    if !plan.gitignore_add.is_empty() {
        let gi = t.join(".gitignore");
        let mut bytes = std::fs::read(&gi).unwrap_or_default();
        if !bytes.is_empty() && !bytes.ends_with(b"\n") {
            bytes.push(b'\n');
        }
        bytes.extend_from_slice((plan.gitignore_add.join("\n") + "\n").as_bytes());
        std::fs::write(&gi, bytes)?;
        state.step("gitignore")?;
    }
    // 7. folder installs and the refresh of recorded ones: their own backup in <state>/backup/
    let mut runs: Vec<(String, Vec<String>)> =
        plan.folder_steps.iter().map(|p| (p.clone(), plan.folder_args(p))).collect();
    runs.extend(plan.refresh.clone());
    runs.extend(plan.guide.clone().map(|extra| (guide::NAME.to_owned(), extra))); // last: it looks at the skill folders
    for (p, extra) in runs {
        run_folder(plan, &p, extra, state)?;
    }
    state.step("folder")?;
    // 8. checks
    let (after_digest, after_text) = manifest(&t, &plan.touched)?;
    write_text(&backup.join("manifest-after.txt"), &after_text)?;
    state.set("after_digest", Value::from(after_digest));
    if manifest_but(&t, &plan.untouched, plan.guide_file.as_deref())?.0 != plan.keep_digest {
        return stop(CHANGED, "duong dan giu nguyen (.claude/..., CLAUDE.md) da doi trong luc cai");
    }
    if let Some(prev) = &plan.prev
        && folder_digest(&prev.dir)? != plan.prev_keep
    {
        return stop(CHANGED, format!("thu muc ban {} da doi trong luc cai", prev.version));
    }
    state.step("done")
}

fn copy_packages(plan: &mut Plan, new_dir: &Path, state: &mut State) -> Out<()> {
    let v = plan.version.clone();
    std::fs::create_dir_all(new_dir)?;
    for p in plan.install.clone() {
        let skip: Vec<String> = plan
            .skill_off
            .iter()
            .filter_map(|s| s.split_once(':'))
            .filter(|(a, _)| *a == p)
            .map(|(_, k)| format!("skills/{k}"))
            .collect();
        let n = copy_tree(&plan.plugin_dir(&p), &new_dir.join(format!("{p}-v{v}")), &skip)?;
        plan.note(format!("  chep {p}-v{v}: {n} file"));
    }
    state.step("plugins")?;
    let core_dir = new_dir.join(format!("{CORE}-v{v}"));
    core::set_run_bits(&core_dir.join("bin"))?;
    if !router_ok(&core_dir.join("hooks").join("hooks.json")) {
        return stop(CHANGED, "hooks.json q-core da chep thieu lenh router");
    }
    let sel = selftest(&core_dir, plan.args.timeout_ms)?;
    let (reason, line) = (text_at(&sel, &["reason"]).to_owned(), text_at(&sel, &["line"]).to_owned());
    if !sel.get("ok").is_some_and(truthy) {
        return stop(CHANGED, format!("q selftest cua ban da chep khong dat ({reason} {line})"));
    }
    plan.note(format!("  router: q (selftest {reason} {line})"));
    state.set("router", sel.clone());
    let mut plugins = Vec::new();
    for p in &plan.install {
        let pj = read_json(&new_dir.join(format!("{p}-v{v}")).join(".claude-plugin").join("plugin.json"))?;
        let source = format!("./{p}-v{v}");
        let about = text_at(&pj, &["description"]);
        plugins.push(obj! {"name" => p.clone(), "source" => source, "description" => about, "version" => v.clone()});
    }
    let about = format!(
        "Q Kit {v}. Sinh boi {TOOL} tu plugin.json cua tung goi; goi tat mac dinh co trong danh sach nhung khong co \
         khoa enabledPlugins."
    );
    let mp = obj! {
        "name" => MARKET, "owner" => obj! {"name" => "qkit-owner", "url" => "https://github.com/qkit-owner"},
        "metadata" => obj! {"description" => about, "version" => v.clone()}, "plugins" => Value::Array(plugins),
    };
    write_text(&new_dir.join(".claude-plugin").join("marketplace.json"), &plug::dump(&mp))?;
    let renamed = plan.renames.iter().map(|(o, n)| obj! {"old" => *o, "new" => *n}).collect();
    let changed = plan.prev.as_ref().map(|p| p.changed.clone()).unwrap_or_default();
    let small = obj! {
        "schema" => 1, "version" => v.clone(), "from" => plan.kind.clone(), "marketplace" => MARKET, "tool" => TOOL,
        "at" => now("%Y-%m-%dT%H:%M:%S")?, "router" => sel, "plugins_enabled" => words(&plan.enabled),
        "plugins_off" => words(&plan.plug_off), "skills_off" => words(&plan.skill_off),
        "prev_changed" => words(&changed), "renamed" => Value::Array(renamed),
        "source_digest" => plan.src_digest.clone(),
    };
    write_text(&new_dir.join(STATE_NAME), &plug::dump(&small))?;
    state.step("router")
}

fn state_of(plugin: &str) -> &'static str {
    if plugin == guide::NAME {
        return guide::STATE;
    }
    FOLDER_STATES.iter().find(|(_, p)| *p == plugin).map_or("", |(s, _)| s)
}

/// One package installer with `--apply`; its new backup stamp goes into `state.json` for the rollback.
fn run_folder(plan: &mut Plan, p: &str, extra: Vec<String>, state: &mut State) -> Out<()> {
    let st = state_of(p);
    let broot = rel_join(&plan.target, st).join(core::BACKUP);
    let entry = |stamp: Value, had: bool, before: &[String]| {
        obj! {"plugin" => p, "state" => st, "stamp" => stamp, "backup_root" => had, "backup_before" => words(before)}
    };
    let (had, all) = (broot.is_dir(), names(&broot));
    let old = state.folders();
    let with = |e: Value| Value::Array(old.iter().cloned().chain([e]).collect());
    state.set("folder", with(entry(Value::Null, had, &all)));
    state.save()?;
    let before = core::list_backups(&plan.target, st)?;
    let mut args = plan.installer_args(&extra);
    args.push("--apply".to_owned());
    let (code, out) = installer(p, &args);
    let new = core::list_backups(&plan.target, st)?.into_iter().rfind(|s| !before.contains(s));
    if let Some(stamp) = new {
        state.set("folder", with(entry(Value::from(stamp), had, &all)));
        state.save()?;
    }
    let last = head(last_line(&out), 160).to_owned();
    plan.note(format!("  q setup plugin {} --apply {}: exit {code} {last}", word(p), extra.join(" ")));
    if code != 0 {
        return stop(CHANGED, format!("q setup plugin {} --apply khong dat (exit {code})", word(p)));
    }
    Ok(())
}

// ---------------------------------------------------------------- rollback

/// (stamp, state) of every run, oldest first; None = its `state.json` cannot be read.
fn list_runs(target: &Path) -> Vec<(String, Option<Value>)> {
    let root = target.join(BACKUP_REL);
    let there = |n: &String| root.join(n).join("state.json").is_file();
    let read = |n: String| (n.clone(), read_json(&root.join(&n).join("state.json")).ok());
    names(&root).into_iter().filter(there).map(read).collect()
}

/// What the run created outside the touched paths and is still there after the rollback.
fn rollback_left(target: &Path, state: &State) -> Vec<String> {
    let created = state.strs("created_states");
    let mut left: Vec<String> = created.iter().filter(|s| rel_join(target, s).exists()).cloned().collect();
    for f in state.folders() {
        let st = text_at(&f, &["state"]);
        let Some(keep) = f.get("backup_before").and_then(Value::as_array) else { continue };
        let broot = rel_join(target, st).join(core::BACKUP);
        if st.is_empty() || has(&created, st) || !broot.is_dir() {
            continue;
        }
        if f.get("backup_root") == Some(&Value::Bool(false)) {
            left.push(format!("{st}/{}", core::BACKUP));
            continue;
        }
        let new = names(&broot).into_iter().filter(|n| !keep.iter().any(|k| k.as_str() == Some(n)));
        left.extend(new.map(|n| format!("{st}/{}/{n}", core::BACKUP)));
    }
    left
}

fn do_rollback(target: &Path, stamp: &str, apply: bool, log: &mut Vec<String>) -> Out<()> {
    let backup = target.join(BACKUP_REL).join(stamp);
    let path = backup.join("state.json");
    if stamp.contains(['/', '\\']) || !path.is_file() {
        return stop(REFUSED, format!("khong co sao luu {stamp}"));
    }
    let Value::Object(data) = read_json(&path)? else { return stop(REFUSED, format!("khong co sao luu {stamp}")) };
    let mut state = State { path, data };
    if state.data.get("rolled_back").is_some_and(truthy) {
        return stop(REFUSED, format!("sao luu {stamp} da tra lai roi"));
    }
    if state.text("target").is_empty() || !same_path(Path::new(state.text("target")), target) {
        return stop(REFUSED, format!("sao luu {stamp} la cua du an khac: {}", state.text("target")));
    }
    let (touched, existed, created) = (state.strs("touched"), state.strs("existed"), state.strs("created_states"));
    let folders = state.folders();
    log.push(format!(
        "rollback {stamp} ({}): {} duong dan, {} cai chep thu muc",
        state.text("kind"),
        touched.len(),
        folders.len()
    ));
    for f in folders.iter().rev() {
        let (p, s) = (word(text_at(f, &["plugin"])), f.get("stamp").and_then(Value::as_str).unwrap_or("None"));
        log.push(format!("  q setup plugin {p} --rollback {s}"));
    }
    for rel in &touched {
        log.push(format!("  {} {rel}", if existed.contains(rel) { "tra lai" } else { "chuyen vao sao luu" }));
    }
    if !apply {
        return Ok(());
    }
    for f in folders.iter().rev() {
        undo_folder(target, &backup, f, &created, log)?;
    }
    // state folders of a new folder install: only backups are left in them
    for st in &created {
        let full = rel_join(target, st);
        if full.is_dir() {
            move_into(&full, &rel_join(&backup, &format!("rolled-back/{st}")))?;
        }
    }
    let deepest_first = |mut l: Vec<String>| {
        l.sort_by_key(|r| std::cmp::Reverse(r.matches('/').count()));
        l
    };
    for rel in deepest_first(touched.clone()) {
        let cur = rel_join(target, &rel);
        let before = rel_join(&backup, &format!("before/{rel}"));
        if core::is_followed(&cur) && cur.is_file() && before.is_file() {
            // the link stays; its target gets the content and the mode of before
            core::check_link(target, &rel)?;
            copy_any(&cur, &free_path(&rel_join(&backup, &format!("rolled-back/{rel}"))))?;
            core::write_bytes(&cur, &std::fs::read(&before)?)?;
            std::fs::set_permissions(&cur, before.metadata()?.permissions())?;
            continue;
        }
        if cur.exists() {
            move_into(&cur, &rel_join(&backup, &format!("rolled-back/{rel}")))?;
        }
        if existed.contains(&rel) {
            copy_any(&before, &cur)?;
        }
    }
    for d in deepest_first(state.strs("created_dirs")) {
        // refuses a folder that is not empty
        let _ = std::fs::remove_dir(rel_join(target, &d));
    }
    let got = manifest(target, &touched)?.0;
    let left = rollback_left(target, &state);
    state.set("rolled_back", Value::from(now("%Y-%m-%dT%H:%M:%S")?));
    state.set("rollback_digest", Value::from(got.clone()));
    state.set("rollback_left", words(&left));
    state.save()?;
    let want = state.text("before_digest");
    if got != want {
        let msg = format!("sau khi tra lai, SHA-256 khac ban truoc ({} != {})", head(&got, 12), head(want, 12));
        return stop(MISMATCH, msg);
    }
    if !left.is_empty() {
        let first: Vec<String> = left.iter().take(5).cloned().collect();
        let msg = format!("sau khi tra lai con du {} duong dan cua lan cai: {}", left.len(), first.join(", "));
        return stop(MISMATCH, msg);
    }
    log.push(format!("  khop SHA-256 ban truoc: {}", head(&got, 12)));
    Ok(())
}

/// The files below `folder`, as paths relative to it.
fn files_under(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    qfs::walk(folder, &mut |w| {
        out.extend(w.files.iter().filter_map(|f| Some(qfs::as_posix(w.dir.join(f).strip_prefix(folder).ok()?))));
    });
    out.sort();
    out
}

/// Undo one package installer, then move its own backup of this run into the backup of `q setup`. The log names each
/// file of the user of which a copy was kept, with the place where the copy ends up.
fn undo_folder(target: &Path, backup: &Path, f: &Value, created: &[String], log: &mut Vec<String>) -> Out<()> {
    let p = text_at(f, &["plugin"]);
    let stamp = f.get("stamp").and_then(Value::as_str);
    if let Some(s) = stamp {
        let args = ["--target".to_owned(), show(target), "--rollback".to_owned(), s.to_owned()];
        let (code, out) = installer(p, &args);
        log.push(format!("  {p} --rollback: exit {code} {}", head(last_line(&out), 160)));
        if code != 0 {
            return stop(MISMATCH, format!("q setup plugin {} --rollback {s} khong dat", word(p)));
        }
    }
    let st = Some(text_at(f, &["state"])).filter(|s| !s.is_empty()).unwrap_or(state_of(p));
    let broot = rel_join(target, st).join(core::BACKUP);
    if let Some(run) = stamp.filter(|_| !st.is_empty()) {
        let mine = names(&broot.join(run)).into_iter().filter(|n| n.starts_with(core::CHANGED_AFTER));
        for folder in mine.map(|n| format!("{st}/{}/{run}/{n}", core::BACKUP)) {
            let to = format!("{BACKUP_REL}/{}/rolled-back/{folder}", backup.file_name().unwrap_or_default().to_string_lossy());
            for file in files_under(&rel_join(target, &folder)) {
                log.push(format!("CANH BAO {file}: ban sua sau khi cai duoc giu o {to}/{file}"));
            }
        }
    }
    if st.is_empty() || has(created, st) || !broot.is_dir() {
        return Ok(());
    }
    let keep = f.get("backup_before").and_then(Value::as_array);
    let is_new = |n: &String| match keep {
        Some(k) => !k.iter().any(|x| x.as_str() == Some(n)),
        None => stamp == Some(n),
    };
    for name in names(&broot).into_iter().filter(is_new) {
        let rel = format!("{st}/{}/{name}", core::BACKUP);
        move_into(&broot.join(&name), &rel_join(backup, &format!("rolled-back/{rel}")))?;
        log.push(format!("  chuyen vao sao luu {rel}"));
    }
    if f.get("backup_root") == Some(&Value::Bool(false)) {
        let _ = std::fs::remove_dir(&broot); // refuses a folder that is not empty
    }
    Ok(())
}

// ---------------------------------------------------------------- commands

fn log_file(given: Option<&str>) -> Out<PathBuf> {
    match given {
        Some(p) => Ok(qfs::abspath(Path::new(p))),
        None => Ok(std::env::temp_dir().join(format!("{TOOL}-plan-{}.log", qlib::rand::token_hex(4)?))),
    }
}

/// Logs name folders of the user, and a dry run writes its log to the shared temp folder: a new one is for the user
/// alone. A file that is there already keeps its mode.
fn write_log(path: &Path, lines: &[String]) -> Out<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut open = std::fs::File::options();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    Ok(std::io::Write::write_all(&mut open.open(path)?, (lines.join("\n") + "\n").as_bytes())?)
}

/// The folder of one backup. It holds copies of the user's settings, so on Unix only the user can enter it.
fn new_backup(target: &Path, stamp: &str) -> Out<PathBuf> {
    let backup = target.join(BACKUP_REL).join(stamp);
    std::fs::create_dir_all(&backup)?;
    #[cfg(unix)]
    std::fs::set_permissions(&backup, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(backup)
}

fn with_changes(plan: &Plan) -> Vec<String> {
    let mut l = plan.log.clone();
    l.extend([String::new(), format!("thay doi ({}):", plan.changes.len())]);
    l.extend(plan.changes.iter().map(|c| format!("  {c}")));
    l
}

/// What the dry run adds for this machine, one line each: a platform without its binary, a cloud session, and there
/// the marketplace key that this plan writes, which cloud sessions do not load.
fn plan_notes(plan: &Plan) -> Vec<String> {
    let strings = plug::strings_here(&plan.target);
    let folder = (plan.way == "folder").then_some(plan.target.as_path());
    let mut out: Vec<String> = plug::missing_note(&plan.bin, folder, &strings).into_iter().collect();
    if Path::new(&plan.market_value).is_absolute() && plan.target.join(".git").is_dir() {
        out.push(format!(
            "{SETTINGS} se ghi duong dan cua rieng may nay ({}): dung commit file do; cai de commit thi dung --env cloud",
            plan.market_value
        ));
    }
    if Machine::current().cloud() {
        out.push(strings.t("setup.cloud_note", &[]));
        if market_path(Some(&plan.settings_new), MARKET).is_some() {
            out.push(strings.t("setup.cloud_market", &[]));
        }
    }
    out
}

/// Project path → SHA-256 of the `bin/` files an apply can write: the folder install's and the new version's.
fn bin_state(plan: &Plan) -> Out<Vec<(String, Option<String>)>> {
    let version = format!("{MARKET_REL}/v{v}/{CORE}-v{v}/", v = plan.version);
    let mut out = Vec::new();
    for (_, dest) in &plan.bin {
        let copy = dest.strip_prefix(core::SHARED).map(|n| format!("{version}{n}"));
        for rel in [Some(dest.clone()), copy].into_iter().flatten() {
            let sha = core::disk_sha(&plan.target, &rel)?;
            out.push((rel, sha));
        }
    }
    Ok(out)
}

fn cmd_plan_apply(args: Given, target: &Path, source: Option<&str>) -> Out<i32> {
    let mut plan = build_plan(args, target, source)?;
    if plan.kind == "current" {
        out::line(&format!(
            "{TOOL}: DA CAI {} ({}); khong lam gi. Doi lua chon: rollback roi cai lai.",
            plan.version,
            show(&plan.current_dir)
        ));
        return Ok(0);
    }
    if let Some(p) = &plan.prev {
        plan.prev_keep = folder_digest(&p.dir)?;
    }
    let summary = format!("{} thay doi - {} khoa bo", plan.changes.len(), plan.dropped_keys);
    let warn = |p: &Plan| p.warnings.iter().for_each(|w| out::line(&format!("CANH BAO {w}")));
    let clash = !plan.dup.is_empty() && plan.args.way.is_none();
    if !plan.args.apply {
        let path = log_file(plan.args.log.as_deref())?;
        let notes = plan_notes(&plan);
        write_log(&path, &[with_changes(&plan), notes.clone()].concat())?;
        warn(&plan);
        notes.iter().for_each(|n| out::line(n));
        if clash {
            out::line(&format!(
                "HAI CACH CAI TRUNG NHAU: apply se tu choi; chon --way plugin hoac --way folder (goi y {})",
                hint(&plan.args.env)
            ));
        }
        let digest = head(&plan.digest, 12);
        out::line(&format!("{TOOL}: PLAN OK - {summary} - digest {digest} - log {}", show(&path)));
        return Ok(0);
    }
    if clash {
        let list = plan.dup.join(", ");
        return stop(REFUSED, format!("hai cach cai trung nhau ({list}): chon --way plugin hoac --way folder"));
    }
    if let Some(want) = plan.args.expect.as_ref().filter(|w| !plan.digest.starts_with(&w.to_lowercase())) {
        let digest = head(&plan.digest, 12);
        let msg = format!("dia hoac tham so da doi tu luc plan (digest {digest}, --expect {want})");
        return stop(CHANGED, msg);
    }
    let bin_before = bin_state(&plan)?;
    let stamp = new_stamp(target)?;
    let backup = new_backup(target, &stamp)?;
    let none = || Value::Array(Vec::new());
    let data = obj! {
        "tool" => TOOL, "version" => plan.version.clone(), "kind" => plan.kind.clone(), "way" => plan.way.clone(),
        "env" => plan.args.env.clone(), "target" => show(target), "source" => show(&plan.source),
        "stamp" => stamp.clone(), "at" => now("%Y-%m-%dT%H:%M:%S")?, "touched" => words(&plan.touched),
        "existed" => none(), "created_dirs" => none(), "created_states" => words(&plan.created_states),
        "moved" => none(), "folder" => none(), "before_digest" => plan.before_digest.clone(),
        "keep_digest" => plan.keep_digest.clone(), "source_digest" => plan.src_digest.clone(),
        "plan_digest" => plan.digest.clone(), "step" => "start", "router" => Value::Null,
    };
    let Value::Object(data) = data else { return stop(REFUSED, "state.json") };
    let mut state = State { path: backup.join("state.json"), data };
    state.save()?; // from here on `rollback` can undo the run, also when the process is killed
    let log_path = backup.join("setup.log");
    if let Err(e) = apply_plan(&mut plan, &backup, &mut state) {
        plan.note(format!("LOI o buoc '{}': {}; tra lai", state.text("step"), e.msg));
        // `existed` and `created_dirs` can be newer than the last step
        state.save()?;
        let back = do_rollback(target, &stamp, true, &mut plan.log);
        write_log(&log_path, &plan.log)?;
        let log = show(&log_path);
        return match back {
            Ok(()) => {
                let code = if e.soft { CHANGED } else { e.code };
                stop(code, format!("loi giua chung ({}); da tra lai dung byte. log {log}", e.msg))
            }
            Err(b) => {
                let msg = format!("loi giua chung ({}) va tra lai khong khop: {}. log {log}", e.msg, b.msg);
                stop(MISMATCH, msg)
            }
        };
    }
    let written = bin_state(&plan)?.into_iter().filter(|row| row.1.is_some() && !bin_before.contains(row));
    let written: Vec<String> = written.map(|(rel, _)| rel).collect();
    let run_bit = plug::run_bit_note(target, &written, &plug::strings_here(target));
    write_log(&log_path, &[with_changes(&plan), run_bit.iter().cloned().collect()].concat())?;
    warn(&plan);
    run_bit.iter().for_each(|l| out::line(l));
    if rel_join(&backup, &format!("before/{SETTINGS}")).is_file() {
        out::line(&format!("{BACKUP_REL}/{stamp}/ giu ban goc cua {SETTINGS}, co the co khoa hoac token: dung chia se"));
    }
    let router = state.data.get("router").map_or("-", |r| if r.is_null() { "-" } else { "q" });
    let log = show(&log_path);
    out::line(&format!("{TOOL}: APPLY OK - {summary} - router {router} - sao luu {stamp} - log {log}"));
    Ok(0)
}

fn cmd_rollback(a: &Args, target: &Path) -> Out<i32> {
    let open = |s: &Option<Value>| {
        s.as_ref().is_some_and(|s| !s.get("rolled_back").is_some_and(truthy) && text_at(s, &["step"]) == "done")
    };
    let latest = || list_runs(target).into_iter().rfind(|(_, s)| open(s)).map(|(n, _)| n);
    let Some(stamp) = a.value("backup").map(str::to_owned).or_else(latest) else {
        let msg = format!("khong co sao luu nao de tra lai trong {}", show(&target.join(BACKUP_REL)));
        return stop(REFUSED, msg);
    };
    let mut log = Vec::new();
    let apply = a.flag("apply");
    do_rollback(target, &stamp, apply, &mut log)?;
    let own = target.join(BACKUP_REL).join(&stamp).join("rollback.log");
    let path = if apply { own } else { log_file(a.value("log"))? };
    write_log(&path, &log)?;
    log.iter().filter(|l| l.starts_with("CANH BAO ")).for_each(|l| out::line(l));
    let word = if apply { "OK" } else { "DRYRUN OK (them --apply)" };
    out::line(&format!("{TOOL}: ROLLBACK {word} - {stamp} - log {}", show(&path)));
    Ok(0)
}

fn cmd_backups(target: &Path) -> i32 {
    let rows = list_runs(target);
    for (name, st) in &rows {
        let Some(st) = st else {
            out::line(&format!("{name}  (state.json hong)"));
            continue;
        };
        let text = |k: &str| text_at(st, &[k]);
        let back = text("rolled_back");
        let back = if back.is_empty() { String::new() } else { format!("  da tra lai {back}") };
        out::line(&format!("{name}  {} -> {}  buoc {}{back}", text("kind"), text("version"), text("step")));
    }
    out::line(&format!("{TOOL}: {} sao luu trong {}", rows.len(), show(&target.join(BACKUP_REL))));
    0
}

/// Only the q-flow config (for an install made with `claude plugin`): backup, schema 3, can be rolled back.
fn cmd_config(args: Given, target: &Path, source: Option<&str>) -> Out<i32> {
    let (apply, log) = (args.apply, args.log.clone());
    let mut plan = Plan::new(args, target, source)?;
    read_source(&mut plan)?;
    load_settings(target)?;
    plan_config(&mut plan)?;
    plan.warnings.iter().for_each(|w| out::line(&format!("CANH BAO {w}")));
    let info = plan.config.take().unwrap_or_default();
    if !info.get("changed").is_some_and(truthy) {
        out::line(&format!("{TOOL}: CONFIG OK - khong co gi de chuyen ({CONFIG})"));
        return Ok(0);
    }
    let (before_digest, before_text) = manifest(target, &plan.touched)?;
    let moved = info.get("moved").and_then(Value::as_array).map_or(0, Vec::len);
    let summary = format!("{} khoa bo - {moved} khoa chuyen", plan.dropped_keys);
    if !apply {
        let path = log_file(log.as_deref())?;
        write_log(&path, &plan.log)?;
        out::line(&format!("{TOOL}: CONFIG PLAN OK - {summary} - log {}", show(&path)));
        return Ok(0);
    }
    let stamp = new_stamp(target)?;
    let backup = new_backup(target, &stamp)?;
    copy_any(&rel_join(target, CONFIG), &rel_join(&backup, &format!("before/{CONFIG}")))?;
    write_text(&backup.join("manifest-before.txt"), &before_text)?;
    let src = show(&plan.source);
    let env = plan.args.env_given.clone();
    let m = flow::migrate_only(Some(&src), target, env.as_deref(), true, Some(&backup.join("config")))?;
    let line = pyjson::dumps(&Value::Object(m.info), pyjson::Opts::utf8());
    plan.note(format!("migrate-only: exit {} {}", m.code, head(&line, 200)));
    let none = || Value::Array(Vec::new());
    let state = obj! {
        "tool" => TOOL, "version" => plan.version.clone(), "kind" => "config", "target" => show(target),
        "source" => src, "stamp" => stamp.clone(), "touched" => words(&plan.touched),
        "existed" => words(&owned(&[CONFIG])), "created_dirs" => none(), "moved" => none(), "folder" => none(),
        "before_digest" => before_digest, "step" => if m.code == 0 { "done" } else { "config-failed" },
    };
    write_text(&backup.join("state.json"), &plug::dump(&state))?;
    write_log(&backup.join("setup.log"), &plan.log)?;
    if m.code != 0 {
        return stop(REFUSED, format!("chuyen cau hinh khong dat (exit {}); file chua doi", m.code));
    }
    out::line(&format!("{TOOL}: CONFIG APPLY OK - {summary} - sao luu {stamp}"));
    Ok(0)
}

fn bad_args(msg: &str) -> QErr {
    QErr::code(2, format!("{TOOL}: tham so sai: {msg}"))
}

const TARGET: Opt = Opt::value("target").help("the project folder (required)");
const SOURCE: Opt = Opt::value("source").help("repo Q Kit ban moi (mac dinh: bo Q Kit chua lenh q nay)");
const LOG: Opt = Opt::value("log").help("file log cua lan chay thu (mac dinh: file tam)");
const ENV: Opt = Opt::value("env").choices(&["local", "cloud"]).help(
    "moi truong (environment.kind); thieu thi giu gia tri trong cau hinh, chua co thi hoi mot lan va ghi local",
);
const FROM: &[&str] = &[
    "auto", "fresh", "2.1.0", "2.2.0", "2.2.1", "2.3.0", "2.3.1", "2.4.0", "3.0.1", "3.1.0", "4.0.0", "4.1.0", "4.2.0",
];
const FROM_OPT: Opt = Opt::value("from").choices(FROM);
const WAY: Opt = Opt::value("way").choices(&["plugin", "folder"]);
const ENABLE: Opt = Opt::append("enable").help("goi hoac skill tat mac dinh, cach nhau dau phay");
const ROUTER: Opt = Opt::value("router").help("chi con auto: 4.0.0 co mot router");
const TIMEOUT: Opt = Opt::value("selftest-timeout-ms").int();
const EXPECT: Opt = Opt::value("expect").help("digest in boi plan: tu choi neu dia da doi");
const APPLY: Opt = Opt::flag("apply");
const MANAGER_FOLDER: Opt =
    Opt::value("manager-folder").help("thu muc cua nguoi quan ly KB (che do team): chuyen cho q setup plugin kb");

const NO_CLAUDE_MD: Opt = Opt::flag("no-claude-md").help("khong ghi khoi Q Kit (duoi 400 ky tu) vao CLAUDE.md");

const fn spec(prog: &'static str, opts: &'static [Opt]) -> Spec {
    Spec::new(prog, opts, &[]).on_error(bad_args)
}
const PLAN: Spec =
    spec("q setup plan", &[TARGET, SOURCE, FROM_OPT, WAY, ENV, ENABLE, ROUTER, TIMEOUT, LOG, MANAGER_FOLDER, NO_CLAUDE_MD]);
const APPLY_CMD: Spec = spec(
    "q setup apply",
    &[TARGET, SOURCE, FROM_OPT, WAY, ENV, ENABLE, ROUTER, TIMEOUT, LOG, EXPECT, MANAGER_FOLDER, NO_CLAUDE_MD],
);
const ROLLBACK: Spec = spec("q setup rollback", &[TARGET, Opt::value("backup"), APPLY, LOG]);
const BACKUPS: Spec = spec("q setup backups", &[TARGET]);
const CONFIG_CMD: Spec = spec("q setup config", &[TARGET, SOURCE, APPLY, ENV, LOG]);

/// `q setup plan|apply|rollback|backups|config …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let (cmd, rest) = argv.split_first().map_or(("", argv), |(c, r)| (c.as_str(), r));
    let spec = match cmd {
        "plan" => &PLAN,
        "apply" => &APPLY_CMD,
        "rollback" => &ROLLBACK,
        "backups" => &BACKUPS,
        "config" => &CONFIG_CMD,
        "-h" | "--help" => {
            out::line("usage: q setup plan|apply|rollback|backups|config|migrate|plugin <name>|all|env|fetch [options]");
            out::line("Cai / nang / tra lai Q Kit trong mot du an (chay thu truoc). Them --help sau tung lenh.");
            return Ok(0);
        }
        "" => return Err(bad_args("thieu lenh (plan, apply, rollback, backups, config, migrate, plugin, all)")),
        other => return Err(bad_args(&format!("khong co lenh '{other}'"))),
    };
    let Some(a) = qlib::args::parse(spec, rest)? else { return Ok(0) };
    let Some(target) = a.value("target") else {
        return Err(bad_args("the following arguments are required: --target"));
    };
    if let Some(r) = a.value("router").filter(|r| *r != "auto") {
        return Err(bad_args(&format!("--router {r}: 4.0.0 chi co mot router, dung auto hoac bo tham so nay")));
    }
    let target = qfs::abspath(Path::new(target));
    let text = |k: &str| a.value(k).map(str::to_owned);
    let given = Given {
        apply: cmd == "apply" || a.flag("apply"),
        from: text("from").unwrap_or_else(|| "auto".to_owned()),
        way: text("way"),
        env: text("env").unwrap_or_else(|| "local".to_owned()),
        env_given: text("env"),
        enable: a.values("enable").to_vec(),
        timeout_ms: a.int("selftest-timeout-ms").and_then(|n| u64::try_from(n).ok()).unwrap_or(10_000),
        log: text("log"),
        expect: text("expect"),
        manager_folder: if matches!(cmd, "plan" | "apply") { text("manager-folder") } else { None },
        no_claude_md: a.flag("no-claude-md"),
    };
    let source = a.value("source");
    let r = match cmd {
        "rollback" => cmd_rollback(&a, &target),
        "backups" => Ok(cmd_backups(&target)),
        "config" => cmd_config(given, &target, source),
        _ => cmd_plan_apply(given, &target, source),
    };
    Ok(r.unwrap_or_else(|s| {
        out::line(&format!("DUNG: {}", s.msg));
        out::line(&format!("{TOOL}: exit {}", s.code));
        s.code
    }))
}
