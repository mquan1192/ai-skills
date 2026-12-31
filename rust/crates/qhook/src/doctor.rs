//! Port of shared/aiskills/doctor.py @6cd75a55e283: `q doctor`, why a plugin hook stays silent and what is
//! installed. One line per check ("OK", "INFO", "WARN" or "FAIL" first), then one result line. Exit 1 only on a FAIL.
//!
//! Checks: config, install, copies, couple, dup (D1-D7), rename, team-old, schema, env, models, tasks, bash, mkt-path,
//! program, qkb-cmd, path, auto, router. Gone with Python: python, launcher, no-python, runtime, the Go router row. New: path
//! (another `q` first on PATH). Hook commands are known in both forms: `run-hook.sh kb_route.py` (3.x) and
//! `q hook kb-route` (4.0). Read-only, no network.

use crate::router::{self, ROUTER, jget, list_dir, py_str, strs};
use qlib::args::{self, Opt, Spec};
use qlib::config;
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::flags;
use qlib::{fs as qfs, hash, obj, out, re_static, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

type Obj = Map<String, Value>;

const COUPLINGS_JSON: &str = include_str!("data/couplings.json");
const RENAME_JSON: &str = include_str!("data/rename-map.json");
/// `<sha256>  <name>` of the version 1 hook scripts in the git history (LF line ends): workflow 1.1.1, KB 2.0.5 and
/// 2.1.0, writing style 1.2.0. No line for a name: D3 goes by the name alone.
const V1_HOOKS: &str = include_str!("data/sha-v1-hooks.txt");
const CONFIGS: [&str; 3] = [WORKFLOW_CONFIG, ".qkit.json", ".ai-skills.json"];
const RECORD: &str = "install-record.json";
const TEXT_SUFFIXES: [&str; 32] = [
    ".md", ".txt", ".json", ".jsonl", ".py", ".sh", ".ps1", ".psm1", ".bat", ".cmd", ".css", ".scss", ".html", ".htm",
    ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".vue", ".svg", ".xml", ".yml", ".yaml", ".toml", ".ini", ".cfg",
    ".csv", ".tsv", ".sql", ".rst",
];
/// Hook word of 4.0 -> hook script of 3.x (the names of couplings.json and rename-map.json).
const HOOK_SCRIPTS: [(&str, &str); 8] = [
    ("flow-clearguard", "flow_clearguard.py"),
    ("flow-context", "flow_context.py"),
    ("flow-donewatch", "flow_donewatch.py"),
    ("flow-turnlog", "flow_turnlog.py"),
    ("kb-guard", "kb_guard.py"),
    ("kb-route", "kb_route.py"),
    ("kb-session", "kb_session.py"),
    ("write-style-remind", "style_remind.py"),
];
/// Reminder hooks whose lines the router gives since 2.3.
const OLD_REMINDERS: [&str; 3] = ["flow_context.py", "kb_route.py", "style_remind.py"];
const AUTO_SCRIPT: &str = "auto.py";
const AUTO_TOP_KEYS: [&str; 5] = ["schema", "enabled", "session_line", "items", "chains"];
/// File names printed per row at most; the rest is counted.
const SHOW: usize = 3;
/// Versions that renamed or merged a skill without a redirect.
const RENAME_SINCE: [&str; 2] = ["2.3.0", "4.3.0"];
const RENAME_TEXTS: [&str; 4] = ["CLAUDE.md", "AGENTS.md", ".claude/settings.json", ".claude/settings.local.json"];

re_static!(SCRIPT_CALL, r#"(?<![A-Za-z0-9_-])([A-Za-z0-9_.-]+\.py)(?![A-Za-z0-9_])["']?(.*)$"#, flags::PY_DOLLAR);
// `q hook …`, and the 4.0 lines of hooks.json: `exec "$f" hook …` and `q-boot.sh --hook --then hook …`
re_static!(Q_CALL, r#"(?:^|[\s"'/])(?:q(?:\.exe)?|\$f|--then)["']?\s+hook\b([^;&|#\n]*)"#);
re_static!(REDIRECT, r"^disable-model-invocation:\s*true\s*$", flags::M);

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> [&'static qlib::re::StaticRe; 3] {
    [&SCRIPT_CALL, &Q_CALL, &REDIRECT]
}

struct Row {
    state: &'static str,
    check: &'static str,
    text: String,
}

fn row(state: &'static str, check: &'static str, text: impl Into<String>) -> Row {
    Row { state, check, text: text.into() }
}

// ---------------------------------------------------------------- small helpers

fn embedded(cell: &'static OnceLock<Value>, raw: &str) -> &'static Value {
    cell.get_or_init(|| pyjson::loads(raw).unwrap_or(Value::Null))
}

fn couplings() -> &'static Value {
    static C: OnceLock<Value> = OnceLock::new();
    embedded(&C, COUPLINGS_JSON)
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn read_json(path: &Path) -> Option<Obj> {
    config::read_json(path).0
}

/// A project file from its '/' path.
fn at(root: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s))
}

/// `os.path.isfile` and no link.
fn plain_file(path: &Path) -> bool {
    path.is_file() && !qfs::is_link(path)
}

fn sorted_dir(path: &Path) -> Vec<String> {
    let mut names = list_dir(path);
    names.sort();
    names
}

/// The first names in order, the rest counted.
fn names<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> String {
    let mut all: Vec<String> = items.into_iter().map(|s| s.as_ref().to_owned()).collect();
    all.sort();
    let more = all.len().saturating_sub(SHOW);
    all.truncate(SHOW);
    let tail = if more > 0 { format!(" (+{more} more)") } else { String::new() };
    all.join(", ") + &tail
}

/// Project-relative path with '/', or the path itself when it is outside.
fn short(root: &Path, path: &Path) -> String {
    match qfs::relpath(path, root) {
        Ok(rel) if !rel.starts_with("..") => rel.replace('\\', "/"),
        _ => path.to_string_lossy().into_owned(),
    }
}

/// Is `needle` in `s` with no neighbour that `before` / `after` refuse?
fn bounded(s: &str, needle: &str, before: impl Fn(char) -> bool, after: impl Fn(char) -> bool) -> bool {
    s.match_indices(needle).any(|(i, _)| {
        let (head, tail) = s.split_at(i);
        !head.chars().next_back().is_some_and(&before)
            && !tail.get(needle.len()..).and_then(|t| t.chars().next()).is_some_and(&after)
    })
}

/// SHA-256 as the installer records it: CRLF -> LF for a text file (text suffix, no NUL byte).
fn content_sha(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    if data.contains(&0) || !TEXT_SUFFIXES.contains(&router::ext_of(&path.to_string_lossy()).as_str()) {
        return Some(hash::sha256_hex(&data));
    }
    let mut lf = Vec::with_capacity(data.len());
    for (i, b) in data.iter().enumerate() {
        if *b != b'\r' || data.get(i + 1) != Some(&b'\n') {
            lf.push(*b);
        }
    }
    Some(hash::sha256_hex(&lf))
}

/// A file with the name of a version 1 hook whose content is none of the released ones: the project's own hook.
fn own_hook(path: &Path, name: &str) -> bool {
    own_hook_in(V1_HOOKS, path, name)
}

/// The same for a given list of `<sha256>  <name>` lines. No line for the name: false, D3 goes by the name.
fn own_hook_in(list: &str, path: &Path, name: &str) -> bool {
    let rows = list.lines().filter_map(|l| l.split_once("  "));
    let known: Vec<&str> = rows.filter(|(_, n)| n.trim() == name).map(|(sha, _)| sha).collect();
    !known.is_empty() && content_sha(path).is_some_and(|sha| !known.contains(&sha.as_str()))
}

fn version_tuple(v: Option<&Value>) -> Option<Vec<i64>> {
    let s = py_str(v);
    s.split('-').next()?.split('.').take(3).map(text::py_int).collect()
}

/// The command that repairs a folder install (dry run first) for a package name (q-kb, or kb in an old record). Only
/// three plugins have their own installer; the others go through the whole kit.
fn setup_fix(package: &str, option: &str) -> String {
    match package.strip_prefix("q-").unwrap_or(package) {
        p @ ("flow" | "kb" | "design") => format!("q setup plugin {p} --target .{option} (dry run), then --apply"),
        _ => "q setup plan --target . --way plugin (dry run), then q setup apply".to_owned(),
    }
}

// ---------------------------------------------------------------- install records and manifests

/// plugin name -> MANIFEST.json of the plugin folder and of the plugins next to it.
fn manifests(folder: Option<&Path>) -> BTreeMap<String, Obj> {
    let mut found = BTreeMap::new();
    let Some(folder) = folder else { return found };
    let next = folder.parent().map(|p| sorted_dir(p).into_iter().map(|n| p.join(n)).collect::<Vec<_>>());
    for path in std::iter::once(folder.to_path_buf()).chain(next.unwrap_or_default()) {
        let Some(data) = read_json(&path.join("MANIFEST.json")) else { continue };
        let name = data.get("plugin").and_then(Value::as_str).map(str::to_owned);
        if let Some(name) = name.filter(|_| data.get("files").is_some_and(Value::is_object)) {
            found.entry(name).or_insert(data);
        }
    }
    found
}

/// (state folder, record) of the install records in the project; None = not a JSON object.
fn records(root: &Path) -> Vec<(&'static str, Option<Obj>)> {
    let states = strs(jget(couplings(), &["state_dirs"])).into_iter();
    let files = states.map(|s| (s, root.join(s).join(RECORD))).filter(|(_, p)| plain_file(p));
    files.map(|(s, p)| (s, read_json(&p))).collect()
}

fn install_rows(root: &Path, plugin: Option<&Path>) -> Vec<Row> {
    let recs = records(root);
    if recs.is_empty() {
        let text = "no folder install in this project (plugin installs are checked by Claude Code)";
        return vec![row("OK", "install", text)];
    }
    let found = manifests(plugin);
    if found.is_empty() {
        let text = "no MANIFEST.json at hand: run this file from the plugin folder or pass --plugin <folder> to compare the \
                    installs";
        return vec![row("OK", "install", text)];
    }
    let mut rows = Vec::new();
    for (state, rec) in recs {
        let Some(rec) = rec else {
            let owner = jget(couplings(), &["plugins"]).as_object().into_iter().flatten();
            let owner = owner.filter(|(_, i)| jget(i, &["state"]).as_str() == Some(state)).map(|(n, _)| n.as_str()).next();
            let setup = owner.unwrap_or("<name>").trim_start_matches("q-");
            let text = format!(
                "{state}/{RECORD}: not valid JSON; run q setup plugin {setup} --target . (dry run) to see what it would do"
            );
            rows.push(row("FAIL", "install", text));
            continue;
        };
        let (package, have) = (py_str(rec.get("package")), py_str(rec.get("version")));
        let Some(manifest) = found.get(&package) else {
            let text = format!("{package} {have} in {state}/: plugin folder not at hand, version not compared");
            rows.push(row("OK", "install", text));
            continue;
        };
        let want = py_str(manifest.get("version"));
        let files: Vec<(&str, Option<&str>)> = arr(rec.get("files").unwrap_or(&Value::Null))
            .iter()
            .filter_map(|e| Some((jget(e, &["dest"]).as_str()?, jget(e, &["sha256"]).as_str())))
            .collect();
        let missing: Vec<&str> = files.iter().map(|f| f.0).filter(|d| !at(root, d).is_file()).collect();
        let setup = setup_fix(&package, "");
        let (mut state_word, mut text) = match (version_tuple(rec.get("version")), version_tuple(manifest.get("version"))) {
            (Some(old), Some(new)) if old < new => (
                "WARN",
                format!(
                    "{package} {have} in {state}/ is older than the plugin {want}: run {setup}"
                ),
            ),
            (Some(old), Some(new)) if old > new => (
                "WARN",
                format!(
                    "{package} {have} in {state}/ is newer than this plugin folder {want}: update the plugin or run the \
                     doctor of the newer one"
                ),
            ),
            _ => ("OK", format!("{package} {have} in {state}/ = plugin {want}")),
        };
        if !missing.is_empty() {
            state_word = "WARN";
            let n = missing.len();
            text += &format!("; {n} installed file(s) missing: {} (run the installer again)", names(missing));
        }
        rows.push(row(state_word, "install", text));
        rows.extend(copies_rows(root, &package, &files, manifest));
    }
    rows
}

/// Scripts the installer wrote that are unchanged since then but match no file of the plugin version at hand.
fn copies_rows(root: &Path, package: &str, files: &[(&str, Option<&str>)], manifest: &Obj) -> Vec<Row> {
    let known = manifest.get("files").and_then(Value::as_object).into_iter().flatten();
    let known: BTreeSet<&str> = known.filter_map(|(_, e)| jget(e, &["sha256"]).as_str()).collect();
    let (mut stale, mut changed) = (Vec::new(), Vec::new());
    for (dest, recorded) in files {
        if ![".py", ".sh"].iter().any(|s| dest.to_lowercase().ends_with(s)) {
            continue;
        }
        let Some(sha) = content_sha(&at(root, dest)) else { continue };
        if Some(sha.as_str()) != *recorded {
            changed.push(*dest);
        } else if !known.contains(sha.as_str()) {
            stale.push(*dest);
        }
    }
    let mut rows = vec![if stale.is_empty() {
        row("OK", "copies", format!("{package}: installed scripts match the plugin"))
    } else {
        let (n, list) = (stale.len(), names(stale));
        let setup = setup_fix(package, "");
        let text = format!("{package}: {n} script(s) copied from an older plugin version: {list}; run {setup}");
        row("WARN", "copies", text)
    }];
    if !changed.is_empty() {
        let (n, list) = (changed.len(), names(changed));
        let text = format!(
            "{package}: {n} script(s) changed in the project since the install; the installer keeps them and puts its \
             version in pending/: {list}"
        );
        rows.push(row("INFO", "copies", text));
    }
    rows
}

// ---------------------------------------------------------------- settings files

/// The project, the local and the user settings file.
fn settings_files(root: &Path) -> [PathBuf; 3] {
    let claude = root.join(".claude");
    [claude.join("settings.json"), claude.join("settings.local.json"), router::claude_home().join("settings.json")]
}

/// (key, on) of enabledPlugins in one settings file.
fn enabled_in(path: &Path) -> Vec<(String, Option<bool>)> {
    let data = read_json(path).unwrap_or_default();
    let map = data.get("enabledPlugins").and_then(Value::as_object);
    map.into_iter().flatten().map(|(k, v)| (k.clone(), v.as_bool())).collect()
}

fn plugin_name(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}

/// Plugins synced from claude.ai that are on for this project.
fn synced(root: &Path) -> BTreeSet<String> {
    let [project, local, user] = settings_files(root);
    router::synced_plugins(&router::claude_home(), &[user, project, local])
}

/// plugin name -> settings file, for every plugin switched on in any settings file or synced from claude.ai.
pub fn enabled_plugins(root: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for name in synced(root) {
        found.insert(name, "synced from claude.ai".to_owned());
    }
    for path in settings_files(root) {
        for (key, _) in enabled_in(&path).iter().filter(|(k, on)| *on == Some(true) && !k.ends_with(router::SYNCED)) {
            found.entry(plugin_name(key).to_owned()).or_insert_with(|| short(root, &path));
        }
    }
    found
}

/// (event, command) of a "hooks" object.
pub fn commands_of(hooks: &Value) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (event, groups) in hooks.as_object().into_iter().flatten() {
        for hook in arr(groups).iter().flat_map(|g| arr(jget(g, &["hooks"]))) {
            if let Some(command) = jget(hook, &["command"]).as_str() {
                found.push((event.clone(), command.to_owned()));
            }
        }
    }
    found
}

/// One registered hook command.
struct Hook {
    place: String,
    event: String,
    command: String,
}

impl Hook {
    fn at(&self) -> String {
        format!("{} ({})", self.place, self.event)
    }
}

fn hooks_in(file: &Path, place: &str) -> Vec<Hook> {
    let data = Value::Object(read_json(file).unwrap_or_default());
    let all = commands_of(jget(&data, &["hooks"])).into_iter();
    all.map(|(event, command)| Hook { place: place.to_owned(), event, command }).collect()
}

fn hook_commands(root: &Path) -> Vec<Hook> {
    settings_files(root).iter().flat_map(|p| hooks_in(p, &short(root, p))).collect()
}

/// The hooks of hooks/hooks.json of the enabled plugins in the plugin folder's parent.
fn plugin_hooks(plugin: Option<&Path>, enabled: &BTreeMap<String, String>) -> Vec<Hook> {
    let Some(parent) = plugin.and_then(Path::parent) else { return Vec::new() };
    let mut found = Vec::new();
    for dir in sorted_dir(parent) {
        let folder = parent.join(&dir);
        let meta = read_json(&folder.join("MANIFEST.json")).unwrap_or_default();
        let name = meta.get("plugin").and_then(Value::as_str).unwrap_or(&dir);
        if enabled.contains_key(name) {
            found.extend(hooks_in(&folder.join("hooks").join("hooks.json"), &format!("plugin {name} hooks.json")));
        }
    }
    found
}

/// What a hook command runs.
#[derive(Debug, PartialEq)]
struct Call {
    /// Hook script under its 3.x name; the router is auto.py.
    script: String,
    args: String,
    /// The words to show for it: the script, or `q hook kb-route`.
    label: String,
}

fn words(s: &str) -> Vec<String> {
    s.replace(['"', '\''], " ").split_whitespace().map(str::to_owned).collect()
}

/// `run-hook.sh auto.py hook --plugin q-core` and `…/bin/q.exe hook --plugin q-core` are one call.
fn script_call(command: &str) -> Option<Call> {
    let command = command.replace('\\', "/");
    if let Some(m) = Q_CALL.get()?.search(&command) {
        let mut rest = words(m.group_str(1));
        let named = HOOK_SCRIPTS.iter().find(|(n, _)| rest.first().is_some_and(|w| w == n));
        let Some((name, script)) = named else {
            rest.insert(0, "hook".to_owned());
            return Some(Call { script: AUTO_SCRIPT.into(), args: rest.join(" "), label: "q".into() });
        };
        rest.remove(0);
        return Some(Call { script: (*script).into(), args: rest.join(" "), label: format!("q hook {name}") });
    }
    let m = SCRIPT_CALL.get()?.search(&command)?;
    let script = m.group_str(1).to_owned();
    let label = if script == AUTO_SCRIPT { "q auto".to_owned() } else { script.clone() };
    Some(Call { script, args: words(m.group_str(2)).join(" "), label })
}

/// Does the command run this hook script? turnlog.py is not flow_turnlog.py.
fn names_file(command: &str, script: &str) -> bool {
    let name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    bounded(command, script, |c| name(c) || c == '.' || c == '-', name)
        || script_call(command).is_some_and(|c| c.script == script)
}

// ---------------------------------------------------------------- couplings

/// plugin name -> how it was found: enabledPlugins read far to near (the nearest scope that names a plugin decides),
/// folder installs and install records.
fn present_plugins(root: &Path) -> BTreeMap<String, String> {
    let plugins = jget(couplings(), &["plugins"]).as_object();
    let [project, local, user] = settings_files(root);
    let mut state = BTreeMap::new();
    for (key, on) in [user, project, local].iter().flat_map(|p| enabled_in(p)) {
        let known = !key.ends_with(router::SYNCED) && plugins.is_some_and(|p| p.contains_key(plugin_name(&key)));
        if let Some(on) = on.filter(|_| known) {
            state.insert(plugin_name(&key).to_owned(), on);
        }
    }
    for name in synced(root).into_iter().filter(|n| plugins.is_some_and(|p| p.contains_key(n))) {
        state.insert(name, true);
    }
    let on = state.into_iter().filter(|(_, on)| *on);
    let mut found: BTreeMap<String, String> = on.map(|(n, _)| (n, "plugin enabled".to_owned())).collect();
    for (name, info) in plugins.into_iter().flatten() {
        for folder in strs(jget(info, &["skills"])) {
            if root.join(".claude").join("skills").join(folder).join("SKILL.md").is_file() {
                found.entry(name.clone()).or_insert_with(|| format!("folder install .claude/skills/{folder}/"));
            }
        }
        if let Some(state) = jget(info, &["state"]).as_str().filter(|s| root.join(s).join(RECORD).is_file()) {
            found.entry(name.clone()).or_insert_with(|| format!("install record {state}/"));
        }
    }
    found
}

fn couple_rows(root: &Path) -> Vec<Row> {
    let have = present_plugins(root);
    let mut rows = Vec::new();
    for link in arr(jget(couplings(), &["links"])) {
        let get = |k: &str| jget(link, &[k]).as_str().unwrap_or("");
        let (src, dst) = (get("from"), get("to"));
        let plugin = |s: &str| s.split(':').next().unwrap_or("").to_owned();
        if !have.contains_key(&plugin(src)) {
            continue;
        }
        let text = match have.get(&plugin(dst)) {
            Some(how) => format!("{src} -> {dst}: in effect ({how}; {})", get("step")),
            None => format!("{src} -> {dst}: not in effect, {}", get("without")),
        };
        rows.push(row("INFO", "couple", text));
    }
    if rows.is_empty() {
        rows.push(row("INFO", "couple", "no plugin of a coupling found in this project"));
    }
    rows
}

// ---------------------------------------------------------------- duplicates (D1-D8)

/// One row of rename-map.json.
struct Rename {
    kind: &'static str,
    package: &'static str,
    old: &'static str,
    new: Option<&'static str>,
    /// The part of the new skill that the old one became; empty = the whole skill.
    mode: &'static str,
    since: &'static str,
}

fn renames() -> Vec<Rename> {
    static R: OnceLock<Value> = OnceLock::new();
    let entries = arr(jget(embedded(&R, RENAME_JSON), &["entries"]));
    let one = |e: &'static Value| {
        let get = |k: &str| jget(e, &[k]).as_str();
        let text = |k: &str| get(k).unwrap_or("");
        Some(Rename { kind: text("kind"), package: text("package"), old: get("old")?, new: get("new"), mode: text("mode"), since: text("since") })
    };
    entries.iter().filter_map(one).collect()
}

