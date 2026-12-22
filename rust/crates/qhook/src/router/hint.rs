//! Item 10 `plugin-hint` (docs/03-commands.md § 6): the project holds a manifest file of a plugin that is not on; say so
//! once per session and plugin, with the one command that turns it on. New in 4.0.0, no Python source.
//!
//! The table "manifest file -> plugin", the commands and the line texts are data (`plugin-hint` and `lines` in
//! `auto.rules.json`). Project settings live in `.qkit.json`: `plugin_hint: {"enabled": false}` silences the item,
//! `auto_enable: true` turns the plugin on at SessionStart instead (plugin way only). That is the one write of the router
//! outside its state folder: `enabledPlugins` of `.claude/settings.local.json`, never over a key that says false.

use super::*;

pub const KEY: &str = "plugin-hint";
const CONFIG_KEY: &str = "plugin_hint";
const AUTO_ENABLE: &str = "auto_enable";
/// Entry of the session record: the plugin names already said.
const SAID: &str = "hinted";
const MARKETPLACE: &str = "qkit";
const LOCAL_SETTINGS: &str = "settings.local.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub plugin: &'static str,
    /// The manifest file that was found; a row of the table as it is written (`*.csproj` stays `*.csproj`).
    pub file: String,
}

#[cfg(not(test))]
fn table() -> &'static Value {
    jget(rules(), &[KEY, "rows"])
}

/// The tests bring their own rows; `shipped_rows_name_optional_plugins` reads the shipped ones.
#[cfg(test)]
fn table() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| {
        let rows = r#"[{"plugin": "q-lang", "manifest": ["Cargo.toml", "go.mod"]},
                       {"plugin": "q-stack", "manifest": ["package.json", "*.tf"]}]"#;
        pyjson::loads(rows).unwrap_or(Value::Null)
    })
}

/// Installed as copied folders? Then only `q setup` can add a plugin.
fn folder_way(project: &Path) -> bool {
    FOLDER_STATES.iter().any(|(folder, _)| project.join(folder).join(INSTALL_RECORD).is_file())
}

/// A file name, or `*.ext` for any file of the project root with that extension.
fn in_root(project: &Path, names: &OnceCell<Vec<String>>, manifest: &str) -> bool {
    match manifest.strip_prefix('*') {
        Some(ext) => names.get_or_init(|| list_dir(project)).iter().any(|n| ext_of(n) == ext),
        None => project.join(manifest).is_file(),
    }
}

/// Every row whose manifest file sits in the project root and whose plugin is not on, in the order of the table; then
/// q-stack when a row of its own table (`skill-hint`) fits.
fn matches(project: &Path, present: &BTreeSet<String>) -> Vec<Hint> {
    let rows = table().as_array().map_or(&[][..], Vec::as_slice);
    let names = OnceCell::new();
    let hit = |row: &'static Value| {
        let plugin = jget(row, &["plugin"]).as_str().filter(|p| !present.contains(*p))?;
        let file = strs(jget(row, &["manifest"])).into_iter().find(|f| in_root(project, &names, f))?;
        Some(Hint { plugin, file: file.to_owned() })
    };
    let mut found: Vec<Hint> = rows.iter().filter_map(hit).collect();
    if !present.contains(skills::STACK) && !found.iter().any(|h| h.plugin == skills::STACK) {
        let stack = skills::stack(project).into_iter().next();
        found.extend(stack.map(|s| Hint { plugin: skills::STACK, file: s.what }));
    }
    found
}

/// The first plugin to name that this session has not heard of yet.
pub fn next(project: &Path, present: &BTreeSet<String>, entry: &Obj) -> Option<Hint> {
    let said = strs(entry.get(SAID).unwrap_or(&NULL));
    matches(project, present).into_iter().find(|h| !said.contains(&h.plugin))
}

/// Fields of the line; `cmd` comes first because its text holds `{plugin}`.
pub fn fields(project: &Path, hint: Hint) -> Vec<(&'static str, String)> {
    let way = if folder_way(project) { "folder" } else { "plugin" };
    let cmd = jget(rules(), &[KEY, "commands", way]).as_str().unwrap_or("");
    vec![("cmd", cmd.to_owned()), ("plugin", hint.plugin.to_owned()), ("file", hint.file)]
}

/// Note in the session entry that these plugins were named.
pub fn record<'a>(entry: &mut Obj, plugins: impl IntoIterator<Item = &'a str>) {
    let mut said: Vec<String> = strs(entry.get(SAID).unwrap_or(&NULL)).into_iter().map(str::to_owned).collect();
    for p in plugins {
        if !said.iter().any(|s| s == p) {
            said.push(p.to_owned());
        }
    }
    entry.insert(SAID.into(), Value::from(said));
}

