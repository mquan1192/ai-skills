//! Port of plugins/q-kb/hooks/kb_common.py @c33d37957d13 (the part three crates use)
//! kb configuration, safe state paths under `.qkb/local/`, and small readers. `emit`, `log`, `first_time`,
//! `index_state`, `run_main`, `strings` stay in `qhook::kb`.

use crate::config;
use crate::pyjson::{self, Map, Value};
use crate::re::StaticRe;
use std::path::{Path, PathBuf};

pub const CONFIG_FILE: &str = "kb.config.json";
pub const STATE_DIR: &str = ".qkb";
pub const MODES: [&str; 3] = ["on", "observe", "off"];
pub const LIMIT_SESSION: usize = 200;
pub const LIMIT_NOTE: usize = 160;
pub const KEEP_SESSIONS: usize = 50;
/// Characters of one ID pattern from kb.config.json.
pub const MAX_PATTERN: usize = 200;
pub const MAX_PATTERNS: usize = 50;
/// Characters of the prompt the patterns look at.
pub const MAX_MATCH_TEXT: usize = 4000;

/// Headings of a KB section that warns about something; for a pattern that ignores case.
pub const RISK_HEADING: &str = "risk|warning|caution|pitfall|gotcha|constraint|limitation|^limits?$|do not|must not|rủi ro|lưu ý|cảnh báo|chú ý|\
                                ràng buộc|hạn chế|giới hạn|リスク|注意|警告|制約|制限";

// T-2: matched on a stripped line, which cannot end with "\n".
crate::re_static!(VERSION_RE, r"^[\w.+-]{1,32}$");
crate::re_static!(DRIVE, r"^[A-Za-z]:");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 2] {
    [&VERSION_RE, &DRIVE]
}

/// `KB_DEFAULTS`, in Python's order.
pub fn kb_defaults() -> Map<String, Value> {
    let mut m = Map::new();
    for (k, v) in [
        ("kb_root", "kb"),
        ("projects_root", "projects"),
        ("qkb_command", "python -E -s -B .qkb/engine/scripts/qkb.py"),
        ("work_folder", ".qkb/work"),
        ("requests_folder", ".qkb/work/requests"),
    ] {
        m.insert(k.into(), Value::from(v));
    }
    m.insert("request_prefixes".into(), Value::Array(vec![Value::from("REQ-")]));
    for (k, v) in [("version_file", "kb/VERSION"), ("default_scope", "all"), ("manager_folder", "")] {
        m.insert(k.into(), Value::from(v));
    }
    m
}

/// `HOOK_DEFAULTS`, in Python's order.
pub fn hook_defaults() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("mode".into(), Value::from("on")); // on: show notes | observe: log only | off: nothing
    m.insert("route".into(), Value::Bool(true)); // UserPromptSubmit note for project questions
    m.insert("route_keywords".into(), Value::Array(vec![])); // extra words that mark a project question
    m.insert("route_id_patterns".into(), Value::Array(vec![])); // extra ID regexes
    m.insert("route_min_chars".into(), Value::from(8)); // shorter prompts are ignored
    m.insert("scan_limit".into(), Value::from(3000)); // max source entries looked at per session start
    m
}

/// `--root <dir>` (tests) > `CLAUDE_PROJECT_DIR` > current directory; absolute.
pub fn project_root(argv: &[String]) -> PathBuf {
    if let Some(i) = argv.iter().position(|a| a == "--root")
        && let Some(v) = argv.get(i + 1)
    {
        return crate::fs::abspath(Path::new(v));
    }
    let env = std::env::var("CLAUDE_PROJECT_DIR").ok().filter(|v| !v.is_empty());
    let base = env.map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    crate::fs::abspath(&base)
}