/// A redirect skill has `disable-model-invocation: true` in its front matter.
fn is_redirect(skill_md: &Path) -> bool {
    let Ok(raw) = std::fs::read(skill_md) else { return false };
    let all = String::from_utf8_lossy(&raw);
    let all = qfs::universal_newlines(all.trim_start_matches('\u{feff}'));
    let Some(body) = text::slice(&all, 0, Some(4096)).strip_prefix("---") else { return false };
    let front = body.split("\n---").next().unwrap_or("");
    REDIRECT.get().is_some_and(|r| r.is_match(front))
}

/// hook script -> version in the install record of the state folder of the plugin that owns it.
fn folder_versions(root: &Path) -> BTreeMap<&'static str, String> {
    let recs = records(root);
    let mut found = BTreeMap::new();
    for (_, info) in jget(couplings(), &["plugins"]).as_object().into_iter().flatten() {
        let state = jget(info, &["state"]).as_str();
        let rec = recs.iter().find(|(s, _)| Some(*s) == state).and_then(|(_, r)| r.as_ref());
        let version = rec.and_then(|r| r.get("version")).and_then(Value::as_str).filter(|v| !v.is_empty());
        if let Some(version) = version {
            found.extend(strs(jget(info, &["hooks"])).into_iter().map(|h| (h, version.to_owned())));
        }
    }
    found
}

