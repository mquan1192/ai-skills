//! Port of plugins/q-core/scripts/qcore.py @c5dd3cbaa3a2 (RS-05): `q core help|status|setup`, which Q Kit plugins and
//! skills exist, what is on, how to set up. Read-only, no network.
//!
//! Plugins are found next to q-core: `<parent>/<plugin>/` (repository, zip or folder install) or, in the plugin cache,
//! `<marketplace>/<plugin>/<version>/` (the highest version). Enabled = enabledPlugins true in a settings file.

use crate::doctor;
use crate::router::{self, ROUTER, jget, list_dir, strs};
use qlib::args::{self, Opt, Spec};
use qlib::config;
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::{obj, out, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Obj = Map<String, Value>;

const DEFAULT_MARKETPLACE: &str = "qkit";
const LANGS: [&str; 3] = ["en", "ja", "vi"];
/// Plugins that `q setup plugin <name>` can install as folders.
const FOLDER_PLUGINS: [&str; 3] = ["q-design", "q-flow", "q-kb"];

fn read_json(path: &Path) -> Obj {
    config::read_json(path).0.unwrap_or_default()
}

/// plugin.json of a plugin folder, when it has a name.
fn plugin_meta(folder: &Path) -> Option<(String, Obj)> {
    let data = read_json(&folder.join(".claude-plugin").join("plugin.json"));
    let name = data.get("name").and_then(Value::as_str)?.to_owned();
    Some((name, data))
}

fn version_key(name: &str) -> Vec<i64> {
    let num = |p: &str| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())).unwrap_or(-1);
    name.split(['.', '-', '+']).map(num).collect()
}

fn base_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The q-core plugin folder of this binary. A folder install shares one `bin/` in `.claude/qkit/`; q-core is then
/// `.claude/qkit/v<version>/q-core-v<version>/` (the highest version).
pub fn core_root() -> Option<PathBuf> {
    let root = router::plugin_root()?;
    if plugin_meta(&root).is_some() {
        return Some(root);
    }
    let mut versions = list_dir(&root);
    versions.retain(|v| v.starts_with('v'));
    versions.sort_by_key(|v| version_key(v.trim_start_matches('v')));
    let is_core = |p: &PathBuf| plugin_meta(p).is_some_and(|(n, _)| n == ROUTER);
    let core = |v: &String| {
        let base = root.join(v);
        list_dir(&base).iter().map(|n| base.join(n)).find(is_core)
    };
    versions.iter().rev().find_map(core).or(Some(root))
}

/// name -> folder of the plugins next to q-core, q-core included.
fn plugin_folders(root: &Path) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    let Some(parent) = root.parent() else { return out };
    let cache = base_name(parent) == ROUTER && plugin_meta(parent).is_none();
    let base = if cache { parent.parent().unwrap_or(parent) } else { parent };
    let mut names = list_dir(base);
    names.sort();
    for name in names {
        let mut folder = base.join(name);
        if cache {
            let mut versions = list_dir(&folder);
            versions.retain(|v| plugin_meta(&folder.join(v)).is_some());
            versions.sort();
            versions.sort_by_key(|v| version_key(v));
            if let Some(v) = versions.last() {
                folder = folder.join(v);
            }
        }
        if let Some((name, _)) = plugin_meta(&folder) {
            out.entry(name).or_insert(folder);
        }
    }
    out
}

fn market_file(root: &Path) -> Obj {
    let two_up = root.parent().and_then(Path::parent);
    two_up.map(|p| read_json(&p.join(".claude-plugin").join("marketplace.json"))).unwrap_or_default()
}

/// The marketplace q-core came from: marketplace.json two levels up, the cache folder, else qkit.
pub fn marketplace(root: &Path) -> String {
    if let Some(name) = market_file(root).get("name").and_then(Value::as_str) {
        return name.to_owned();
    }
    match root.parent() {
        // cache/<marketplace>/q-core/<version>/
        Some(p) if base_name(p) == ROUTER => p.parent().map_or_else(String::new, base_name),
        _ => DEFAULT_MARKETPLACE.to_owned(),
    }
}

/// Plugins the marketplace tags "optional" (off by default).
fn off_by_default(root: &Path) -> BTreeSet<String> {
    let data = Value::Object(market_file(root));
    let entries = jget(&data, &["plugins"]).as_array().map_or(&[][..], Vec::as_slice);
    let optional = entries.iter().filter(|e| strs(jget(e, &["tags"])).contains(&"optional"));
    optional.filter_map(|e| jget(e, &["name"]).as_str().map(str::to_owned)).collect()
}

struct Skill {
    name: String,
    about: String,
    typed: bool,
}

