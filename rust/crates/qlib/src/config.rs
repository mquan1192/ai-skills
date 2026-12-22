//! Port of shared/aiskills/config.py @f1b0be8fe8b9
//! Configuration loader shared by the plugins: plugin file → `.qkit.json` (old `.ai-skills.json`) → defaults.
//! Common keys `mode`, `language`, `approver`; other keys of the plugin file are returned unchanged.

use crate::pyjson::{self, Map, Value};
use crate::re::{StaticRe, flags};
use crate::text;
use crate::time::Clock;
use std::path::{Path, PathBuf};

pub const COMMON_FILE: &str = ".qkit.json";
/// Name before 3.1.0.
pub const OLD_COMMON_FILE: &str = ".ai-skills.json";
/// 4.0.0: "multi"; "team" = old name of multi.
pub const MODES: [&str; 3] = ["solo", "multi", "team"];
pub const FALLBACK_LANGUAGE: &str = "vi";
pub const LEGACY_LOG: &str = "legacy-keys.log";
/// The three common keys and their defaults, in Python's order.
pub const DEFAULTS: [(&str, &str); 3] = [("mode", "solo"), ("language", "auto"), ("approver", "user")];

// T-2: `_LANG` checks raw JSON values, which may end with "\n": Python's `$` accepts that, so PY_DOLLAR.
crate::re_static!(LANG, r"^(auto|[a-z]{2})$", flags::PY_DOLLAR);
crate::re_static!(VI_CHARS, "[\u{0103}\u{e2}\u{0111}\u{ea}\u{f4}\u{01a1}\u{01b0}\u{0102}\u{c2}\u{0110}\u{ca}\u{d4}\u{01a0}\u{01af}\u{1ea0}-\u{1ef9}]");
crate::re_static!(JA_CHARS, "[\u{3040}-\u{30ff}\u{4e00}-\u{9fff}\u{ff66}-\u{ff9f}]");
crate::re_static!(LATIN, "[A-Za-z]");
// T-2: both are matched on stripped values, which cannot end with "\n".
crate::re_static!(SKILL_NAME, r"^/?[A-Za-z0-9][A-Za-z0-9:_.-]{0,59}$");
crate::re_static!(EXT, r"^\.[a-z0-9]{1,8}$");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 6] {
    [&LANG, &VI_CHARS, &JA_CHARS, &LATIN, &SKILL_NAME, &EXT]
}

fn re_match(r: &StaticRe, s: &str) -> bool {
    r.get().is_some_and(|r| r.match_start(s).is_some())
}

fn re_search(r: &StaticRe, s: &str) -> bool {
    r.get().is_some_and(|r| r.is_match(s))
}

/// Merged configuration.
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Every key (common keys + the plugin's own keys), in Python's dict order.
    pub values: Map<String, Value>,
    /// key → "plugin" | "common" | "default" for the common keys.
    pub sources: Vec<(String, &'static str)>,
    /// Short English lines (bad value, unreadable file); the caller decides where they go.
    pub warnings: Vec<String>,
    /// (old key, new key) read from the plugin file.
    pub legacy: Vec<(String, String)>,
}

impl Config {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.values.get(key).and_then(Value::as_str)
    }
    pub fn source(&self, key: &str) -> Option<&'static str> {
        self.sources.iter().find(|(k, _)| k == key).map(|(_, s)| *s)
    }
}

fn base_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Python's exception class name for an I/O error (the text of `read_json`'s reason).
fn io_class(e: &std::io::Error) -> &'static str {
    match e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::IsADirectory => "IsADirectoryError",
        _ => "OSError",
    }
}

/// `(Some(dict), None)` for a JSON object; `(None, Some(reason))` otherwise; `(None, None)` when missing.
pub fn read_json(path: &Path) -> (Option<Map<String, Value>>, Option<String>) {
    if path.as_os_str().is_empty() || !path.is_file() {
        return (None, None);
    }
    let name = base_name(path);
    let raw = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return (None, Some(format!("cannot read {name}: {}", io_class(&e)))),
    };
    let b = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw);
    let Ok(s) = std::str::from_utf8(b) else {
        return (None, Some(format!("cannot read {name}: UnicodeDecodeError")));
    };
    match pyjson::loads(s) {
        Ok(Value::Object(m)) => (Some(m), None),
        Ok(_) => (None, Some(format!("{name} is not a JSON object"))),
        Err(_) => (None, Some(format!("cannot read {name}: JSONDecodeError"))),
    }
}