/// D5 (one hook registered twice) and D6 (a reminder hook next to the router). Scripts in `skip` have their D4 line.
fn twice_rows(hooks: &[Hook], skip: &BTreeSet<&str>, versions: &BTreeMap<&str, String>) -> Vec<Row> {
    let mut seen: BTreeMap<(&str, String, String), (String, Vec<&str>)> = BTreeMap::new();
    for h in hooks {
        if let Some(c) = script_call(&h.command).filter(|c| !skip.contains(c.script.as_str())) {
            let slot = seen.entry((&h.event, c.script, c.args)).or_insert_with(|| (c.label, Vec::new()));
            slot.1.push(&h.place);
        }
    }
    let mut rows = Vec::new();
    for ((event, _, args), (label, places)) in &seen {
        if places.len() < 2 {
            continue;
        }
        let unique: BTreeSet<&str> = places.iter().copied().collect();
        let list = match places.first() {
            Some(p) if unique.len() == 1 => format!("{p} ({} times)", places.len()),
            _ => names(unique),
        };
        let gap = if args.is_empty() { "" } else { " " };
        let text = format!("D5 {label}{gap}{args} runs twice on {event}: registered in {list}; keep one of the lines");
        rows.push(row("WARN", "dup", text));
    }
    if seen.keys().any(|(_, script, _)| script == AUTO_SCRIPT) {
        let old = || seen.iter().filter(|((_, s, _), _)| OLD_REMINDERS.contains(&s.as_str()));
        let scripts: BTreeMap<&str, &str> = old().map(|((_, s, _), (l, _))| (s.as_str(), l.as_str())).collect();
        if !scripts.is_empty() {
            let label = |(s, l): (&&str, &&str)| match versions.get(*s) {
                Some(v) => format!("{l} (folder install {v})"),
                None => (*l).to_owned(),
            };
            let labels: Vec<String> = scripts.iter().map(label).collect();
            let (s, is) = if scripts.len() > 1 { ("s", "are") } else { ("", "is") };
            let places: BTreeSet<&str> = old().flat_map(|(_, (_, p))| p.iter().copied()).collect();
            let text = format!(
                "D6 reminder hook{s} {} {is} registered next to q auto ({}): q auto gives the same reminders since 2.3, so \
                 each one comes twice. Keep one way: q setup plan --target . --way plugin (drops the folder hooks) or --way \
                 folder (switches the plugin keys off), or remove those lines by hand",
                labels.join(", "),
                names(places)
            );
            rows.push(row("WARN", "dup", text));
        }
    }
    rows
}