/// `sub_map` for the user's own files: None, not a replaced value, when the key holds something else than an object.
fn own_map<'a>(data: &'a mut Obj, key: &str) -> Option<&'a mut Obj> {
    data.entry(key.to_owned()).or_insert_with(|| Value::Object(Map::new())).as_object_mut()
}

// ---------------------------------------------------------------- project settings (.qkit.json)

/// Put the project switch of this item where `effective` reads the others: it lives in `.qkit.json`, not in `.claude/`.
pub fn overlay(project: &Path, switches: &mut Obj) -> Option<String> {
    if let Some(items) = switches.get_mut("items").and_then(Value::as_object_mut) {
        items.shift_remove(KEY);
    }
    let (data, warn) = config::read_json(&config::common_path(project, config::COMMON_FILE));
    let on = data.and_then(|d| d.get(CONFIG_KEY)?.get("enabled")?.as_bool());
    if let Some(on) = on
        && let Some(items) = sub_map(switches, "items")
    {
        items.insert(KEY.into(), Value::from(on));
    }
    warn
}

/// Off in `.qkit.json`?
pub fn is_off(project: &Path) -> bool {
    let data = config::read_json(&config::common_path(project, config::COMMON_FILE)).0.unwrap_or_default();
    data.get(CONFIG_KEY).and_then(|h| h.get("enabled")).and_then(Value::as_bool) == Some(false)
}

/// `q auto on|off plugin-hint --scope project`. The other keys stay; a broken file is never replaced.
pub fn set_project(project: &Path, on: bool) -> Result<(), QErr> {
    let path = config::common_path(project, config::COMMON_FILE);
    let (data, warn) = config::read_json(&path);
    if let Some(w) = warn {
        return Err(QErr::usage(format!("not written: {w}")));
    }
    let mut data = data.unwrap_or_default();
    let Some(hint) = own_map(&mut data, CONFIG_KEY) else {
        return Err(QErr::usage(format!("not written: {CONFIG_KEY} is not an object in {}", path.display())));
    };
    hint.insert("enabled".into(), Value::from(on));
    write_atomic(&path, &(pyjson::dumps(&Value::Object(data), Opts::utf8().indent(2)) + "\n"))
}

// ---------------------------------------------------------------- auto_enable

/// Plugins that a settings file of the user or the project turns off by name.
fn denied(project: &Path) -> BTreeSet<String> {
    let claude = project.join(".claude");
    let files = [claude_home().join("settings.json"), claude.join("settings.json"), claude.join(LOCAL_SETTINGS)];
    let mut out = BTreeSet::new();
    for path in files {
        let data = config::read_json(&path).0.unwrap_or_default();
        for (key, on) in data.get("enabledPlugins").and_then(Value::as_object).into_iter().flatten() {
            if on.as_bool() == Some(false) {
                out.insert(key.split('@').next().unwrap_or("").to_owned());
            }
        }
    }
    out
}