/// True when `value` is acceptable for a common key.
pub fn valid(key: &str, value: &Value) -> bool {
    match key {
        "mode" => value.as_str().is_some_and(|v| MODES.contains(&v)),
        "language" => value.as_str().is_some_and(|v| re_match(&LANG, v)),
        "approver" => value.as_str().is_some_and(|v| {
            let n = text::len(text::strip(v));
            n > 0 && n <= 64 && !v.contains('\n') && !v.contains('\r')
        }),
        _ => true,
    }
}

fn apply_legacy(data: Map<String, Value>, legacy_keys: &[(&str, &str)], cfg: &mut Config) -> Map<String, Value> {
    let mut data = data;
    for (old, new) in legacy_keys {
        if let Some(v) = data.get(*old).cloned() {
            if !data.contains_key(*new) {
                data.insert((*new).to_owned(), v);
            }
            data.shift_remove(*old);
            cfg.legacy.push(((*old).to_owned(), (*new).to_owned()));
        }
    }
    data
}

/// Path of the common file; the old name when only that one exists.
pub fn common_path(project_dir: &Path, common_file: &str) -> PathBuf {
    let path = project_dir.join(common_file);
    let old = project_dir.join(OLD_COMMON_FILE);
    if common_file == COMMON_FILE && !path.is_file() && old.is_file() {
        return old;
    }
    path
}

/// `load(project_dir, plugin_file, defaults, legacy_keys, common_file)`. `plugin_file` is absolute or relative to
/// `project_dir`; `defaults` are the plugin's extra defaults (never the three common ones).
pub fn load(
    project_dir: &Path,
    plugin_file: Option<&str>,
    defaults: &Map<String, Value>,
    legacy_keys: &[(&str, &str)],
    common_file: &str,
) -> Config {
    let mut cfg = Config::default();
    let is_common = |k: &str| DEFAULTS.iter().any(|(d, _)| *d == k);
    let mut base = Map::new();
    for (k, v) in DEFAULTS {
        base.insert(k.to_owned(), Value::from(v));
    }
    for (k, v) in defaults {
        if !is_common(k) {
            base.insert(k.clone(), v.clone());
        }
    }
    let mut plugin_data = Map::new();
    if let Some(pf) = plugin_file.filter(|p| !p.is_empty()) {
        let (data, error) = read_json(&project_dir.join(pf));
        if let Some(e) = error {
            cfg.warnings.push(e);
        }
        plugin_data = apply_legacy(data.unwrap_or_default(), legacy_keys, &mut cfg);
    }
    let (common_data, error) = read_json(&common_path(project_dir, common_file));
    if let Some(e) = error {
        cfg.warnings.push(e);
    }
    let common_data = common_data.unwrap_or_default();

    cfg.values = base;
    for (k, v) in &plugin_data {
        if !is_common(k) {
            cfg.values.insert(k.clone(), v.clone());
        }
    }
    for (key, default) in DEFAULTS {
        let mut chosen = Value::from(default);
        let mut source = "default";
        for (name, data) in [("plugin", &plugin_data), ("common", &common_data)] {
            let Some(v) = data.get(key) else { continue };
            if valid(key, v) {
                chosen = v.clone();
                source = name;
                break;
            }
            cfg.warnings.push(format!("ignored {key}={} from the {name} file", pyjson::repr(v)));
        }
        cfg.values.insert(key.to_owned(), chosen);
        cfg.sources.push((key.to_owned(), source));
    }
    cfg
}

/// `.writing-style/style.config.json` relative to the project.
pub const STYLE_FILE: [&str; 2] = [".writing-style", "style.config.json"];
/// Names before q-write: the router keeps its own.
pub const OLD_STYLE_SKILLS: [&str; 3] = ["writing-style", "q-writing-style", "q-doc-edit"];
pub const MAX_STYLE_ITEMS: usize = 200;

/// What the q-core router reads of the style file (K-9, 4.0.0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    pub prompt: bool,
    pub file: bool,
    /// "" or "/name".
    pub skill: String,
    pub keywords: Vec<String>,
    /// `None` = the router's list.
    pub extensions: Option<Vec<String>>,
    /// `None` = any folder.
    pub dirs: Option<Vec<String>>,
}