fn dup_rows(root: &Path, plugin: Option<&Path>) -> Vec<Row> {
    let mut rows = Vec::new();
    let entries = renames();
    let enabled = enabled_plugins(root);
    let mut commands = hook_commands(root);
    let skills = root.join(".claude").join("skills");
    let mut redirects = Vec::new();
    // 2.3 and 4.3 renames: check "rename"; 3.0 rows: the installer
    for e in entries.iter().filter(|e| e.kind == "skill" && e.since.is_empty()) {
        let md = skills.join(e.old).join("SKILL.md");
        if !md.is_file() {
            continue;
        }
        if is_redirect(&md) {
            redirects.push(e.old);
            continue;
        }
        let text = format!(
            "D1 .claude/skills/{}/ is the old skill, not a redirect, next to {}: run {}",
            e.old,
            e.new.unwrap_or("None"),
            setup_fix(e.package, "")
        );
        rows.push(row("WARN", "dup", text));
    }
    if !redirects.is_empty() {
        let text = format!(
            "{} redirect skill(s) under old names (kept on purpose until 3.0.0): {}; remove them with q setup \
             migrate --target . --drop-redirects (dry run), then --apply",
            redirects.len(),
            names(redirects)
        );
        rows.push(row("INFO", "dup", text));
    }
    let plugins = jget(couplings(), &["plugins"]).as_object();
    let mut owners: Vec<(&String, &Value)> = plugins.into_iter().flatten().collect();
    owners.sort_by(|a, b| a.0.cmp(b.0));
    for (name, info) in &owners {
        let Some(file) = enabled.get(*name) else { continue };
        let folders = strs(jget(info, &["skills"])).into_iter().filter(|f| skills.join(f).join("SKILL.md").is_file());
        let folders: Vec<&str> = folders.collect();
        if !folders.is_empty() {
            let text = format!(
                "D2 {name} is enabled as a plugin ({file}) and installed as folders (.claude/skills/: {}): each skill \
                 loads twice. Keep one: {}; or /plugin uninstall {name}",
                names(folders),
                setup_fix(name, " --uninstall")
            );
            rows.push(row("WARN", "dup", text));
        }
    }
    for e in entries.iter().filter(|e| e.kind == "hook") {
        let file = root.join(".claude").join("hooks").join(e.old);
        if file.is_file() && own_hook(&file, e.old) {
            let text = format!(
                "D3 .claude/hooks/{} has the name of a version 1 hook, but not the content of a released one: taken as \
                 this project's own hook; nothing to do",
                e.old
            );
            rows.push(row("INFO", "dup", text));
            continue;
        }
        let mut places = Vec::new();
        if file.is_file() {
            places.push(format!(".claude/hooks/{}", e.old));
        }
        let lines: BTreeSet<String> = commands.iter().filter(|h| names_file(&h.command, e.old)).map(Hook::at).collect();
        places.extend(lines);
        if places.is_empty() {
            continue;
        }
        let twice = if enabled.contains_key(e.package) && e.new.is_some() {
            format!(" (plugin {} is enabled too: the same step runs twice)", e.package)
        } else {
            String::new()
        };
        let text = format!(
            "D3 old hook {} still there: {}{twice}; run {}, or remove the lines by hand",
            e.old,
            names(places),
            setup_fix(e.package, "")
        );
        rows.push(row("WARN", "dup", text));
    }
    let mut d4 = BTreeSet::new();
    for (name, info) in owners.iter().filter(|(n, _)| enabled.contains_key(*n)) {
        for script in strs(jget(info, &["hooks"])) {
            let hits: Vec<&Hook> = commands.iter().filter(|h| names_file(&h.command, script)).collect();
            let Some(first) = hits.first() else { continue };
            d4.insert(script);
            let label = script_call(&first.command).map_or_else(|| script.to_owned(), |c| c.label);
            let places: BTreeSet<String> = hits.iter().map(|h| h.at()).collect();
            let text = format!(
                "D4 {label} runs twice: plugin {name} registers it and so does {}; remove that line (or keep the folder \
                 install and disable the plugin)",
                names(places)
            );
            rows.push(row("WARN", "dup", text));
        }
    }
    commands.extend(plugin_hooks(plugin, &enabled));
    rows.extend(twice_rows(&commands, &d4, &folder_versions(root)));
    rows.extend(market_rows(root));
    rows.extend(synced_row(root));
    if !rows.iter().any(|r| r.state == "WARN") {
        rows.insert(0, row("OK", "dup", "no skill or hook installed twice"));
    }
    rows
}

/// D7: keys of both marketplaces switched on: `<plugin>@ai-skills` next to `<plugin>@qkit`.
fn market_rows(root: &Path) -> Option<Row> {
    let (mut old, mut new) = (Vec::new(), 0);
    for path in settings_files(root) {
        for (key, _) in enabled_in(&path).iter().filter(|(_, on)| *on == Some(true)) {
            if key.ends_with("@ai-skills") {
                old.push(format!("{key} ({})", short(root, &path)));
            } else if key.ends_with("@qkit") {
                new += 1;
            }
        }
    }
    if old.is_empty() || new == 0 {
        return None;
    }
    old.sort();
    let text = format!(
        "D7 plugins of both marketplaces are enabled: {} next to {new} @qkit key(s); skills and reminders may run twice. Run \
         q setup plan --target <project> of the Q Kit folder (a dry run; apply writes, with a backup). If it stops or has \
         nothing to do, set the @ai-skills key(s) above to false in the files named. Do not remove a marketplace by hand: \
         that deletes the options and data of its plugins in every project",
        old.join(", ")
    );
    Some(row("WARN", "dup", text))
}

/// D8: one plugin on twice, from the marketplace and synced from claude.ai: its skills and hooks load twice.
fn synced_row(root: &Path) -> Option<Row> {
    let mut on = BTreeMap::new();
    let [project, local, user] = settings_files(root);
    for (key, value) in [user, project, local].iter().flat_map(|p| enabled_in(p)) {
        if let (Some(name), Some(value)) = (key.strip_suffix("@qkit"), value) {
            on.insert(name.to_owned(), value);
        }
    }
    let twice: Vec<String> = synced(root).into_iter().filter(|n| on.get(n) == Some(&true)).collect();
    if twice.is_empty() {
        return None;
    }
    let text = format!(
        "D8 on twice, from the marketplace (@qkit) and synced from claude.ai (@synced): {}; keep one: claude plugin \
         disable <name>@synced, or claude plugin disable <name>@qkit",
        names(twice)
    );
    Some(row("WARN", "dup", text))
}

// ---------------------------------------------------------------- renamed skills (2.3, 4.3)

/// An old skill name still used in the project, then the table old -> new.
fn rename_rows(root: &Path) -> Vec<Row> {
    let table = renames().into_iter().filter(|e| e.kind == "skill" && RENAME_SINCE.contains(&e.since));
    let table: Vec<(Rename, &str)> = table.filter_map(|e| e.new.map(|n| (e, n))).collect();
    let mut found = BTreeSet::new();
    for (e, new) in &table {
        let own = e.old == e.package || e.old.strip_prefix(e.package).is_some_and(|r| r.starts_with('-'));
        let old_dir = if own { e.old.to_owned() } else { format!("{}-{}", e.package, e.old) };
        let md = root.join(".claude").join("skills").join(&old_dir).join("SKILL.md");
        if old_dir != new.replacen(':', "-", 1) && md.is_file() && !is_redirect(&md) {
            found.insert(format!(".claude/skills/{old_dir}/"));
        }
    }
    let rules = sorted_dir(&at(root, ".claude/rules")).into_iter().filter(|n| n.ends_with(".md"));
    let texts = RENAME_TEXTS.iter().map(|s| (*s).to_owned()).chain(rules.map(|n| format!(".claude/rules/{n}")));
    let edge = |c: char| c == '-' || router::is_word(c);
    for rel in texts {
        let path = at(root, &rel);
        let Some(raw) = std::fs::read(&path).ok().filter(|_| plain_file(&path)) else { continue };
        let s = String::from_utf8_lossy(&raw);
        if table.iter().any(|(e, _)| bounded(&s, &format!("{}:{}", e.package, e.old), edge, edge)) {
            found.insert(rel);
        }
    }
    if found.is_empty() {
        return vec![row("OK", "rename", "no skill name that 2.3 or 4.3 changed is still in use")];
    }
    let text = format!(
        "old skill names still in use (there is no redirect, the old name no longer works): {}; change them to the new \
         names below",
        names(found)
    );
    let table = table.iter().map(|(e, new)| {
        row("INFO", "rename", text::rstrip(&format!("{}:{} -> {new} {}", e.package, e.old, e.mode)).to_owned())
    });
    std::iter::once(row("WARN", "rename", text)).chain(table).collect()
}

// ---------------------------------------------------------------- 4.0.0 checks

const WORKFLOW_CONFIG: &str = ".workflow/workflow.config.json";
/// Folders of the old role protocol.
const OLD_TEAM_SKILLS: [&str; 4] = ["team", "lead", "flow-team", "flow-lead"];
const SCHEMA: i64 = 3;
const MAX_WAITING_DAYS: f64 = 7.0;
const DAY: f64 = 86400.0;
const FIX_CONFIG: &str = "q setup config --target . (dry run), then --apply";

/// A project path from a config value; an absolute, escaping or non-string value falls back to `default`.
fn inside(root: &Path, value: &Value, default: &str) -> PathBuf {
    let rel = value.as_str().map(|s| s.replace('\\', "/"));
    let safe = |s: &String| {
        !s.is_empty() && !s.starts_with('/') && !Path::new(s).is_absolute() && !s.split('/').any(|p| p == ".." || p.contains(':'))
    };
    at(root, &rel.filter(safe).unwrap_or_else(|| default.to_owned()))
}

fn number(v: &Value, default: f64) -> f64 {
    v.as_f64().filter(|n| *n > 0.0).unwrap_or(default)
}

/// Seconds since the epoch (UTC) of an ISO date or date-time.
fn parse_time(v: &Value) -> Option<f64> {
    let s = v.as_str().filter(|s| text::len(s) >= 10)?;
    let formats = [("%Y-%m-%dT%H:%M:%S", 19), ("%Y-%m-%d %H:%M:%S", 19), ("%Y-%m-%d", 10)];
    let hit = formats.iter().find_map(|(f, n)| qlib::time::strptime(text::slice(s, 0, Some(*n)), f))?;
    Some(hit.naive.and_utc().timestamp() as f64)
}

/// Nothing of the old role protocol is left.
fn team_old_row(root: &Path, cfg: Option<&Value>) -> Row {
    let folder = |n: &&&str| root.join(".claude").join("skills").join(n).join("SKILL.md").is_file();
    let mut found: Vec<String> = OLD_TEAM_SKILLS.iter().filter(folder).map(|n| format!(".claude/skills/{n}/")).collect();
    if cfg.is_some_and(|c| jget(c, &["mode"]).as_str() == Some("team")) {
        found.push(format!("{WORKFLOW_CONFIG}: mode team"));
    }
    if cfg.is_some_and(|c| jget(c, &["team"]).is_object()) {
        found.push(format!("{WORKFLOW_CONFIG}: team.* group"));
    }
    if found.is_empty() {
        return row("OK", "team-old", "no team / lead skill folder, no mode team or team.* group");
    }
    let text = format!(
        "the old role protocol is still there: {}; 4.0.0 replaces it with the tasks protocol: run {FIX_CONFIG} (the old \
         values stay in the backup)",
        names(found)
    );
    row("WARN", "team-old", text)
}