/// Name, description and "typed only" from the front matter of a SKILL.md.
fn skill_info(folder: &Path) -> Option<Skill> {
    let raw = std::fs::read(folder.join("SKILL.md")).ok()?;
    let all = String::from_utf8_lossy(&raw);
    let all = qlib::fs::universal_newlines(all.trim_start_matches('\u{feff}'));
    let head = text::slice(&all, 0, Some(8192));
    let front = head.strip_prefix("---\n")?;
    let front = front.get(..front.find("\n---")?)?;
    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    for line in front.split('\n').filter(|l| !l.starts_with([' ', '\t'])) {
        let Some((key, value)) = line.split_once(':') else { continue };
        let value = text::strip(value);
        let bare = ['"', '\''].iter().find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q));
        fields.insert(text::strip(key), bare.unwrap_or(value));
    }
    let get = |k: &str| fields.get(k).copied().unwrap_or("");
    let name = if get("name").is_empty() { base_name(folder) } else { get("name").to_owned() };
    let typed = get("disable-model-invocation").eq_ignore_ascii_case("true");
    Some(Skill { name, about: get("description").to_owned(), typed })
}

/// The first sentence of the language's part ("vi | en | ja"), at most 120 characters.
fn short(description: &str, lang: &str) -> String {
    let parts: Vec<&str> = description.split(" | ").map(text::strip).collect();
    let at = match lang {
        "en" => 1,
        "ja" => 2,
        _ => 0,
    };
    let part = parts.get(at.min(parts.len().saturating_sub(1))).copied().unwrap_or("");
    let mut end = part.len();
    let mut before = ' ';
    for (i, c) in part.char_indices() {
        if text::is_space(c) && ['.', ';', ':', '。'].contains(&before) {
            end = i;
            break;
        }
        before = c;
    }
    let first = part.get(..end).unwrap_or(part).trim_end_matches(['.', ';', ':']);
    text::slice(first, 0, Some(120)).to_owned()
}

struct Env {
    project: PathBuf,
    root: PathBuf,
    /// plugin name -> settings file
    enabled: BTreeMap<String, String>,
}

fn help(env: &Env, lang: &str, json: bool) {
    let market = marketplace(&env.root);
    let (mut rows, mut lines) = (Vec::new(), Vec::new());
    for (name, folder) in plugin_folders(&env.root) {
        let meta = plugin_meta(&folder).map(|(_, m)| m).unwrap_or_default();
        let base = folder.join("skills");
        let mut subs = list_dir(&base);
        subs.sort();
        let on = env.enabled.contains_key(&name);
        let about = short(meta.get("description").and_then(Value::as_str).unwrap_or(""), lang);
        let version = meta.get("version").cloned().unwrap_or(Value::Null);
        let shown = version.as_str().filter(|v| !v.is_empty()).unwrap_or("?");
        lines.push(format!("{} {name:<14} {shown:<7} {about}", if on { "*" } else { " " }));
        let mut skills = Vec::new();
        for s in subs.iter().filter_map(|s| skill_info(&base.join(s))) {
            let (command, about) = (format!("/{name}:{}", s.name), short(&s.about, lang));
            lines.push(format!("    {command:<26} {}{about}", if s.typed { "[typed] " } else { "" }));
            skills.push(obj! {"command" => command, "typed_only" => s.typed, "about" => about});
        }
        rows.push(obj! {"plugin" => name, "version" => version, "enabled" => on, "about" => about, "skills" => skills});
    }
    if json {
        print_json(&obj! {"schema" => 1, "marketplace" => market, "plugins" => rows});
        return;
    }
    out::line(&format!("Q Kit ({market}): {} plugin(s)", rows.len()));
    lines.iter().for_each(|l| out::line(l));
    out::line("* = enabled in this project or for this user");
}

fn status(env: &Env, json: bool) {
    let hooks = Value::Object(read_json(&env.root.join("hooks").join("hooks.json")));
    let commands: BTreeSet<String> = doctor::commands_of(jget(&hooks, &["hooks"])).into_iter().map(|(_, c)| c).collect();
    let (ok, ms, detail) = router::selftest();
    let eff = router::effective(&env.project);
    let total = router::keys().len();
    let off = eff.off_keys();
    let on = total - off.len();
    let router_on = env.enabled.contains_key(ROUTER);
    let found = plugin_folders(&env.root);
    let plugins: Vec<String> = env.enabled.keys().filter(|n| found.contains_key(*n)).cloned().collect();
    if json {
        let test = obj! {"ok" => ok, "ms" => pyjson::f64_value(ms), "detail" => detail};
        let commands: Vec<String> = commands.into_iter().collect();
        print_json(&obj! {
            "schema" => 1,
            "router" => obj! {"plugin" => ROUTER, "enabled" => router_on, "commands" => commands, "selftest" => test},
            "plugins_enabled" => plugins,
            "auto" => obj! {"enabled" => eff.enabled, "on" => on, "total" => total, "off" => off, "warnings" => eff.warnings},
        });
        return;
    }
    let state = if router_on { "enabled" } else { "NOT enabled" };
    out::line(&format!("router: {ROUTER} {state}; selftest {} {ms:.0} ms ({detail})", if ok { "OK" } else { "FAIL" }));
    let list = plugins.join(", ");
    out::line(&format!("plugins enabled: {}", if list.is_empty() { "-" } else { &list }));
    let offs = if off.is_empty() { String::new() } else { format!(" (off: {})", off.join(", ")) };
    out::line(&format!("auto: {}, {on} / {total} items on{offs}", if eff.enabled { "on" } else { "OFF" }));
    eff.warnings.iter().for_each(|w| out::line(&format!("warning: {w}")));
}

