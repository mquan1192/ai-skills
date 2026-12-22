//! Port of plugins/q-write/hooks/style_remind.py @0543c58a6af8 (RS-05): `q hook write-style-remind`, the writing-style
//! reminder of a folder install. UserPromptSubmit with a writing keyword, PostToolUse of a document file under one of
//! the output folders -> one line; SessionStart "compact" forgets what the session was reminded of. Any doubt or error
//! -> no output, exit 0. Never prints or stores the prompt or file content.

use crate::router::{self, Edge};
use qlib::config;
use qlib::err::QErr;
use qlib::i18n::{Folder, Strings};
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::{fs as qfs, text};
use std::path::{Path, PathBuf};

type Obj = Map<String, Value>;

const CONFIG_FILE: &str = ".writing-style/style.config.json";
const STATE_APP: &str = "writing-style";
const KEEP_SESSIONS: usize = 50;
const MAX_LINE: usize = 160;
const EDIT_TOOLS: [&str; 3] = ["Write", "Edit", "MultiEdit"];
const FRESH_SECONDS: f64 = 300.0;
const KEEP_FILES: usize = 100;
const MAX_COMMAND: usize = 20000;
const PROMPT_REPEAT: [&str; 2] = ["session", "always"];
const FILE_REPEAT: [&str; 3] = ["file", "session", "always"];
const SKILL_DEFAULT: &str = "q-write:edit";
/// Names of the same skill before 3.0.0 (rename-map.json); a config that still says one means the skill of today.
const OLD_SKILL_NAMES: [&str; 5] =
    ["q-writing-style", "q-doc-edit", "writing-style", "writing-style:check", "writing-style:writing-style"];
const I18N: &[(&str, &str)] = &[
    ("vi", include_str!("data/write-i18n/vi.json")),
    ("en", include_str!("data/write-i18n/en.json")),
    ("ja", include_str!("data/write-i18n/ja.json")),
];
const DEFAULT_KEYWORDS: &[&str] = &[
    "báo cáo", "tài liệu", "biên bản", "bài viết", "văn bản", "viết lại", "giọng văn", "văn phong", "bản dịch",
    "dịch sang", "văn AI", "report", "document", "minutes", "email", "mail", "chat", "ticket", "slide", "blog",
    "release note", "proofread", "rewrite", "translate", "translation", "humanize", "報告書", "資料", "メール", "議事録",
    "翻訳", "文章", "記事",
];
const DEFAULT_EXTENSIONS: &[&str] = &[".md", ".docx", ".xlsx", ".html", ".pptx"];
const DEFAULT_DIRS: &[&str] = &["docs/", "reports/", "out/"];

/// The non-blank strings of a JSON list; a value of another type gives the default.
fn str_list<'a>(value: Option<&'a Value>, default: &[&'a str]) -> Vec<&'a str> {
    match value {
        Some(v @ Value::Array(_)) => router::strs(v).into_iter().filter(|s| !text::strip(s).is_empty()).collect(),
        _ => default.to_vec(),
    }
}

fn skill_name(cfg: &config::Config) -> String {
    let name = cfg.get_str("skill_name").filter(|n| text::len(n) <= 60).map_or("", text::strip);
    if name.is_empty() || OLD_SKILL_NAMES.contains(&name) { SKILL_DEFAULT.to_owned() } else { name.to_owned() }
}

/// The "repeat" value of one reminder kind; an unknown value -> the first of `allowed`.
fn repeat_mode<'a>(settings: &Obj, allowed: &[&'a str]) -> &'a str {
    let value = settings.get("repeat").and_then(Value::as_str);
    let known = allowed.iter().find(|a| Some(**a) == value);
    known.or(allowed.first()).copied().unwrap_or("")
}

fn extensions(settings: &Obj) -> Vec<String> {
    str_list(settings.get("extensions"), DEFAULT_EXTENSIONS).into_iter().map(str::to_lowercase).collect()
}

fn full_path(project: &Path, path: &str, base: Option<&str>) -> PathBuf {
    qfs::abspath(&base.filter(|b| !b.is_empty()).map_or_else(|| project.to_path_buf(), PathBuf::from).join(path))
}