/// Turn the matching plugins on when the project asks for it; returns what was written ([] = nothing, remind instead).
pub fn auto_enable(project: &Path, present: &BTreeSet<String>) -> Vec<Hint> {
    let common = config::read_json(&config::common_path(project, config::COMMON_FILE)).0.unwrap_or_default();
    if common.get(AUTO_ENABLE).and_then(Value::as_bool) != Some(true) || folder_way(project) {
        return vec![];
    }
    let off = denied(project);
    let hits: Vec<Hint> = matches(project, present).into_iter().filter(|h| !off.contains(h.plugin)).collect();
    let path = project.join(".claude").join(LOCAL_SETTINGS);
    if hits.is_empty() || qfs::is_link(&path) {
        return vec![];
    }
    let (data, None) = config::read_json(&path) else { return vec![] }; // broken: leave it alone
    let mut data = data.unwrap_or_default();
    let Some(enabled) = own_map(&mut data, "enabledPlugins") else { return vec![] };
    for h in &hits {
        enabled.insert(format!("{}@{MARKETPLACE}", h.plugin), Value::from(true));
    }
    let body = pyjson::dumps(&Value::Object(data), Opts::utf8().indent(2)) + "\n";
    if write_atomic(&path, &body).is_ok() { hits } else { vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lab {
        top: PathBuf,
        project: PathBuf,
    }

    impl Drop for Lab {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.top);
        }
    }

    impl Lab {
        fn new(files: &[(&str, &str)]) -> Lab {
            let top = qfs::temp_dir("qhook-hint-").unwrap();
            let project = top.join("project");
            std::fs::create_dir_all(&project).unwrap();
            let lab = Lab { top, project };
            files.iter().for_each(|(rel, s)| lab.write(rel, s));
            lab
        }

        fn write(&self, rel: &str, s: &str) {
            let path = self.project.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, s).unwrap();
        }

        fn read(&self, rel: &str) -> String {
            std::fs::read_to_string(self.project.join(rel)).unwrap_or_default()
        }

        /// Files of the project, to prove that nothing was written.
        fn files(&self) -> Vec<String> {
            let mut out = list_dir(&self.project);
            out.extend(list_dir(&self.project.join(".claude")).into_iter().map(|n| format!(".claude/{n}")));
            out.sort();
            out
        }

        fn event(&self, extra: &[(&str, &str)]) -> String {
            let root = self.project.to_string_lossy();
            let base = [("session_id", "s1"), ("cwd", &root)];
            let data: Obj = base.iter().chain(extra).map(|(k, v)| ((*k).to_owned(), Value::from(*v))).collect();
            handle(&data, ROUTER, &root, false, Some(&self.top.join("state")))
        }

        fn start(&self, source: &str) -> String {
            self.event(&[("hook_event_name", "SessionStart"), ("source", source)])
        }

        fn say(&self, prompt: &str) -> String {
            self.event(&[("hook_event_name", "UserPromptSubmit"), ("prompt", prompt)])
        }

        fn said(&self) -> Vec<String> {
            let entry = Store::new(&self.project, Some(&self.top.join("state"))).session("s1");
            strs(entry.get(SAID).unwrap_or(&NULL)).into_iter().map(str::to_owned).collect()
        }
    }

    #[test]
    fn one_line_per_session_and_plugin() {
        let lab = Lab::new(&[("Cargo.toml", "")]);
        assert_eq!(lab.start("startup"), "");
        let line = lab.say("xin chào");
        assert!(line.contains("Cargo.toml") && line.contains("/plugin install q-lang@qkit"), "{line}");
        assert_eq!(lab.say("xin chào lần nữa"), "");
        lab.write("package.json", "{}");
        assert!(lab.say("thêm một câu").contains("q-stack"));
        assert_eq!(lab.say("câu cuối"), "");
        assert_eq!(lab.said(), ["q-lang", "q-stack"]);
        assert_eq!(lab.files(), ["Cargo.toml", "package.json"]);
    }

    #[test]
    fn an_extension_row_reads_the_root_only() {
        let lab = Lab::new(&[("modules/main.tf", ""), (".tf", "")]);
        lab.start("startup");
        assert_eq!(lab.say("xin chào"), "");
        lab.write("main.TF", "");
        let line = lab.say("xin chào lần nữa");
        assert!(line.contains("q-stack") && line.contains("*.tf"), "{line}");
    }

    /// `q-code` is a default plugin: its languages are item 11, not rows here (RS-18-design § 6).
    #[test]
    fn shipped_rows_name_optional_plugins() {
        let rows = jget(rules(), &[KEY, "rows"]).as_array().unwrap();
        let plugins: Vec<&str> = rows.iter().filter_map(|r| jget(r, &["plugin"]).as_str()).collect();
        assert_eq!(plugins, ["q-lang"], "q-stack has its own table: skill-hint");
        for row in rows {
            let files = strs(jget(row, &["manifest"]));
            assert!(!files.is_empty() && !files.iter().any(|f| ["Cargo.toml", "go.mod", "CMakeLists.txt"].contains(f)));
        }
    }

    #[test]
    fn a_smaller_number_goes_first_and_the_plugin_is_not_marked() {
        let lab = Lab::new(&[("Cargo.toml", "")]);
        lab.write(".claude/settings.json", r#"{"enabledPlugins": {"q-write@qkit": true}}"#);
        lab.start("startup");
        let line = lab.say("dịch giúp tôi tài liệu này sang tiếng Nhật");
        assert!(line.contains("/q-write:") && !line.contains("q-lang"), "{line}");
        assert!(lab.said().is_empty());
        assert!(lab.say("xin chào").contains("q-lang"));
    }

    #[test]
    fn silent_when_on_switched_off_or_in_a_sub_agent() {
        let lab = Lab::new(&[("go.mod", "")]);
        lab.write(".claude/settings.json", r#"{"enabledPlugins": {"q-lang@qkit": true}}"#);
        lab.start("startup");
        assert_eq!(lab.say("xin chào"), "");

        let lab = Lab::new(&[("go.mod", ""), (".qkit.json", r#"{"plugin_hint": {"enabled": false}}"#)]);
        lab.start("startup");
        assert_eq!(lab.say("xin chào"), "");

        let lab = Lab::new(&[("go.mod", "")]);
        let agent = [("hook_event_name", "UserPromptSubmit"), ("prompt", "xin chào"), ("agent_type", "Explore"), ("agent_id", "a1")];
        assert_eq!(lab.event(&agent), "");
        assert!(lab.said().is_empty());
    }

    #[test]
    fn folder_install_names_q_setup() {
        let lab = Lab::new(&[("Cargo.toml", ""), (".workflow/install-record.json", "{}")]);
        lab.write(".qkit.json", r#"{"auto_enable": true}"#);
        let before = lab.files();
        assert_eq!(lab.start("startup"), "");
        assert!(lab.say("xin chào").contains("q setup plan --target . --enable q-lang"));
        assert_eq!(lab.files(), before, "the folder way only reminds");
    }

    #[test]
    fn auto_enable_writes_once_and_says_so() {
        let lab = Lab::new(&[("Cargo.toml", ""), (".qkit.json", r#"{"language": "en", "auto_enable": true}"#)]);
        lab.write(".claude/settings.local.json", r#"{"model": "x", "enabledPlugins": {"a@b": false}, "z": 1}"#);
        let line = lab.start("startup");
        assert!(line.contains("q-lang") && line.contains("settings.local.json"), "{line}");
        let now = lab.read(".claude/settings.local.json");
        let data = pyjson::loads(&now).unwrap();
        assert_eq!(jget(&data, &["enabledPlugins", "q-lang@qkit"]).as_bool(), Some(true));
        assert_eq!(jget(&data, &["enabledPlugins", "a@b"]).as_bool(), Some(false));
        let keys: Vec<&String> = data.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "enabledPlugins", "z"]);
        assert_eq!(lab.say("hello"), "", "named at SessionStart already");
        assert_eq!(lab.start("clear"), "");
        assert_eq!(lab.read(".claude/settings.local.json"), now);
    }

    #[test]
    fn auto_enable_never_overrides_or_replaces() {
        for (file, text) in [
            (".claude/settings.json", r#"{"enabledPlugins": {"q-lang@qkit": false}}"#),
            (".claude/settings.local.json", r#"{"enabledPlugins": {"q-lang@other": false}}"#),
            (".claude/settings.local.json", "{ broken"),
            (".claude/settings.local.json", r#"{"enabledPlugins": ["q-flow@qkit"]}"#),
        ] {
            let lab = Lab::new(&[("Cargo.toml", ""), (".qkit.json", r#"{"auto_enable": true}"#), (file, text)]);
            let before = lab.files();
            assert_eq!(lab.start("startup"), "", "{text}");
            assert_eq!(lab.read(file), text);
            assert_eq!(lab.files(), before);
        }
        // anything but `true` is off
        for value in ["false", "1", "\"true\""] {
            let lab = Lab::new(&[("Cargo.toml", ""), (".qkit.json", &format!(r#"{{"auto_enable": {value}}}"#))]);
            assert_eq!(lab.start("startup"), "");
            assert_eq!(lab.files(), [".qkit.json", "Cargo.toml"]);
        }
    }

    #[test]
    fn the_project_switch_is_in_qkit_json() {
        let lab = Lab::new(&[(".qkit.json", r#"{"mode": "team", "plugin_hint": {"note": "x"}}"#)]);
        set_project(&lab.project, false).unwrap();
        assert!(is_off(&lab.project) && !effective(&lab.project).on(KEY));
        let data = pyjson::loads(&lab.read(".qkit.json")).unwrap();
        assert_eq!(jget(&data, &["mode"]).as_str(), Some("team"));
        assert_eq!(jget(&data, &["plugin_hint", "note"]).as_str(), Some("x"));
        set_project(&lab.project, true).unwrap();
        assert!(effective(&lab.project).on(KEY));
        assert_eq!(lab.files(), [".qkit.json"]);
        for broken in ["{", r#"{"plugin_hint": 1}"#] {
            lab.write(".qkit.json", broken);
            assert!(set_project(&lab.project, false).is_err());
            assert_eq!(lab.read(".qkit.json"), broken);
        }
    }

    #[test]
    fn lines_fit_in_160_characters() {
        for lang in ["vi", "en", "ja"] {
            for way in ["plugin", "folder"] {
                let cmd = jget(rules(), &[KEY, "commands", way]).as_str().unwrap();
                let fields = [("cmd", cmd), ("plugin", "q-stack"), ("file", "CMakeLists.txt")];
                for name in [KEY, "plugin-enabled"] {
                    let line = line_text(name, lang, &fields);
                    assert!(text::len(&line) <= 160 && !line.contains('{'), "{}: {line}", text::len(&line));
                }
            }
        }
    }
}