/// A plan of steps (text, command); a step that is already done says so and has no command. Writes nothing.
fn setup(env: &Env, json: bool) {
    let found = plugin_folders(&env.root);
    let market = marketplace(&env.root);
    let optional = off_by_default(&env.root);
    let project = env.project.display();
    let mut steps: Vec<(String, Option<String>, bool)> = Vec::new();
    steps.push(("check the installs".into(), Some(format!("q doctor --root \"{project}\"")), false));
    if env.enabled.contains_key(ROUTER) {
        steps.push((format!("router {ROUTER} enabled"), None, true));
    } else {
        let install = format!("/plugin install {ROUTER}@{market}");
        steps.push(("enable the router (reminder lines of every plugin)".into(), Some(install), false));
    }
    for name in found.keys().filter(|n| *n != ROUTER) {
        if env.enabled.contains_key(name) {
            steps.push((format!("plugin {name} enabled"), None, true));
        } else {
            let label = if optional.contains(name) { "optional, off by default" } else { "optional" };
            steps.push((format!("plugin {name} ({label})"), Some(format!("/plugin install {name}@{market}")), false));
        }
    }
    for name in found.keys().filter(|n| FOLDER_PLUGINS.contains(&n.as_str())) {
        let step = format!("folder install of {name} instead of the plugin (optional, dry run first)");
        let command = format!("q setup plugin {} --target \"{project}\"", name.trim_start_matches("q-"));
        steps.push((step, Some(command), false));
    }
    steps.push(("view or change the auto reminders".into(), Some("q auto status".into()), false));
    steps.push(("start a new session so that hook changes load".into(), None, false));
    if json {
        let steps: Vec<Value> =
            steps.into_iter().map(|(s, c, done)| obj! {"step" => s, "command" => c, "done" => done}).collect();
        print_json(&obj! {"schema" => 1, "marketplace" => market, "steps" => steps});
        return;
    }
    for (i, (step, command, done)) in steps.iter().enumerate() {
        out::line(&format!("{}. [{}] {step}", i + 1, if *done { "done" } else { "todo" }));
        if let Some(c) = command {
            out::line(&format!("   {c}"));
        }
    }
    out::line("setup: plan only, nothing written");
}

fn print_json(v: &Value) {
    out::line(&pyjson::dumps(v, Opts::utf8().indent(1)));
}

const HELP: Spec = Spec::new("q core help", &[Opt::flag("json"), Opt::value("root"), Opt::value("lang").choices(&LANGS)], &[]);
const STATUS: Spec = Spec::new("q core status", &[Opt::flag("json"), Opt::value("root")], &[]);
const SETUP: Spec = Spec::new("q core setup", &[Opt::flag("json"), Opt::value("root")], &[]);
const USAGE: &str = "usage: q core help|status|setup [--json] [--root <project>] [--lang vi|en|ja (help only)]";

/// `q core …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some((cmd, rest)) = argv.split_first() else { return Err(QErr::usage(USAGE)) };
    let spec = match cmd.as_str() {
        "help" => &HELP,
        "status" => &STATUS,
        "setup" => &SETUP,
        "-h" | "--help" => {
            out::line(USAGE);
            return Ok(0);
        }
        _ => return Err(QErr::usage(USAGE)),
    };
    let Some(a) = args::parse(spec, rest)? else { return Ok(0) };
    let project = router::project_of(a.value("root").unwrap_or(""), "");
    let root = core_root().ok_or_else(|| QErr::failed("the q-core plugin folder was not found (no bin/SHA256SUMS above q)"))?;
    let env = Env { enabled: doctor::enabled_plugins(&project), project, root };
    match cmd.as_str() {
        "help" => help(&env, a.value("lang").unwrap_or("vi"), a.flag("json")),
        "status" => status(&env, a.flag("json")),
        _ => setup(&env, a.flag("json")),
    }
    Ok(0)
}