impl Default for Style {
    fn default() -> Self {
        Style { prompt: true, file: true, skill: String::new(), keywords: vec![], extensions: None, dirs: None }
    }
}

/// The non-empty stripped strings of a JSON list (each at most 100 characters before strip), at most `limit`;
/// `None` when `value` is not a list.
fn style_list(value: Option<&Value>, limit: usize) -> Option<Vec<String>> {
    let a = value?.as_array()?;
    Some(
        a.iter()
            .filter_map(Value::as_str)
            .filter(|v| !text::strip(v).is_empty() && text::len(v) <= 100)
            .map(|v| text::strip(v).to_owned())
            .take(limit)
            .collect(),
    )
}

/// `load_style(project_dir)`: a missing or broken file, or a key of a wrong type, keeps the default.
pub fn load_style(project_dir: &Path) -> Style {
    let mut out = Style::default();
    let (data, _why) = read_json(&project_dir.join(STYLE_FILE[0]).join(STYLE_FILE[1]));
    let Some(data) = data.filter(|d| !d.is_empty()) else { return out };
    if data.get("enabled") == Some(&Value::Bool(false)) {
        out.prompt = false;
        out.file = false;
    }
    if let Some(name) = data.get("skill_name").and_then(Value::as_str) {
        let n = text::strip(name);
        let bare = n.trim_start_matches('/');
        if re_match(&SKILL_NAME, n) && !OLD_STYLE_SKILLS.contains(&bare) {
            out.skill = format!("/{bare}");
        }
    }
    let empty = Map::new();
    let prompt = data.get("prompt_reminder").and_then(Value::as_object).unwrap_or(&empty);
    if prompt.get("enabled") == Some(&Value::Bool(false)) {
        out.prompt = false;
    }
    out.keywords = style_list(prompt.get("keywords"), MAX_STYLE_ITEMS).unwrap_or_default();
    let files = data.get("file_reminder").and_then(Value::as_object).unwrap_or(&empty);
    if files.get("enabled") == Some(&Value::Bool(false)) {
        out.file = false;
    }
    if let Some(exts) = style_list(files.get("extensions"), 50) {
        out.extensions = Some(exts.iter().map(|e| e.to_lowercase()).filter(|e| re_match(&EXT, e)).collect());
    }
    if let Some(dirs) = style_list(files.get("output_dirs"), 50) {
        out.dirs = Some(
            dirs.iter()
                .map(|x| x.replace('\\', "/").trim_matches('/').to_lowercase())
                .filter(|d| !d.is_empty())
                .collect(),
        );
    }
    out
}

/// True when the project-relative path `rel` is under one of the style folders (or there is no rule).
pub fn style_dir_ok(style: &Style, rel: &str) -> bool {
    let Some(dirs) = &style.dirs else { return true };
    let low = format!("/{}", rel.replace('\\', "/").to_lowercase());
    dirs.iter().any(|d| low.contains(&format!("/{d}/")))
}

/// "vi", "ja" or "en" from the characters of `text`; `None` when it cannot be told.
pub fn detect_language(s: &str) -> Option<&'static str> {
    if s.is_empty() {
        return None;
    }
    let s = text::nfc(s);
    if re_search(&VI_CHARS, &s) {
        Some("vi")
    } else if re_search(&JA_CHARS, &s) {
        Some("ja")
    } else if re_search(&LATIN, &s) {
        Some("en")
    } else {
        None
    }
}

/// Language code to answer in. "auto" follows `text`; unknown → "vi".
pub fn resolve_language(setting: Option<&str>, text: Option<&str>) -> String {
    if let Some(s) = setting.filter(|s| !s.is_empty() && *s != "auto" && re_match(&LANG, s)) {
        return s.to_owned();
    }
    text.and_then(detect_language).unwrap_or(FALLBACK_LANGUAGE).to_owned()
}