fn models_row(root: &Path, cfg: &Value, now: f64) -> Row {
    let path = inside(root, jget(cfg, &["tiers", "table"]), ".workflow/models.json");
    let limit = number(jget(cfg, &["tiers", "max_age_days"]), 30.0);
    let shown = short(root, &path);
    if !path.is_file() {
        let text = format!(
            "model table {shown} not found: copy config/models.json of the plugin there, or run {FIX_CONFIG}"
        );
        return row("WARN", "models", text);
    }
    let Some(stamp) = read_json(&path).and_then(|d| parse_time(d.get("checked_at")?)) else {
        let text = format!(
            "model table {shown} has no readable checked_at (YYYY-MM-DD): the tier picker cannot say how old it is"
        );
        return row("WARN", "models", text);
    };
    let age = ((now - stamp) / DAY).floor();
    if age > limit {
        let text = format!(
            "model table {shown} was checked {age:.0} days ago (limit {:.0}): copy the table of the newest Q Kit release over \
             it; nothing is fetched from the network",
            limit.trunc()
        );
        return row("WARN", "models", text);
    }
    row("OK", "models", format!("model table {shown} checked {:.0} day(s) ago (limit {:.0})", age.max(0.0), limit.trunc()))
}

/// Since when a task waits for someone: created, handed in for a check, or the lease ran out. None = done, stopped,
/// held or unknown.
fn waiting_since(task: &Path, now: f64) -> Option<f64> {
    let file = |n: &str| Some(task.join(n)).filter(|p| p.is_file());
    if file("RESULT.json").is_some() || file("STOP.json").is_some() {
        return None;
    }
    if let Some(submit) = file("SUBMIT.json").and_then(|p| read_json(&p)) {
        return parse_time(submit.get("submitted_at")?);
    }
    if let Some(claim) = file("CLAIM.json").and_then(|p| read_json(&p)) {
        return parse_time(claim.get("lease_until")?).filter(|t| *t <= now);
    }
    let path = file("TASK.json")?;
    read_json(&path).and_then(|m| parse_time(m.get("created_at")?)).or_else(|| router::mtime(&path))
}

/// Task files over limits.start_file_kb; open, submitted or expired tasks that wait over 7 days.
fn task_rows(root: &Path, cfg: &Value, now: f64) -> Vec<Row> {
    let folder = inside(root, jget(cfg, &["tasks", "dir"]), ".workflow/tasks");
    if !folder.is_dir() || qfs::is_link(&folder) {
        return vec![row("OK", "tasks", format!("no task folder yet ({})", short(root, &folder)))];
    }
    let limit = number(jget(cfg, &["limits", "start_file_kb"]), 10.0);
    let (mut big, mut waiting, mut count) = (Vec::new(), Vec::new(), 0);
    for entry in sorted_dir(&folder) {
        let task = folder.join(&entry);
        if !task.is_dir() || qfs::is_link(&task) {
            continue;
        }
        count += 1;
        qfs::walk(&task, &mut |w| {
            for path in w.files.iter().map(|n| w.dir.join(n)).filter(|p| !qfs::is_link(p)) {
                let size = std::fs::metadata(&path).map_or(0, |m| m.len());
                if size as f64 > limit * 1024.0 {
                    big.push(format!("{} ({} KB)", short(root, &path), size.div_ceil(1024)));
                }
            }
        });
        let days = waiting_since(&task, now).map(|t| (now - t) / DAY).filter(|d| *d > MAX_WAITING_DAYS);
        if let Some(days) = days {
            waiting.push(format!("{entry} ({:.0} days)", days.floor()));
        }
    }
    let kb = limit.trunc();
    let mut rows = Vec::new();
    if !big.is_empty() {
        let (n, list) = (big.len(), names(big));
        let text = format!("{n} task file(s) over {kb:.0} KB: {list}; keep the brief short and put detail in a result file");
        rows.push(row("WARN", "tasks", text));
    }
    if !waiting.is_empty() {
        let (n, list) = (waiting.len(), names(waiting));
        let text = format!(
            "{n} task(s) waiting over {MAX_WAITING_DAYS:.0} days (open, handed in, or lease expired): {list}; check, take \
             over, release or cancel them"
        );
        rows.push(row("WARN", "tasks", text));
    }
    if rows.is_empty() {
        let text = format!(
            "{count} task folder(s): no file over {kb:.0} KB, nothing waiting over {MAX_WAITING_DAYS:.0} days"
        );
        rows.push(row("OK", "tasks", text));
    }
    rows
}

fn workflow_rows(root: &Path, now: f64) -> Vec<Row> {
    let path = at(root, WORKFLOW_CONFIG);
    let cfg = read_json(&path).filter(|_| plain_file(&path)).map(Value::Object);
    let mut rows = vec![team_old_row(root, cfg.as_ref())];
    let Some(cfg) = cfg else {
        let text = format!("{WORKFLOW_CONFIG}: not present or not a JSON object (checked by config)");
        rows.push(row("OK", "schema", text));
        return rows;
    };
    let have = jget(&cfg, &["schema"]);
    if have.as_f64() != Some(SCHEMA as f64) {
        let have = if have.is_null() { "(none)".to_owned() } else { py_str(Some(have)) };
        let text = format!("{WORKFLOW_CONFIG} has schema {have}, 4.0.0 uses {SCHEMA}: run {FIX_CONFIG}");
        rows.push(row("WARN", "schema", text));
        return rows;
    }
    rows.push(row("OK", "schema", format!("{WORKFLOW_CONFIG} has schema {SCHEMA}")));
    rows.push(match jget(&cfg, &["environment", "kind"]).as_str() {
        Some(kind @ ("local" | "cloud")) => row("OK", "env", format!("environment.kind is {kind}")),
        _ => {
            let text = format!(
                "environment.kind is not set to local or cloud (the installer asks once): run {FIX_CONFIG}, or set it by hand"
            );
            row("WARN", "env", text)
        }
    });
    rows.push(models_row(root, &cfg, now));
    rows.extend(task_rows(root, &cfg, now));
    rows
}

/// Is Git Bash on this Windows machine? `set` = CLAUDE_CODE_GIT_BASH_PATH; `dirs` = PATH. The `bash.exe` of WSL (in the
/// system folder or a store stub) is another shell; `<git>/cmd` on PATH has its `bash.exe` in `<git>/bin`.
fn git_bash(set: Option<&Path>, dirs: &[PathBuf]) -> bool {
    let wsl = |d: &Path| {
        let low = d.to_string_lossy().to_lowercase().replace('\\', "/");
        ["/system32", "/sysnative", "/windowsapps"].iter().any(|e| low.trim_end_matches('/').ends_with(e))
    };
    let near_git = |d: &Path| {
        d.join("git.exe").is_file() && d.parent().is_some_and(|top| top.join("bin").join("bash.exe").is_file())
    };
    set.is_some_and(Path::is_file) || dirs.iter().any(|d| !wsl(d) && d.join("bash.exe").is_file() || near_git(d))
}

fn bash_row(found: bool) -> Row {
    if found {
        return row("OK", "bash", "Git Bash found: hooks and the shell commands of the skills can start");
    }
    let text = "Git Bash not found: Claude Code then runs hooks through PowerShell, and the shell commands of the skills do \
                not work. Install Git for Windows (winget install --id Git.Git -e) and start Claude Code again; installed in \
                another place: set CLAUDE_CODE_GIT_BASH_PATH to its bash.exe";
    row("WARN", "bash", text)
}

/// The program of this machine in `bin/` of q-core (or of a folder install): listed, there, and the bytes that were
/// published. None when `top` holds no `bin/` or `boot/` (a source tree, or another build of q).
fn program_row(top: &Path, program: &str) -> Option<Row> {
    let (bin, boot) = (top.join("bin"), top.join("boot"));
    let list = [bin.join("SHA256SUMS"), boot.join("SHA256SUMS")].into_iter().find(|p| p.is_file())?;
    let fix = if !boot.is_dir() {
        "run q setup for this project again".to_owned()
    } else if cfg!(windows) {
        format!("run powershell -File \"{}\" -Force", boot.join("q-boot.ps1").display())
    } else {
        format!("run sh \"{}\" --force", boot.join("q-boot.sh").display())
    };
    let body = std::fs::read(&list).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let line = |l: &str| {
        let (sum, name) = l.split_once(char::is_whitespace)?;
        (text::strip(name).trim_start_matches('*') == program).then(|| sum.to_lowercase())
    };
    let Some(want) = body.lines().find_map(line) else {
        let text = format!("this version lists no program {program} for this machine: the hooks stay silent");
        return Some(row("WARN", "program", text));
    };
    let path = program.split('/').fold(bin, |p, part| p.join(part));
    let (state, text) = match qlib::hash::sha256_file(&path) {
        Err(_) => ("WARN", format!("the program {} is missing: the hooks stay silent; {fix}", path.display())),
        Ok(have) if have.to_lowercase() != want => {
            ("FAIL", format!("the program {} is not the published one (SHA-256 differs); {fix}", path.display()))
        }
        Ok(_) => ("OK", format!("the program bin/{program} is the published one (SHA-256)")),
    };
    Some(row(state, "program", text))
}

/// Path of this machine's program below `bin/`.
const PROGRAM: &str = if cfg!(windows) { "q.exe" } else { "linux-x64/q" };