/// Project-relative path ('/docs/a.md', lower case) when `path` is a document file under one of the output folders of
/// the project, else ''. A relative path is read from `base` (the command folder) or the project.
fn document_rel(project: &Path, path: &str, settings: &Obj, base: Option<&str>) -> String {
    if path.is_empty() {
        return String::new();
    }
    let Ok(rel) = qfs::relpath(&full_path(project, path, base), project) else { return String::new() };
    let rel = rel.replace('\\', "/").to_lowercase();
    if rel == ".." || rel.starts_with("../") {
        return String::new();
    }
    let rel = format!("/{rel}");
    let dirs = str_list(settings.get("output_dirs"), DEFAULT_DIRS);
    let mut dirs = dirs.iter().map(|d| d.replace('\\', "/").trim_matches('/').to_lowercase()).filter(|d| !d.is_empty());
    let hit = extensions(settings).contains(&router::ext_of(&rel)) && dirs.any(|d| rel.contains(&format!("/{d}/")));
    if hit { rel } else { String::new() }
}

/// Document paths named in a shell command whose file changed in the last `FRESH_SECONDS` seconds, so a command that
/// only reads an old file gives no reminder.
fn command_documents(project: &Path, command: &str, settings: &Obj, base: Option<&str>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if command.is_empty() || text::len(command) > MAX_COMMAND {
        return found;
    }
    let plain = |e: &str| {
        let body = e.strip_prefix('.').unwrap_or("");
        (1..=8).contains(&body.len()) && body.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    let exts = extensions(settings);
    let exts: Vec<&str> = exts.iter().map(String::as_str).filter(|e| plain(e)).collect();
    let Some(pattern) = router::path_pattern(&exts).filter(|_| !exts.is_empty()) else { return found };
    let now = router::now();
    for m in pattern.find_iter(command) {
        // PowerShell on macOS / Linux also takes reports\a.xlsx
        let path = if cfg!(windows) { m.as_str().to_owned() } else { m.as_str().replace('\\', "/") };
        let rel = document_rel(project, &path, settings, base);
        if rel.is_empty() || found.contains(&rel) {
            continue;
        }
        let full = full_path(project, &path, base);
        if full.is_file() && router::mtime(&full).is_some_and(|t| now - t <= FRESH_SECONDS) {
            found.push(rel);
        }
    }
    found
}

fn file_key(rel: &str) -> String {
    router::sha(rel, 12)
}

// ---------------------------------------------------------------- state

#[cfg(unix)]
fn user_tag() -> String {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").map_or_else(|_| "user".to_owned(), |m| format!("u{}", m.uid()))
}

#[cfg(not(unix))]
fn user_tag() -> String {
    let name = router::env("USERNAME").or_else(|| router::env("USER")).unwrap_or_else(|| "user".to_owned());
    let safe = |c: char| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' };
    name.chars().map(safe).take(40).collect()
}

#[cfg(unix)]
fn open_to_others(info: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    info.permissions().mode() & 0o077 != 0
}

#[cfg(not(unix))]
fn open_to_others(_info: &std::fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn mkdir_private(path: &Path) -> bool {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path).is_ok()
}

#[cfg(not(unix))]
fn mkdir_private(path: &Path) -> bool {
    std::fs::create_dir(path).is_ok()
}

/// A real folder (no link) of the current user, private on POSIX?
fn folder_ok(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .is_ok_and(|m| m.file_type().is_dir() && !router::foreign_owner(&m) && !open_to_others(&m))
}

/// Per-project record of the reminders already given, keyed by session id.
struct State {
    /// Folders to check, outermost first.
    chain: Vec<PathBuf>,
    path: PathBuf,
    data: Obj,
}

impl State {
    /// None = the state folder or file may be controlled by someone else: stay silent.
    fn open(project: &Path, folder: Option<PathBuf>) -> Option<State> {
        // default: <temp>/qkit-<user>/writing-style, both ours; a folder given by the user: only that folder
        let chain = folder.map_or_else(
            || {
                let top = std::env::temp_dir().join(format!("qkit-{}", user_tag()));
                vec![top.clone(), top.join(STATE_APP)]
            },
            |f| vec![f],
        );
        let digest = router::sha(&qfs::abspath(project).to_string_lossy(), 16);
        let path = chain.last()?.join(format!("{digest}.json"));
        let mut state = State { chain, path, data: Map::new() };
        for folder in &state.chain {
            if std::fs::symlink_metadata(folder).is_err() {
                return Some(state);
            }
            if !folder_ok(folder) {
                return None;
            }
        }
        if qfs::is_link(&state.path) {
            return None;
        }
        let raw = std::fs::read(&state.path).ok().and_then(|b| pyjson::loads_bytes(&b).ok());
        if let Some(Value::Object(data)) = raw {
            state.data = data;
        }
        Some(state)
    }

    fn session(&self, sid: &str) -> Obj {
        self.data.get(sid).and_then(Value::as_object).cloned().unwrap_or_default()
    }

    /// Drop what this session was reminded of (after a compact); write only when there was something.
    fn forget(&mut self, sid: &str) {
        if self.data.shift_remove(sid).is_some() {
            self.write();
        }
    }

    /// Record a reminder; false when the state cannot be written (then stay silent).
    fn mark(&mut self, sid: &str, fields: Vec<(&str, Value)>) -> bool {
        let mut entry = self.session(sid);
        for (k, v) in fields {
            entry.insert(k.to_owned(), v);
        }
        entry.insert("t".into(), pyjson::f64_value(router::now()));
        self.data.insert(sid.to_owned(), Value::Object(entry));
        self.write()
    }

    fn write(&mut self) -> bool {
        let at = |v: &Value| v.get("t").and_then(Value::as_f64).unwrap_or(0.0);
        let mut keep: Vec<(String, Value)> = std::mem::take(&mut self.data).into_iter().collect();
        keep.sort_by(|a, b| at(&a.1).total_cmp(&at(&b.1)));
        let skip = keep.len().saturating_sub(KEEP_SESSIONS);
        self.data = keep.into_iter().skip(skip).collect();
        for folder in &self.chain {
            let there = std::fs::symlink_metadata(folder).is_ok() || mkdir_private(folder);
            if !there || !folder_ok(folder) {
                return false;
            }
        }
        let body = pyjson::dumps(&Value::Object(self.data.clone()), Opts::default());
        qfs::atomic_write_with(&self.path, body.as_bytes(), ".state-").is_ok()
    }
}

// ---------------------------------------------------------------- decision

fn say(lang: &str, key: &str, fields: &[(&str, &str)]) -> String {
    let line = Strings::new(vec![Folder::Embedded(I18N)], lang).t(key, fields);
    if text::len(&line) <= MAX_LINE {
        return line;
    }
    format!("{}…", text::slice(&line, 0, Some(MAX_LINE as isize - 1)))
}

fn off(settings: &Obj) -> bool {
    settings.get("enabled").and_then(Value::as_bool) == Some(false)
}

/// The reminder line for one hook event, or '' when the hook stays silent.
fn decide(data: &Obj, project: &Path, folder: Option<PathBuf>) -> String {
    let field = |k: &str| data.get(k).and_then(Value::as_str);
    let event = field("hook_event_name").unwrap_or("");
    let silent = String::new();
    if !["UserPromptSubmit", "PostToolUse", "SessionStart"].contains(&event) {
        return silent;
    }
    let cfg = config::load(project, Some(CONFIG_FILE), &Map::new(), &[], config::COMMON_FILE);
    if cfg.get("enabled").and_then(Value::as_bool) == Some(false) {
        return silent;
    }
    let sid = data.get("session_id").filter(|v| pyjson::truthy(v)).map_or_else(String::new, |v| router::py_str(Some(v)));
    let Some(mut state) = State::open(project, folder) else { return silent };
    if event == "SessionStart" {
        if !sid.is_empty() && field("source") == Some("compact") {
            state.forget(&sid);
        }
        return silent;
    }
    let seen = if sid.is_empty() { Map::new() } else { state.session(&sid) };
    let was = |k: &str| seen.get(k).is_some_and(pyjson::truthy);
    let settings = |k: &str| cfg.get(k).and_then(Value::as_object).cloned().unwrap_or_default();
    let language = cfg.get_str("language").unwrap_or("auto");
    let skill = skill_name(&cfg);
    if event == "UserPromptSubmit" {
        let settings = settings("prompt_reminder");
        let prompt = router::typed_text(field("prompt").unwrap_or("")).unwrap_or_default();
        let prompt = prompt.as_ref();
        if off(&settings)
            || prompt.is_empty()
            || repeat_mode(&settings, &PROMPT_REPEAT) == "session" && was("prompt")
            || !router::has_word_at(prompt, &str_list(settings.get("keywords"), DEFAULT_KEYWORDS), Edge::Style)
        {
            return silent;
        }
        let lang = config::resolve_language(Some(language), Some(prompt));
        let line = say(&lang, "remind.prompt", &[("skill", &skill)]);
        let fields = vec![("prompt", Value::from(1)), ("lang", Value::from(lang))];
        return if sid.is_empty() || state.mark(&sid, fields) { line } else { silent };
    }
    let settings = settings("file_reminder");
    let tool = field("tool_name").unwrap_or("");
    let repeat = repeat_mode(&settings, &FILE_REPEAT);
    if off(&settings) || repeat == "session" && was("file") {
        return silent;
    }
    let input = |k: &str| data.get("tool_input").and_then(|t| t.get(k)).and_then(Value::as_str).unwrap_or("");
    let mut docs = if EDIT_TOOLS.contains(&tool) {
        vec![document_rel(project, input("file_path"), &settings, None)]
    } else if router::SHELL_TOOLS.contains(&tool) {
        command_documents(project, input("command"), &settings, field("cwd"))
    } else {
        return silent;
    };
    let mut done = seen.get("files").and_then(Value::as_array).cloned().unwrap_or_default();
    docs.retain(|d| !d.is_empty() && !(repeat == "file" && done.contains(&Value::from(file_key(d)))));
    let Some(first) = docs.first() else { return silent };
    let lang = match seen.get("lang").and_then(Value::as_str).filter(|l| language == "auto" && !l.is_empty()) {
        Some(l) => l.to_owned(),
        None => config::resolve_language(Some(language), None),
    };
    let line = say(&lang, "remind.file", &[("skill", &skill), ("ext", &router::ext_of(first))]);
    if !sid.is_empty() {
        let mut fields = vec![("file", Value::from(1))];
        if repeat == "file" {
            done.extend(docs.iter().map(|d| Value::from(file_key(d))));
            let skip = done.len().saturating_sub(KEEP_FILES);
            fields.push(("files", Value::Array(done.into_iter().skip(skip).collect())));
        }
        if !state.mark(&sid, fields) {
            return silent;
        }
    }
    line
}

/// `q hook write-style-remind`. Never fails (C-EXIT-2).
pub fn main(_argv: &[String]) -> Result<i32, QErr> {
    let Some(data) = router::read_input() else { return Ok(0) };
    let project = router::project_of("", data.get("cwd").and_then(Value::as_str).unwrap_or(""));
    let line = decide(&data, &project, router::env("AI_SKILLS_STATE_DIR").map(PathBuf::from));
    if !line.is_empty() {
        router::emit(data.get("hook_event_name").and_then(Value::as_str).unwrap_or(""), &line);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qlib::obj;

    /// WR-D09: without a setting, and with a name from before 3.0.0, the line names the skill of today.
    #[test]
    fn the_skill_of_today_is_named() {
        let top = qlib::fs::temp_dir("qhook-write-").unwrap();
        for (i, (setting, skill)) in [
            ("{}", "q-write:edit"),
            (r#"{"skill_name": "writing-style"}"#, "q-write:edit"),
            (r#"{"skill_name": "house-style"}"#, "house-style"),
        ]
        .into_iter()
        .enumerate()
        {
            let project = top.join(i.to_string());
            std::fs::create_dir_all(project.join(".writing-style")).unwrap();
            std::fs::write(project.join(CONFIG_FILE), setting).unwrap();
            let data = obj! {"hook_event_name" => "UserPromptSubmit", "session_id" => "s1", "prompt" => "viết lại báo cáo tuần"};
            let line = decide(data.as_object().unwrap(), &project, Some(project.join("state")));
            assert!(line.contains(skill) && text::len(&line) <= 160, "{setting}: {line}");
        }
        std::fs::remove_dir_all(&top).unwrap();
    }
}