/// Merged kb configuration, or `None` when the project has no `.qkb/` or no `kb.config.json`.
/// Old keys of v1 still work: `languages.reply` → `language`, `manager.solo` → `mode`.
pub fn load(root: &Path) -> Option<Map<String, Value>> {
    if !root.join(STATE_DIR).is_dir() || !root.join(CONFIG_FILE).is_file() {
        return None;
    }
    let cfg = config::load(root, Some(CONFIG_FILE), &kb_defaults(), &[], config::COMMON_FILE);
    let mut values = cfg.values.clone();
    let raw = config::read_json(&root.join(CONFIG_FILE)).0.unwrap_or_default();
    if cfg.source("language") == Some("default")
        && let Some(reply) = raw.get("languages").and_then(Value::as_object).and_then(|l| l.get("reply"))
        && config::valid("language", reply)
    {
        values.insert("language".into(), reply.clone());
    }
    if cfg.source("mode") == Some("default")
        && let Some(manager) = raw.get("manager").and_then(Value::as_object)
    {
        let solo = manager.get("solo") == Some(&Value::Bool(true));
        values.insert("mode".into(), Value::from(if solo { "solo" } else { "team" }));
    }
    Some(values)
}

/// The `hooks` settings over `HOOK_DEFAULTS` (only known keys); a bad `mode` → "on".
pub fn hooks_cfg(cfg: Option<&Map<String, Value>>) -> Map<String, Value> {
    let mut out = hook_defaults();
    if let Some(user) = cfg.and_then(|c| c.get("hooks")).and_then(Value::as_object) {
        for (k, v) in user {
            if out.contains_key(k) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    if !out.get("mode").and_then(Value::as_str).is_some_and(|m| MODES.contains(&m)) {
        out.insert("mode".into(), Value::from("on"));
    }
    out
}

/// True when this checkout is marked as the KB manager (team mode): `.qkb/local/kb-manager.json`.
pub fn is_manager(root: &Path) -> bool {
    root.join(STATE_DIR).join("local").join("kb-manager.json").is_file()
}

/// Absolute path of `manager_folder` (team mode, K-5), or `None` for the whole checkout.
pub fn manager_folder(root: &Path, cfg: Option<&Map<String, Value>>) -> Option<PathBuf> {
    let value = cfg?.get("manager_folder")?.as_str()?;
    let has_part = value.replace('\\', "/").split('/').any(|p| !p.is_empty() && p != ".");
    if !has_part {
        return None;
    }
    inside(root, value)
}

/// True when `path` (resolved) is `folder` or below it.
pub fn in_folder(path: &Path, folder: &Path) -> bool {
    let here = crate::fs::normcase(&crate::fs::realpath(path).to_string_lossy());
    let want = crate::fs::normcase(&folder.to_string_lossy());
    let sep = std::path::MAIN_SEPARATOR;
    here == want || here.starts_with(&format!("{}{sep}", want.trim_end_matches(sep)))
}

/// solo: always; team: only on the manager's checkout and, when `manager_folder` is set, only for a session
/// that works in that folder (`cwd` from the hook input, else the current directory; K-5).
pub fn can_write(root: &Path, cfg: Option<&Map<String, Value>>, cwd: Option<&str>) -> bool {
    if cfg.and_then(|c| c.get("mode")).and_then(Value::as_str) != Some("team") {
        return true;
    }
    if !is_manager(root) {
        return false;
    }
    match manager_folder(root, cfg) {
        None => true,
        Some(folder) => {
            let here = cwd.filter(|c| !c.is_empty()).map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
            in_folder(&here, &folder)
        }
    }
}

/// Repository-relative POSIX path, or `None` when outside the root (or empty input).
pub fn rel(root: &Path, path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let p = root.join(path);
    let norm = PathBuf::from(crate::fs::normpath(&p.to_string_lossy()));
    let r = crate::fs::relpath(&norm, root).ok()?.replace('\\', "/");
    if r == ".." || r.starts_with("../") {
        return None;
    }
    Some(if r == "." { String::new() } else { r })
}

/// True when `path_rel` is `prefix` or below it.
pub fn under(path_rel: Option<&str>, prefix: &str) -> bool {
    let prefix = prefix.replace('\\', "/");
    let prefix = prefix.trim_matches('/');
    path_rel.is_some_and(|p| !prefix.is_empty() && (p == prefix || p.starts_with(&format!("{prefix}/"))))
}

/// Absolute path of `rel` ("/" separators) when it resolves to itself below `root` (no link or junction on the
/// way, no "..", not absolute), else `None`.
pub fn inside(root: &Path, rel: &str) -> Option<PathBuf> {
    let norm = rel.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let absolute = Path::new(rel).is_absolute() || rel.starts_with('/') || rel.starts_with('\\');
    let drive = DRIVE.get().is_some_and(|r| r.match_start(rel).is_some());
    if parts.is_empty() || parts.contains(&"..") || absolute || drive {
        return None;
    }
    let base = crate::fs::realpath(root);
    let mut want = base.clone();
    for part in &parts {
        want.push(part);
        if crate::fs::is_link(&want) {
            return None;
        }
    }
    let real = crate::fs::normcase(&crate::fs::realpath(&want).to_string_lossy());
    if real != crate::fs::normcase(&want.to_string_lossy()) {
        return None;
    }
    Some(want)
}

/// Path of `.qkb/local/<name>` when it is safe to use (see `inside`), else `None`.
pub fn state_path(root: &Path, name: &str) -> Option<PathBuf> {
    inside(root, &format!("{STATE_DIR}/local/{name}"))
}

/// `read_json(path)`: the object, or an empty object for anything else (strict UTF-8, BOM refused).
pub fn read_json(path: Option<&Path>) -> Map<String, Value> {
    match path.map(pyjson::load_file) {
        Some(Ok(Value::Object(m))) => m,
        _ => Map::new(),
    }
}

/// Write text through a temporary file in the same folder and a rename; an existing link at `path` or at its
/// folder → `false`, nothing written. Errors → `false`.
pub fn write_text(path: Option<&Path>, text: &str) -> bool {
    let Some(path) = path else { return false };
    let Some(folder) = path.parent() else { return false };
    if std::fs::create_dir_all(folder).is_err() {
        return false;
    }
    if crate::fs::is_link(path) || crate::fs::is_link(folder) {
        return false;
    }
    crate::fs::atomic_write_with(path, text.as_bytes(), ".tmp-").is_ok()
}

/// `write_json(path, data)`: `json.dumps(data, ensure_ascii=False)` through `write_text`.
pub fn write_json(path: Option<&Path>, data: &Value) -> bool {
    write_text(path, &pyjson::dumps(data, pyjson::Opts::utf8()))
}

/// First line of the version file when the file is inside the project and the line looks like a version
/// (letters, digits, `. _ + -`; at most 32 characters), else "?".
pub fn kb_version(root: &Path, cfg: &Map<String, Value>) -> String {
    // str(cfg.get("version_file") or "kb/VERSION")
    let vf = match cfg.get("version_file") {
        Some(v) if pyjson::truthy(v) => v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned),
        _ => "kb/VERSION".into(),
    };
    let Some(path) = inside(root, &vf) else { return "?".into() };
    let Ok(text) = crate::fs::read_text(&path) else { return "?".into() };
    // f.readline(200): at most 200 characters of the first line
    let first: String = text.split_inclusive('\n').next().unwrap_or("").chars().take(200).collect();
    let value = crate::text::strip(&first);
    if VERSION_RE.get().is_some_and(|r| r.match_start(value).is_some()) { value.to_owned() } else { "?".into() }
}

/// The saved scope of `.qkb/local/scope.json`, if any.
pub fn saved_scope(root: &Path) -> Option<String> {
    let p = state_path(root, "scope.json");
    read_json(p.as_deref()).get("scope").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned)
}