/// Append one line per old key that was read to `<state_dir>/legacy-keys.log`. Never fails.
pub fn log_legacy(state_dir: Option<&Path>, cfg: &Config, clock: &Clock) -> bool {
    let Some(dir) = state_dir.filter(|d| !d.as_os_str().is_empty()) else { return false };
    if cfg.legacy.is_empty() {
        return false;
    }
    let naive = clock.now_local();
    let stamp = naive.format("%Y-%m-%dT%H:%M:%S").to_string();
    if !dir.is_dir() && std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let mut lines = String::new();
    for (old, new) in &cfg.legacy {
        lines.push_str(&format!("{stamp} old key {old} read as {new}\n"));
    }
    // C-EOL-3: Python opened the log in text mode without newline=.
    crate::fs::append_text_native(&dir.join(LEGACY_LOG), &lines).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statics_compile() {
        assert!(crate::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn languages() {
        // Python: valid('language', 'vi\n') True; resolve_language('vi\n') 'vi\n' (T-2)
        assert!(valid("language", &Value::from("vi\n")));
        assert_eq!(resolve_language(Some("vi\n"), None), "vi\n");
        assert!(!valid("language", &Value::from("VI")));
        assert_eq!(detect_language("Tiếng Việt"), Some("vi"));
        assert_eq!(detect_language("日本"), Some("ja"));
        assert_eq!(detect_language("abc"), Some("en"));
        assert_eq!(detect_language("123"), None);
        assert_eq!(resolve_language(Some("auto"), Some("123")), "vi");
        assert!(valid("approver", &Value::from(" lead ")));
        assert!(!valid("approver", &Value::from("a\nb")));
        assert!(!valid("mode", &Value::Bool(true)));
    }

    #[test]
    fn load_order() -> Result<(), crate::err::QErr> {
        let d = crate::fs::temp_dir("qlib-cfg-")?;
        std::fs::write(d.join("kb.config.json"), r#"{"old_root": "x", "mode": "bad", "extra": 1}"#)?;
        std::fs::write(d.join(OLD_COMMON_FILE), "\u{feff}{\"mode\": \"team\", \"language\": \"en\"}")?;
        let mut defs = Map::new();
        defs.insert("kb_root".into(), Value::from("kb"));
        defs.insert("mode".into(), Value::from("ignored"));
        let c = load(&d, Some("kb.config.json"), &defs, &[("old_root", "kb_root")], COMMON_FILE);
        let keys: Vec<&String> = c.values.keys().collect();
        assert_eq!(keys, ["mode", "language", "approver", "kb_root", "extra"]);
        assert_eq!(c.get_str("kb_root"), Some("x"));
        assert_eq!(c.get_str("mode"), Some("team"));
        assert_eq!(c.source("mode"), Some("common"));
        assert_eq!(c.source("approver"), Some("default"));
        assert_eq!(c.warnings, vec!["ignored mode='bad' from the plugin file".to_string()]);
        assert_eq!(c.legacy, vec![("old_root".to_string(), "kb_root".to_string())]);
        std::fs::write(d.join(COMMON_FILE), "[1]")?;
        let c = load(&d, None, &Map::new(), &[], COMMON_FILE);
        assert_eq!(c.warnings, vec![".qkit.json is not a JSON object".to_string()]);
        let clock = Clock::fixed(crate::time::parse_at("2026-12-21T10:00:00").ok_or_else(|| crate::err::QErr::failed("t"))?);
        let c2 = load(&d, Some("kb.config.json"), &defs, &[("old_root", "kb_root")], COMMON_FILE);
        assert!(log_legacy(Some(&d.join("state")), &c2, &clock));
        let log = std::fs::read_to_string(d.join("state").join(LEGACY_LOG))?;
        assert!(log.starts_with("2026-12-21T10:00:00 old key old_root read as kb_root"));
        std::fs::remove_dir_all(&d)?;
        Ok(())
    }

    #[test]
    fn style() -> Result<(), crate::err::QErr> {
        let d = crate::fs::temp_dir("qlib-style-")?;
        std::fs::create_dir_all(d.join(".writing-style"))?;
        std::fs::write(
            d.join(".writing-style/style.config.json"),
            r#"{"skill_name": " /my-style ", "prompt_reminder": {"keywords": [" a ", "", 3]},
               "file_reminder": {"enabled": false, "extensions": [".MD", "bad"], "output_dirs": ["\\Out\\", "/"]}}"#,
        )?;
        let s = load_style(&d);
        assert_eq!(s.skill, "/my-style");
        assert_eq!(s.keywords, vec!["a"]);
        assert!(s.prompt && !s.file);
        assert_eq!(s.extensions, Some(vec![".md".to_string()]));
        assert_eq!(s.dirs, Some(vec!["out".to_string()]));
        assert!(style_dir_ok(&s, "docs\\Out\\x.md"));
        assert!(!style_dir_ok(&s, "output/x.md"));
        std::fs::remove_dir_all(&d)?;
        Ok(())
    }
}