/// `os.path.expanduser` + `os.path.expandvars`: `~`, `$NAME`, `${NAME}` and, on Windows, `%NAME%`; unknown names stay.
fn expand(path: &str) -> String {
    let home = path.strip_prefix('~').filter(|r| r.is_empty() || r.starts_with(['/', '\\']));
    let full = match (home, std::env::home_dir()) {
        (Some(rest), Some(h)) => h.to_string_lossy().into_owned() + rest,
        _ => path.to_owned(),
    };
    let (mut done, mut rest) = (String::new(), full.as_str());
    while let Some(i) = rest.find(['$', '%']) {
        let (head, tail) = rest.split_at(i);
        done.push_str(head);
        let end = |s: &str| s.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(s.len());
        let braced = tail.strip_prefix("${").and_then(|t| t.split_once('}')).map(|(n, _)| (n, n.len() + 3));
        let percent = tail.strip_prefix('%').filter(|_| cfg!(windows)).and_then(|t| t.split_once('%'));
        let percent = percent.map(|(n, _)| (n, n.len() + 2));
        let bare = tail.strip_prefix('$').and_then(|t| t.get(..end(t))).map(|n| (n, n.len() + 1));
        let hit = braced.or(percent).or(bare).filter(|(n, _)| !n.is_empty());
        let value = hit.and_then(|(n, len)| Some((std::env::var(n).ok()?, len)));
        let len = value.as_ref().map_or(1, |(_, len)| *len);
        done.push_str(value.as_ref().map_or_else(|| tail.get(..1).unwrap_or(""), |(v, _)| v.as_str()));
        rest = tail.get(len..).unwrap_or("");
    }
    done + rest
}

/// A directory or file marketplace in a settings file points to a path that exists on this machine.
fn market_path_row(root: &Path) -> Row {
    let (mut checked, mut missing) = (0, Vec::new());
    for path in settings_files(root) {
        let data = Value::Object(read_json(&path).unwrap_or_default());
        for (name, entry) in jget(&data, &["extraKnownMarketplaces"]).as_object().into_iter().flatten() {
            let source = jget(entry, &["source"]);
            if !matches!(jget(source, &["source"]).as_str(), Some("directory" | "file")) {
                continue;
            }
            let Some(place) = jget(source, &["path"]).as_str().filter(|p| !p.is_empty()) else { continue };
            checked += 1;
            if !root.join(expand(place)).exists() {
                missing.push(format!("{name} -> {place} ({})", short(root, &path)));
            }
        }
    }
    if !missing.is_empty() {
        let text = format!(
            "marketplace path not found on this machine: {}; the plugin keys of that marketplace cannot load here (a cloud \
             project or another machine?). Use the folder install (q setup plan --target . --way folder) or fix the path",
            names(missing)
        );
        return row("WARN", "mkt-path", text);
    }
    if checked == 0 {
        return row("OK", "mkt-path", "no directory / file marketplace in the settings files");
    }
    row("OK", "mkt-path", format!("{checked} marketplace path(s) exist"))
}

/// qkb_command of kb.config.json: its first word is on this machine and the engine script it names exists.
fn qkb_row(root: &Path) -> Option<Row> {
    let cfg = read_json(&root.join("kb.config.json"))?;
    let command = cfg.get("qkb_command").and_then(Value::as_str)?;
    let words = text::split_ws(command);
    let first = words.first()?;
    let mut problems = Vec::new();
    let found = Path::new(first).is_file() || qlib::proc::which(first).is_some();
    if !found && command.split_whitespace().next() == Some("q") {
        let text = "qkb_command is 'q kb' and 'q' is not on PATH in this shell. That matters only in a Claude Code \
                    session, where Q Kit adds its bin/ folder to PATH: run q doctor there to check this row";
        return Some(row("INFO", "qkb-cmd", text));
    }
    if !found {
        problems.push(format!(
            "'{first}' does not start here (not on PATH, or a store stub: on Linux and in a cloud project it is usually \
             python3)"
        ));
    }
    let script = words.iter().skip(1).find(|w| w.ends_with(".py"));
    if let Some(s) = script.filter(|s| !at(root, &s.replace('\\', "/")).is_file() && !Path::new(s).is_file()) {
        problems.push(format!("the engine script {s} is missing"));
    }
    if problems.is_empty() {
        return Some(row("OK", "qkb-cmd", format!("qkb_command starts here: {command}")));
    }
    let text = format!(
        "qkb_command in kb.config.json: {}; edit the command, or run the q-kb setup again on this machine",
        problems.join("; ")
    );
    Some(row("WARN", "qkb-cmd", text))
}

/// `bin/` is the last PATH entry of a session, so another `q` wins.
fn path_row() -> Row {
    match router::other_q() {
        None => row("OK", "path", "no other program named q comes first on PATH"),
        Some(p) => {
            let text = format!(
                "another q comes first on PATH: {}; skills that call q start that one. Rename it or move its folder behind \
                 the plugin's bin/",
                p.display()
            );
            row("WARN", "path", text)
        }
    }
}

// ---------------------------------------------------------------- auto reminders and the router

fn auto_rows(root: &Path) -> Vec<Row> {
    let (mut rows, mut found) = (Vec::new(), Vec::new());
    let keys = router::keys();
    for scope in router::SCOPES {
        let path = router::switch_source(scope, root);
        if !path.is_file() {
            continue;
        }
        found.push(scope);
        let shown = short(root, &path);
        let Some(data) = read_json(&path) else {
            let text = format!(
                "{shown} ({scope}) is not a valid JSON object: it switches nothing until it is fixed; fix or delete \
                 {shown}, then look at q auto status"
            );
            rows.push(row("WARN", "auto", text));
            continue;
        };
        let mut odd: Vec<String> = data.keys().filter(|k| !AUTO_TOP_KEYS.contains(&k.as_str())).cloned().collect();
        match data.get("items") {
            Some(Value::Object(items)) => {
                odd.extend(items.keys().filter(|k| !keys.contains(&k.as_str())).map(|k| format!("items.{k}")));
            }
            None | Some(Value::Null) => {}
            Some(_) => odd.push("items (not an object)".into()),
        }
        if !odd.is_empty() {
            let text = format!(
                "{shown} ({scope}) has keys q auto does not know: {}; they do nothing (known items: {})",
                names(odd),
                keys.join(", ")
            );
            rows.push(row("WARN", "auto", text));
        }
    }
    let (state, marks) = router::presence_marks(root);
    let gone = marks.iter().filter(|(_, f)| !f.as_str().is_some_and(|f| Path::new(f).is_dir()));
    let gone: BTreeSet<String> = gone.map(|(n, f)| format!("{n} ({})", py_str(Some(f)))).collect();
    if !gone.is_empty() {
        let text = format!(
            "presence marks name plugin folders that are gone: {}; q auto may name skills of a plugin that is not there. \
             Delete {} (it holds only reminder state) or start a new session",
            names(gone),
            state.display()
        );
        rows.push(row("WARN", "auto", text));
    }
    if rows.is_empty() {
        let files = if found.is_empty() {
            "absent (every item at its default)".to_owned()
        } else {
            format!("readable ({})", found.join(", "))
        };
        rows.push(row("OK", "auto", format!("switch files {files}, presence marks point to existing folders")));
    }
    rows
}

/// The q-core plugin folder: the plugin folder itself, or the folder q-core next to it.
fn router_folder(plugin: Option<&Path>) -> Option<PathBuf> {
    let plugin = plugin?;
    let next = plugin.parent().map(|p| p.join(ROUTER));
    std::iter::once(plugin.to_path_buf()).chain(next).filter(|f| f.is_dir()).find(|folder| {
        let meta = read_json(&folder.join("MANIFEST.json")).unwrap_or_default();
        let name = meta.get("plugin").and_then(Value::as_str).filter(|n| !n.is_empty()).map(str::to_owned);
        name.or_else(|| Some(folder.file_name()?.to_string_lossy().into_owned())).as_deref() == Some(ROUTER)
    })
}

fn router_rows(root: &Path, plugin: Option<&Path>) -> Vec<Row> {
    let mut rows = Vec::new();
    let enabled = enabled_plugins(root);
    let own = format!("--plugin {ROUTER}");
    let reminders: Vec<&str> = router::reminder_plugins().into_iter().filter(|p| enabled.contains_key(*p)).collect();
    if !reminders.is_empty() && !enabled.contains_key(ROUTER) {
        let text = format!(
            "{ROUTER} is not enabled: {} give no reminder lines (3.0 runs them through {ROUTER}); /plugin install {ROUTER}, \
             or ignore this when you do not want the reminders",
            names(reminders)
        );
        rows.push(row("WARN", "router", text));
    }
    let folder = router_folder(plugin);
    if let Some(folder) = &folder {
        let hooks = hooks_in(&folder.join("hooks").join("hooks.json"), "");
        let runs = |h: &&Hook| {
            script_call(&h.command)
                .is_some_and(|c| c.script == AUTO_SCRIPT && c.args.contains(&own) && !c.args.contains("--register"))
        };
        let count = |e: &&str| hooks.iter().filter(|h| h.event == **e).filter(runs).count();
        let counts = router::EVENTS.iter().map(|e| (e, count(e)));
        let missing: Vec<String> = counts.filter(|(_, n)| *n != 1).map(|(e, n)| format!("{e} ({n})")).collect();
        if !missing.is_empty() {
            let text = format!(
                "hooks/hooks.json of {ROUTER} should run q hook {own} once per event; not so for {}: reinstall the plugin",
                names(missing)
            );
            rows.push(row("WARN", "router", text));
        }
    }
    let mut old = BTreeSet::new();
    for h in plugin_hooks(plugin, &enabled).iter().filter(|h| h.event != "SessionStart") {
        let other = |c: Call| c.script == AUTO_SCRIPT && !c.args.contains(&own);
        if router::EVENTS.contains(&h.event.as_str()) && script_call(&h.command).is_some_and(other) {
            old.insert(h.place.replace(" hooks.json", ""));
        }
    }
    if !old.is_empty() {
        let text = format!(
            "{} still run q auto on every event (2.x layout): each event starts one more process; update them to 4.0",
            names(old)
        );
        rows.push(row("WARN", "router", text));
    }
    let (ok, ms, detail) = router::selftest();
    let quiet = rows.is_empty();
    let word = if ok { "passed" } else { "FAILED" };
    let text = format!("q auto selftest {word} in {ms:.0} ms ({detail})");
    rows.push(row(if ok { "OK" } else { "FAIL" }, "router", text));
    if ok && quiet {
        let text = if enabled.contains_key(ROUTER) || folder.is_some() {
            format!("{ROUTER} decides the reminder lines; it reads the plugins that are on from the settings")
        } else {
            "no reminder plugin enabled here; nothing to route".to_owned()
        };
        rows.insert(0, row("OK", "router", text));
    }
    rows
}