/// `project_scopes` of the configuration: keys not starting with `_`, list values only.
pub fn project_scopes(cfg: Option<&Map<String, Value>>) -> Map<String, Value> {
    let Some(s) = cfg.and_then(|c| c.get("project_scopes")) else { return Map::new() };
    let Some(m) = s.as_object() else { return Map::new() };
    m.iter().filter(|(k, v)| !k.starts_with('_') && v.is_array()).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// The strings of a list setting; anything else (a single string included) → empty.
pub fn str_list(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default()
}

/// Compiled ID patterns of a list setting: at most 50, each at most 200 characters; bad ones are left out.
pub fn compile_patterns(patterns: Option<&Value>) -> Vec<crate::re::Re> {
    str_list(patterns)
        .into_iter()
        .take(MAX_PATTERNS)
        .filter(|p| !p.is_empty() && crate::text::len(p) <= MAX_PATTERN)
        .filter_map(|p| crate::re::Re::new(&format!(r"(?<![\w-]){p}(?![\w])"), 0).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statics_compile() {
        assert!(crate::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn kb_project() -> Result<(), crate::err::QErr> {
        let d = crate::fs::temp_dir("qlib-kb-")?;
        let root = crate::fs::realpath(&d);
        assert!(load(&root).is_none());
        std::fs::create_dir_all(root.join(".qkb/local"))?;
        std::fs::write(root.join(CONFIG_FILE), r#"{"languages": {"reply": "en"}, "manager": {"solo": false},
            "hooks": {"mode": "loud", "route": false, "x": 1}, "project_scopes": {"_c": [], "a": ["x"], "b": "y"}}"#)?;
        let cfg = load(&root).ok_or_else(|| crate::err::QErr::failed("no cfg"))?;
        assert_eq!(cfg.get("language").and_then(Value::as_str), Some("en"));
        assert_eq!(cfg.get("mode").and_then(Value::as_str), Some("team"));
        assert_eq!(cfg.get("kb_root").and_then(Value::as_str), Some("kb"));
        let h = hooks_cfg(Some(&cfg));
        assert_eq!(h.get("mode").and_then(Value::as_str), Some("on"));
        assert_eq!(h.get("route"), Some(&Value::Bool(false)));
        assert!(!h.contains_key("x"));
        assert_eq!(project_scopes(Some(&cfg)).keys().collect::<Vec<_>>(), ["a"]);
        assert!(!can_write(&root, Some(&cfg), None)); // team, not the manager
        std::fs::create_dir_all(root.join("kb"))?;
        std::fs::write(root.join("kb/VERSION"), "2026.12.21-06\nrest")?;
        assert_eq!(kb_version(&root, &cfg), "2026.12.21-06");
        std::fs::write(root.join("kb/VERSION"), "bad version!\n")?;
        assert_eq!(kb_version(&root, &cfg), "?");
        assert!(inside(&root, "../x").is_none());
        assert!(inside(&root, "C:/x").is_none());
        assert!(inside(&root, "").is_none());
        let sp = state_path(&root, "scope.json");
        assert!(write_json(sp.as_deref(), &crate::obj! {"scope" => "sub1"}));
        assert_eq!(saved_scope(&root), Some("sub1".to_string()));
        assert_eq!(rel(&root, "a/b/../c.md"), Some("a/c.md".to_string()));
        assert_eq!(rel(&root, "."), Some(String::new()));
        assert_eq!(rel(&root, "../x"), None);
        assert!(under(Some("kb/a.md"), "kb/"));
        assert!(!under(Some("kbx/a.md"), "kb"));
        assert!(!under(Some("kb"), ""));
        let pats = compile_patterns(Some(&Value::Array(vec![Value::from("DOC-\\d+"), Value::from("(")])));
        assert_eq!(pats.len(), 1);
        assert!(pats.first().is_some_and(|r| r.is_match("see DOC-12.") && !r.is_match("xDOC-12")));
        std::fs::remove_dir_all(&d)?;
        Ok(())
    }
}