// ---------------------------------------------------------------- the command

fn config_row(root: &Path, rel: &str) -> Row {
    let path = at(root, rel);
    if !path.is_file() {
        return row("OK", "config", format!("{rel}: not present"));
    }
    if read_json(&path).is_some() {
        row("OK", "config", format!("{rel}: readable"))
    } else {
        row("FAIL", "config", format!("{rel}: not valid JSON"))
    }
}

fn check(root: &Path, plugin: Option<&Path>) -> Vec<Row> {
    let mut rows: Vec<Row> = CONFIGS.iter().map(|rel| config_row(root, rel)).collect();
    rows.extend(install_rows(root, plugin));
    rows.extend(couple_rows(root));
    rows.extend(dup_rows(root, plugin));
    rows.extend(rename_rows(root));
    rows.extend(workflow_rows(root, router::now()));
    if cfg!(windows) {
        let set = router::env("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
        let dirs: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).collect();
        rows.push(bash_row(git_bash(set.as_deref(), &dirs)));
    }
    let top = router::plugin_root().or_else(|| router_folder(plugin));
    rows.extend(top.and_then(|t| program_row(&t, PROGRAM)));
    rows.push(market_path_row(root));
    rows.extend(qkb_row(root));
    rows.push(path_row());
    rows.extend(auto_rows(root));
    rows.extend(router_rows(root, plugin));
    rows
}

const DOCTOR: Spec = Spec::new("q doctor", &[Opt::value("root"), Opt::value("plugin"), Opt::flag("json")], &[]);

/// `q doctor …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&DOCTOR, argv)? else { return Ok(0) };
    let root = match a.value("root").filter(|r| !r.is_empty()) {
        Some(r) => qfs::abspath(Path::new(r)),
        None => std::env::current_dir()?,
    };
    let plugin = match a.value("plugin").filter(|p| !p.is_empty()) {
        Some(p) => Some(qfs::abspath(Path::new(p))),
        None => crate::core_cmd::core_root().filter(|p| p.join("MANIFEST.json").is_file()),
    };
    let rows = check(&root, plugin.as_deref());
    let count = |state: &str| rows.iter().filter(|r| r.state == state).count();
    let (bad, warn) = (count("FAIL"), count("WARN"));
    let result = match (bad, warn) {
        (0, 0) => "OK".to_owned(),
        (0, n) => format!("WARN ({n})"),
        (n, _) => format!("FAIL ({n})"),
    };
    if a.flag("json") {
        let one = |r: &Row| obj! {"state" => r.state, "check" => r.check, "text" => r.text.clone()};
        let list: Vec<Value> = rows.iter().map(one).collect();
        out::line(&pyjson::dumps(&obj! {"rows" => list, "result" => result}, Opts::utf8().indent(1)));
    } else {
        for r in &rows {
            out::line(&format!("{:<4} {:<9} {}", r.state, r.check, r.text));
        }
        out::line(&format!("doctor: {result}"));
    }
    Ok(i32::from(bad > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Tmp {
        fn new(files: &[(&str, &str)]) -> Tmp {
            let t = Tmp(qfs::temp_dir("qhook-doctor-").unwrap());
            for (rel, s) in files {
                let path = t.0.join(rel);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, s).unwrap();
            }
            t
        }
    }

    fn texts(rows: &[Row], state: &str) -> Vec<String> {
        rows.iter().filter(|r| r.state == state).map(|r| r.text.clone()).collect()
    }

    fn settings(lines: &[(&str, &str)], more: &str) -> String {
        let hook = |(event, c): &(&str, &str)| {
            let c = pyjson::dumps(&Value::from(*c), Opts::default());
            format!(r#""{event}": [{{"hooks": [{{"type": "command", "command": {c}}}, {{"type": "command", "command": {c}}}]}}]"#)
        };
        format!(r#"{{"hooks": {{{}}}{more}}}"#, lines.iter().map(hook).collect::<Vec<_>>().join(", "))
    }

    #[test]
    fn statics_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn old_and_new_hook_commands_are_one_call() {
        let call = |c: &str| script_call(c).map(|c| (c.script, c.args)).unwrap();
        let router = ("auto.py".to_owned(), "hook --plugin q-core".to_owned());
        assert_eq!(call(r#"bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin q-core"#), router);
        assert_eq!(call(r#""${CLAUDE_PLUGIN_ROOT}/bin/q" hook --plugin q-core"#), router);
        assert_eq!(call(&r#""D:/kit/bin/q.exe" hook --plugin q-core"#.replace('/', r"\\")), router);
        // the two lines of the 4.0 hooks.json, sh part first, PowerShell part behind `#>`
        let every = r##"echo \<# >/dev/null; f="${CLAUDE_PLUGIN_ROOT}/bin"; case "${OSTYPE:-}" in msys*|cygwin*) f="$f/q.exe" ;; darwin*) exit 0 ;; *) f="$f/linux-x64/q" ;; esac; [ -x "$f" ] || exit 0; exec "$f" hook --plugin q-core #> | Out-Null; $f = "$env:CLAUDE_PLUGIN_ROOT\bin\q.exe"; if (Test-Path -LiteralPath $f) { & $f hook --plugin q-core }; exit 0"##;
        assert_eq!(call(every), router);
        let start = r##"echo \<# >/dev/null; sh "${CLAUDE_PLUGIN_ROOT}/boot/q-boot.sh" --hook --then hook --plugin q-core; exit 0 #> | Out-Null; if (Test-Path -LiteralPath $f) { & $f hook --plugin q-core }; exit 0"##;
        assert_eq!(call(start), router);
        assert_eq!(call("q hook kb-route"), call("python .claude/hooks/kb_route.py"));
        assert!(script_call("sudoq hook kb-route").is_none());
        assert!(names_file("q hook flow-turnlog", "flow_turnlog.py") && !names_file("python turnlog.py", "flow_turnlog.py"));
    }

    /// `q flow task submit`: the task waits for a check from the hand-in on, the end of the old lease says nothing.
    #[test]
    fn a_submitted_task_waits_since_the_hand_in() {
        let at = |t: &str| parse_time(&Value::from(t)).unwrap();
        let t = Tmp::new(&[
            (".workflow/tasks/T1/TASK.json", r#"{"id": "T1", "created_at": "2026-12-01T00:00:00Z"}"#),
            (".workflow/tasks/T1/CLAIM.json", r#"{"worker": "w1", "lease_until": "2026-12-01T02:00:00Z"}"#),
        ]);
        let rows = |now: &str| texts(&task_rows(&t.0, &obj! {}, at(now)), "WARN");
        assert!(rows("2026-12-12T00:00:00Z").concat().contains("T1 (10 days)"));
        let submit = r#"{"worker": "w1", "submitted_at": "2026-12-10T00:00:00Z", "files": []}"#;
        std::fs::write(t.0.join(".workflow/tasks/T1/SUBMIT.json"), submit).unwrap();
        assert_eq!(rows("2026-12-12T00:00:00Z"), Vec::<String>::new());
        assert!(rows("2026-12-19T00:00:00Z").concat().contains("(open, handed in, or lease expired): T1 (9 days); check,"));
        std::fs::write(t.0.join(".workflow/tasks/T1/RESULT.json"), "{}").unwrap();
        assert_eq!(rows("2026-12-19T00:00:00Z"), Vec::<String>::new());
    }

    #[test]
    fn duplicates_named_by_q_hook() {
        // D5: the same line twice on one event; D6: an old reminder next to the router
        let two = settings(&[("UserPromptSubmit", "q hook --plugin q-core"), ("SessionStart", "q hook kb-route")], "");
        let t = Tmp::new(&[(".claude/settings.json", &two)]);
        let warn = texts(&dup_rows(&t.0, None), "WARN");
        assert_eq!(warn.iter().filter(|s| s.starts_with("D5 ")).count(), 2, "{warn:?}");
        assert!(warn.iter().any(|s| s.starts_with("D6 ") && s.contains("q hook kb-route")), "{warn:?}");
        // D4: the plugin is on and a settings file registers its hook as well
        let more = r#", "enabledPlugins": {"q-kb@qkit": true}"#;
        let t = Tmp::new(&[(".claude/settings.json", &settings(&[("UserPromptSubmit", "q hook kb-route")], more))]);
        let warn = texts(&dup_rows(&t.0, None), "WARN");
        assert!(warn.iter().any(|s| s.starts_with("D4 q hook kb-route ")), "{warn:?}");
        assert!(!warn.iter().any(|s| s.starts_with("D5 ")), "D4 already says it: {warn:?}");
        let t = Tmp::new(&[(".claude/settings.json", "{}")]);
        assert!(texts(&dup_rows(&t.0, None), "WARN").is_empty());
    }

    #[test]
    fn a_file_with_other_content_is_the_projects_own_hook() {
        let t = Tmp::new(&[(".claude/hooks/turnlog.py", "# the project's own\n")]);
        let file = t.0.join(".claude/hooks/turnlog.py");
        let released = format!("{}  turnlog.py\n", "0".repeat(64));
        assert!(own_hook_in(&released, &file, "turnlog.py"));
        let same = format!("{}  turnlog.py\n", content_sha(&file).unwrap());
        assert!(!own_hook_in(&same, &file, "turnlog.py"));
        assert!(!own_hook_in("", &file, "turnlog.py")); // no list: D3 goes by the name
        assert!(!own_hook_in(&released, &file, "ctxwatch.py"));
    }

    #[test]
    fn a_project_hook_with_a_version_1_name_is_not_an_old_hook() {
        let cmd = settings(&[("Stop", "python .claude/hooks/turnlog.py")], "");
        let t = Tmp::new(&[(".claude/settings.json", &cmd), (".claude/hooks/turnlog.py", "# the project's own\n")]);
        if V1_HOOKS.lines().any(|l| l.trim_end().ends_with("  turnlog.py")) {
            let rows = dup_rows(&t.0, None);
            assert!(!texts(&rows, "WARN").iter().any(|s| s.starts_with("D3 ")));
            assert!(texts(&rows, "INFO").iter().any(|s| s.starts_with("D3 ") && s.contains("turnlog.py")));
        }
        // no file behind the line: still the old hook
        let t = Tmp::new(&[(".claude/settings.json", &cmd)]);
        assert!(texts(&dup_rows(&t.0, None), "WARN").iter().any(|s| s.starts_with("D3 old hook turnlog.py")));
    }

    #[test]
    fn a_merged_skill_is_named_by_its_old_name() {
        let t = Tmp::new(&[("CLAUDE.md", "After a change run /q-review:independent main.\n")]);
        let rows = rename_rows(&t.0);
        assert!(texts(&rows, "WARN").iter().any(|s| s.contains("CLAUDE.md")), "{:?}", texts(&rows, "WARN"));
        assert!(texts(&rows, "INFO").iter().any(|s| s == "q-review:independent -> q-review:code light"));
        for (old, new) in [("docs", "q-research:web docs"), ("brief", "q-research:compare brief")] {
            let t = Tmp::new(&[("CLAUDE.md", &format!("Library version: /q-research:{old} axum.\n"))]);
            let rows = rename_rows(&t.0);
            assert!(texts(&rows, "WARN").iter().any(|s| s.contains("CLAUDE.md")), "{old}");
            let want = format!("q-research:{old} -> {new}");
            assert!(texts(&rows, "INFO").contains(&want), "{:?}", texts(&rows, "INFO"));
            let dir = format!(".claude/skills/q-research-{old}/SKILL.md");
            assert!(!texts(&rename_rows(&Tmp::new(&[(&dir, "---\nname: x\n---\n")]).0), "WARN").is_empty(), "{dir}");
        }
        let now = "Docs and a brief: /q-research:web docs axum, /q-research:compare brief.\n";
        assert!(texts(&rename_rows(&Tmp::new(&[("CLAUDE.md", now)]).0), "WARN").is_empty());
        let t = Tmp::new(&[("CLAUDE.md", "An independent review: /q-review:code light main.\n")]);
        assert!(texts(&rename_rows(&t.0), "WARN").is_empty());
    }

    #[test]
    fn redirect_skills_point_to_q_setup() {
        let entries = renames();
        let e = entries.iter().find(|e| e.kind == "skill" && e.since.is_empty()).unwrap();
        let md = format!(".claude/skills/{}/SKILL.md", e.old);
        let t = Tmp::new(&[(&md, "---\nname: x\ndisable-model-invocation: true\n---\n")]);
        let info = texts(&dup_rows(&t.0, None), "INFO");
        assert!(info.iter().any(|s| s.contains("q setup migrate --target . --drop-redirects")), "{info:?}");
    }

    #[test]
    fn git_bash_is_not_the_bash_of_wsl() {
        let t = Tmp::new(&[
            ("Windows/System32/bash.exe", ""),
            ("Git/cmd/git.exe", ""),
            ("Git/bin/bash.exe", ""),
            ("Other/bash.exe", ""),
        ]);
        let dir = |rel: &str| at(&t.0, rel);
        assert!(!git_bash(None, &[]));
        assert!(!git_bash(None, &[dir("Windows/System32")]));
        assert!(git_bash(None, &[dir("Windows/System32"), dir("Git/cmd")]));
        assert!(git_bash(None, &[dir("Other")]));
        assert!(git_bash(Some(&dir("Other/bash.exe")), &[]) && !git_bash(Some(&dir("gone.exe")), &[]));
        let missing = bash_row(false);
        assert!(missing.state == "WARN" && missing.text.contains("winget install"));
    }

    #[test]
    fn the_program_of_this_machine() {
        let sum = qlib::hash::sha256_hex(b"program");
        let list = format!("{}  q\n{sum}  linux-x64/q\n", "0".repeat(64));
        let state = |files: &[(&str, &str)]| {
            let t = Tmp::new(files);
            let before = sorted_dir(&t.0.join("bin"));
            let found = program_row(&t.0, "linux-x64/q").map(|r| (r.state, r.text));
            assert_eq!(sorted_dir(&t.0.join("bin")), before, "nothing is written");
            found
        };
        assert!(state(&[("hooks/hooks.json", "{}")]).is_none());
        let (s, text) = state(&[("boot/SHA256SUMS", &list)]).unwrap();
        assert!(s == "WARN" && text.contains("missing") && text.contains("q-boot"), "{text}");
        let (s, text) = state(&[("bin/SHA256SUMS", &list), ("bin/linux-x64/q", "changed")]).unwrap();
        assert!(s == "FAIL" && text.contains("SHA-256") && text.contains("q setup"), "{text}");
        assert_eq!(state(&[("bin/SHA256SUMS", &list), ("bin/linux-x64/q", "program")]).unwrap().0, "OK");
        assert_eq!(state(&[("bin/SHA256SUMS", "")]).unwrap().0, "WARN");
    }

    #[test]
    fn q_off_the_path_is_not_a_warning() {
        let t = Tmp::new(&[("kb.config.json", r#"{"qkb_command": "q kb"}"#)]);
        let r = qkb_row(&t.0).unwrap();
        assert!(r.state != "WARN", "{}", r.text);
        let t = Tmp::new(&[("kb.config.json", r#"{"qkb_command": "no-such-program-qkit x.py"}"#)]);
        assert_eq!(qkb_row(&t.0).unwrap().state, "WARN");
    }

    #[test]
    fn marketplace_paths() {
        let market = |p: &str| {
            let p = pyjson::dumps(&Value::from(p), Opts::default());
            format!(r#"{{"extraKnownMarketplaces": {{"qkit": {{"source": {{"source": "directory", "path": {p}}}}}}}}}"#)
        };
        let t = Tmp::new(&[("kit/a.txt", "")]);
        let full = t.0.join("kit").to_string_lossy().into_owned();
        let home = std::env::home_dir().unwrap().to_string_lossy().into_owned();
        assert_eq!((expand("~"), expand("~x"), expand("a$")), (home, "~x".to_owned(), "a$".to_owned()));
        assert_eq!(expand("$QHOOK_NOT_SET/${QHOOK_NOT_SET}"), "$QHOOK_NOT_SET/${QHOOK_NOT_SET}");
        let path = std::env::var("PATH").unwrap();
        assert_eq!(expand("a/${PATH}/$PATH"), format!("a/{path}/{path}"));
        assert_eq!(expand("%PATH%"), if cfg!(windows) { path } else { "%PATH%".to_owned() });
        for (place, state) in [(full.as_str(), "OK"), ("kit", "OK"), ("~", "OK"), ("gone", "WARN"), ("$QHOOK_NOT_SET", "WARN")] {
            let t2 = Tmp::new(&[(".claude/settings.json", &market(place)), ("kit/a.txt", "")]);
            assert_eq!(market_path_row(&t2.0).state, state, "{place}");
        }
    }

    #[test]
    fn presence_mark_of_a_missing_folder() {
        let t = Tmp::new(&[]);
        let state = router::presence_marks(&t.0).0;
        std::fs::create_dir_all(state.parent().unwrap()).unwrap();
        let mark = |folder: &str| {
            let folder = pyjson::dumps(&Value::from(folder), Opts::default());
            std::fs::write(&state, format!(r#"{{"schema": 1, "sessions": {{"s": {{"plugins": {{"q-kb": {folder}}}}}}}}}"#)).unwrap();
            texts(&auto_rows(&t.0), "WARN")
        };
        assert!(mark(&t.0.to_string_lossy()).is_empty());
        let warn = mark(&t.0.join("gone").to_string_lossy());
        assert!(warn.iter().any(|s| s.contains("presence marks") && s.contains("q-kb (")), "{warn:?}");
        std::fs::remove_file(&state).unwrap();
    }
}
