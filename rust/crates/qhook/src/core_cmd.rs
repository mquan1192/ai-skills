//! Port of plugins/q-core/scripts/qcore.py @c5dd3cbaa3a2: `q core help|status|setup`, which Q Kit plugins and
//! skills exist, what is on, how to set up. Writes nothing and has no network call of its own.
//!
//! Plugins are found next to q-core: `<parent>/<plugin>/` (repository, zip or folder install) or, in the plugin cache,
//! `<marketplace>/<plugin>/<version>/` (the highest version). Only names that start with `q-` count: a folder of synced
//! plugins also holds other people's. What is on comes from `claude plugin list --json`, and from the settings files (the
//! nearest one decides) for a plugin that list does not name or when there is no `claude` command.

use crate::doctor;
use crate::router::{self, ROUTER, jget, list_dir, strs};
use qlib::args::{self, Opt, Spec};
use qlib::config;
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::{obj, out, proc, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

type Obj = Map<String, Value>;

const DEFAULT_MARKETPLACE: &str = "qkit";
const LANGS: [&str; 3] = ["en", "ja", "vi"];
/// `claude plugin list` takes about a second; a slower one is not waited for.
const LIST_LIMIT: Duration = Duration::from_secs(8);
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
        if let Some((name, _)) = plugin_meta(&folder).filter(|(n, _)| n.starts_with("q-")) {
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

/// `claude plugin list --json` for this project; None without a `claude` command or without a list. Claude Code sets up
/// its home on its first run, so it is not started for a home it has never used.
fn listed_plugins(project: &Path) -> Option<Value> {
    let used = match router::env("CLAUDE_CONFIG_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::home_dir()?,
    };
    if !used.join(".claude.json").is_file() || !project.is_dir() {
        return None;
    }
    let quiet = ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".to_owned(), Some("1".to_owned()));
    let opts =
        proc::Opts { cwd: Some(project.to_path_buf()), timeout: Some(LIST_LIMIT), env: vec![quiet], ..proc::Opts::default() };
    let done = proc::run(&proc::which("claude")?, &["plugin", "list", "--json"], &opts).ok()?;
    if done.code != Some(0) {
        return None;
    }
    pyjson::loads_bytes(&done.stdout).ok().filter(Value::is_array)
}

/// The Q Kit plugins that are on: what `list` says about a plugin beats the settings files.
fn enabled(files: BTreeSet<String>, list: Option<&Value>) -> BTreeSet<String> {
    let mut on = files;
    let (mut yes, mut no) = (BTreeSet::new(), BTreeSet::new());
    for item in list.and_then(Value::as_array).into_iter().flatten() {
        let name = jget(item, &["id"]).as_str().and_then(|id| id.split('@').next()).unwrap_or("");
        if let Some(e) = jget(item, &["enabled"]).as_bool().filter(|_| name.starts_with("q-")) {
            if e { yes.insert(name.to_owned()) } else { no.insert(name.to_owned()) };
        }
    }
    on.retain(|n| !no.contains(n));
    on.extend(yes); // installed twice: one that is on is enough
    on
}

/// Plugins the marketplace leaves off: `"defaultEnabled": false`, or the tag "optional" of a 3.x marketplace.json.
fn off_by_default(root: &Path) -> BTreeSet<String> {
    let data = Value::Object(market_file(root));
    let entries = jget(&data, &["plugins"]).as_array().map_or(&[][..], Vec::as_slice);
    let off = |e: &&Value| {
        jget(e, &["defaultEnabled"]).as_bool() == Some(false) || strs(jget(e, &["tags"])).contains(&"optional")
    };
    let optional = entries.iter().filter(off);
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

/// The longest line about a skill or a plugin.
const ABOUT: usize = 130;

/// What the language's part ("vi | en | ja") says, without the leading "Beta.": as many whole sentences as fit in
/// `ABOUT` characters; a first sentence that is longer ends at its last clause that fits.
fn short(description: &str, lang: &str) -> String {
    let parts: Vec<&str> = description.split(" | ").map(text::strip).collect();
    let at = match lang {
        "en" => 1,
        "ja" => 2,
        _ => 0,
    };
    // "Beta." stands before the first part only
    let part = parts.get(at.min(parts.len().saturating_sub(1))).copied().unwrap_or("");
    let part = text::strip(part.strip_prefix("Beta.").unwrap_or(part));
    let fits = |s: &str| text::len(s) <= ABOUT;
    let ends = |marks: &'static [char]| {
        part.char_indices().filter_map(move |(i, c)| {
            let after = part.get(i + c.len_utf8()..)?;
            let ended = c == '。' || after.is_empty() || after.starts_with(text::is_space);
            (marks.contains(&c) && ended).then(|| part.get(..i + c.len_utf8())).flatten()
        })
    };
    let whole = std::iter::once(part).chain(ends(&['.', '。']));
    if let Some(s) = whole.map(|s| s.trim_end_matches(['.', '。'])).filter(|s| fits(s)).max_by_key(|s| s.len()) {
        return s.to_owned();
    }
    let clause = ends(&[';', ',', ':', '、']).map(|s| s.trim_end_matches([';', ',', ':', '、'])).filter(|s| fits(s)).last();
    let words = || text::slice(part, 0, Some(ABOUT as isize)).rsplit_once(' ').map_or("", |(s, _)| s);
    format!("{}…", clause.unwrap_or_else(words))
}

struct Env {
    project: PathBuf,
    root: PathBuf,
    enabled: BTreeSet<String>,
    /// A cloud session of Claude Code: its machine does not outlive it.
    cloud: bool,
}

fn help(env: &Env, lang: &str, json: bool) {
    let market = marketplace(&env.root);
    let (mut rows, mut lines) = (Vec::new(), Vec::new());
    for (name, folder) in plugin_folders(&env.root) {
        let meta = plugin_meta(&folder).map(|(_, m)| m).unwrap_or_default();
        let base = folder.join("skills");
        let mut subs = list_dir(&base);
        subs.sort();
        let on = env.enabled.contains(&name);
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
    let router_on = env.enabled.contains(ROUTER);
    let found = plugin_folders(&env.root);
    let plugins: Vec<String> = env.enabled.iter().filter(|n| found.contains_key(*n)).cloned().collect();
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

struct Step {
    text: String,
    command: Option<String>,
    /// "todo", "done" or "note" (nothing to do now)
    state: &'static str,
}

fn step(state: &'static str, text: impl Into<String>, command: Option<String>) -> Step {
    Step { text: text.into(), command, state }
}

/// What Q Kit keeps in the Claude home; uninstalling a plugin leaves it there.
fn data_left(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = list_dir(&home.join("qkit")).into_iter().map(|n| format!("qkit/{n}")).collect();
    names.sort();
    names.extend(["qkit.auto.json", "ai-skills.auto.json"].iter().filter(|n| home.join(n).is_file()).map(|n| (*n).to_owned()));
    names
}

/// The block that `q setup plugin core` writes into `CLAUDE.md`: a step only when a plugin that it names is on; done
/// when the block names every one of them.
fn guide_step(env: &Env) -> Option<Step> {
    let on: Vec<&str> = ["q-code", "q-design"].into_iter().filter(|n| env.enabled.contains(*n)).collect();
    if on.is_empty() {
        return None;
    }
    let text = std::fs::read(env.project.join("CLAUDE.md")).unwrap_or_default();
    let text = String::from_utf8_lossy(&text).into_owned();
    let block = text.split_once("<!-- BEGIN qkit:q-core").and_then(|(_, b)| b.split_once("<!-- END qkit:q-core"));
    let named = |b: &str| on.iter().all(|n| b.contains(&format!("`{n}:")));
    if block.is_some_and(|(b, _)| named(b)) {
        return Some(step("done", "CLAUDE.md says when to open a Q Kit skill", None));
    }
    let text = "a short block in CLAUDE.md: when a Q Kit skill fits the task, open it, also after a process skill of \
                another set (optional, dry run first)";
    let command = format!("q setup plugin core --target \"{}\" --plugins {}", env.project.display(), on.join(","));
    Some(step("todo", text, Some(command)))
}

/// The plan. `claude plugin …` commands, not `/plugin …`: Claude can run them too. Writes nothing.
fn setup_steps(env: &Env, home: &Path) -> Vec<Step> {
    let found = plugin_folders(&env.root);
    let market = marketplace(&env.root);
    let optional = off_by_default(&env.root);
    let project = env.project.display();
    let scope = if env.cloud { "user" } else { "project" };
    let install = |name: &str| Some(format!("claude plugin install {name}@{market} --scope {scope}"));
    let mut steps = vec![step("todo", "check the installs", Some(format!("q doctor --root \"{project}\"")))];
    if env.cloud {
        let text = "cloud session: this machine is temporary, and plugins named in the project's settings are not loaded \
                    here. To keep them, add the plugins to the claude.ai account (they arrive as <plugin>@synced) or put \
                    the install commands below into the setup script of the environment";
        steps.push(step("note", text, None));
    }
    if env.enabled.contains(ROUTER) {
        steps.push(step("done", format!("router {ROUTER} enabled"), None));
    } else {
        steps.push(step("todo", "enable the router (reminder lines of every plugin)", install(ROUTER)));
    }
    for name in found.keys().filter(|n| *n != ROUTER) {
        if env.enabled.contains(name) {
            steps.push(step("done", format!("plugin {name} enabled"), None));
        } else {
            let label = if optional.contains(name) { "optional, off by default" } else { "optional" };
            steps.push(step("todo", format!("plugin {name} ({label})"), install(name)));
        }
    }
    for name in found.keys().filter(|n| FOLDER_PLUGINS.contains(&n.as_str())) {
        let text = format!("folder install of {name} instead of the plugin (optional, dry run first)");
        let command = format!("q setup plugin {} --target \"{project}\"", name.trim_start_matches("q-"));
        steps.push(step("todo", text, Some(command)));
    }
    steps.extend(guide_step(env));
    steps.push(step("todo", "view or change the auto reminders", Some("q auto status".into())));
    steps.push(step("todo", "start a new session so that hook changes load", None));
    let left = data_left(home);
    let left = if left.is_empty() { "no data yet".to_owned() } else { left.join(", ") };
    let text = format!(
        "to remove Q Kit later: this command once per plugin, with the scope it was installed in; what stays in {} and can \
         be deleted by hand: {left}",
        home.display()
    );
    steps.push(step("note", text, Some(format!("claude plugin uninstall {ROUTER}@{market} --scope {scope}"))));
    steps
}

fn setup(env: &Env, json: bool) {
    let steps = setup_steps(env, &router::claude_home());
    if json {
        let steps: Vec<Value> = steps
            .into_iter()
            .map(|s| obj! {"step" => s.text, "command" => s.command, "done" => s.state == "done", "state" => s.state})
            .collect();
        print_json(&obj! {"schema" => 1, "marketplace" => marketplace(&env.root), "cloud" => env.cloud, "steps" => steps});
        return;
    }
    for (i, s) in steps.iter().enumerate() {
        out::line(&format!("{}. [{}] {}", i + 1, s.state, s.text));
        if let Some(c) = &s.command {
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
    let on = enabled(router::enabled_plugins(&project), listed_plugins(&project).as_ref());
    let cloud = router::env("CLAUDE_CODE_REMOTE").as_deref() == Some("true");
    let env = Env { enabled: on, project, root, cloud };
    match cmd.as_str() {
        "help" => help(&env, a.value("lang").unwrap_or("vi"), a.flag("json")),
        "status" => status(&env, a.flag("json")),
        _ => setup(&env, a.flag("json")),
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with plugins side by side, as `~/.claude/plugins/synced/<account>/<id>/`.
    fn tree(plugins: &[(&str, &str)]) -> PathBuf {
        let top = qlib::fs::temp_dir("qcore-").unwrap();
        for (folder, name) in plugins {
            let meta = top.join("plugins").join(folder).join(".claude-plugin");
            std::fs::create_dir_all(&meta).unwrap();
            std::fs::write(meta.join("plugin.json"), format!(r#"{{"name": "{name}", "version": "4.0.0"}}"#)).unwrap();
        }
        top
    }

    fn names(on: &BTreeSet<String>) -> Vec<&str> {
        on.iter().map(String::as_str).collect()
    }

    #[test]
    fn only_q_plugins_are_listed() {
        let top = tree(&[("1f", "q-core"), ("2a", "q-kb"), ("3c", "someone-else")]);
        let found = plugin_folders(&top.join("plugins").join("1f"));
        assert_eq!(found.keys().collect::<Vec<_>>(), ["q-core", "q-kb"]);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn a_description_is_cut_where_it_still_says_enough() {
        let code = "Review code chỉ đọc, mọi ngôn ngữ: đạt card / ticket chưa. Không tìm bug chung. | Read-only code review, any \
                    language: use for a verdict on a change against its card / ticket and project rules. Not a bug hunt. | コードレビュー, 規約";
        assert_eq!(short(code, "vi"), "Review code chỉ đọc, mọi ngôn ngữ: đạt card / ticket chưa. Không tìm bug chung");
        assert!(short(code, "en").ends_with("project rules. Not a bug hunt"), "{}", short(code, "en"));
        assert_eq!(short(code, "ja"), "コードレビュー, 規約");
        let beta = "Beta. Làm rõ yêu cầu. | Beta. Make a request clear: ask first. | 要件定義。次の文。";
        assert_eq!(short(beta, "vi"), "Làm rõ yêu cầu");
        assert_eq!(short(beta, "en"), "Make a request clear: ask first");
        assert_eq!(short(beta, "ja"), "要件定義。次の文");
        assert_eq!(short("Beta tests for v1.2 files", "en"), "Beta tests for v1.2 files", "one part, no end mark");
        // too long: whole sentences first, then a clause, then words
        let long = "word ".repeat(40);
        assert_eq!(short(&format!("One. {long}"), "vi"), "One");
        assert_eq!(short(&format!("Design; web: a, b; {long}"), "vi"), "Design; web: a, b…");
        let cut = short(&long, "vi");
        assert!(cut.ends_with("word…") && text::len(&cut) <= ABOUT + 1, "{cut}");
        assert_eq!(short("", "vi"), "");
    }

    /// Every plugin and skill of this repository says something of its own, in each language.
    #[test]
    fn every_line_of_the_help_says_something() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-core");
        for (name, folder) in plugin_folders(&root) {
            let about = plugin_meta(&folder).unwrap().1.get("description").and_then(Value::as_str).unwrap().to_owned();
            let base = folder.join("skills");
            let skills = list_dir(&base).into_iter().filter_map(|s| skill_info(&base.join(s))).map(|s| (s.name, s.about));
            for (skill, about) in skills.chain([(String::new(), about)]) {
                for lang in LANGS {
                    let line = short(&about, lang);
                    assert!(!line.starts_with("Beta") && !line.is_empty(), "{name}:{skill} {lang}: {line}");
                    assert!(text::len(&line) <= ABOUT + 1, "{name}:{skill} {lang}: {line}");
                }
            }
        }
    }

    #[test]
    fn the_list_beats_the_settings_files() {
        let files = || BTreeSet::from(["q-kb".to_owned(), "q-flow".to_owned()]);
        assert_eq!(names(&enabled(files(), None)), ["q-flow", "q-kb"], "no claude command");
        let list = r#"[{"id": "q-core@synced", "enabled": true}, {"id": "q-kb@qkit", "enabled": false},
                       {"id": "other@x", "enabled": true}, {"id": "q-write@a", "enabled": false},
                       {"id": "q-write@b", "enabled": true}, {"id": 7}, "x"]"#;
        let list = pyjson::loads(list).unwrap();
        assert_eq!(names(&enabled(files(), Some(&list))), ["q-core", "q-flow", "q-write"]);
    }

    #[test]
    fn the_nearest_settings_file_decides() {
        let top = tree(&[]);
        let claude = top.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(claude.join("settings.json"), r#"{"enabledPlugins": {"q-kb@qkit": true, "q-flow@qkit": true}}"#).unwrap();
        std::fs::write(claude.join("settings.local.json"), r#"{"enabledPlugins": {"q-kb@qkit": false}}"#).unwrap();
        assert_eq!(names(&router::enabled_plugins(&top)), ["q-flow"]);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn default_enabled_false_is_optional() {
        let top = tree(&[("q-core", "q-core")]);
        let market = top.join(".claude-plugin");
        std::fs::create_dir_all(&market).unwrap();
        let body = r#"{"name": "qkit", "plugins": [{"name": "q-core"}, {"name": "q-lab", "defaultEnabled": false},
                       {"name": "q-kb", "defaultEnabled": true}, {"name": "q-video", "tags": ["optional"]}]}"#;
        std::fs::write(market.join("marketplace.json"), body).unwrap();
        assert_eq!(names(&off_by_default(&top.join("plugins").join("q-core"))), ["q-lab", "q-video"]);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn the_shipped_defaults() {
        let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-core");
        assert_eq!(names(&off_by_default(&core)), ["q-lab", "q-motion", "q-research", "q-video"]);
    }

    #[test]
    fn setup_names_the_block_of_claude_md() {
        let top = tree(&[("q-core", "q-core"), ("q-code", "q-code"), ("q-design", "q-design")]);
        let app = top.join("app");
        std::fs::create_dir_all(&app).unwrap();
        let env = |on: &[&str]| Env {
            project: app.clone(),
            root: top.join("plugins").join("q-core"),
            enabled: on.iter().map(|n| (*n).to_owned()).collect(),
            cloud: false,
        };
        assert!(guide_step(&env(&["q-core", "q-kb"])).is_none(), "nothing to name");
        let todo = guide_step(&env(&["q-core", "q-design", "q-code"])).unwrap();
        assert_eq!(todo.state, "todo");
        assert!(todo.command.unwrap().ends_with("--plugins q-code,q-design"));
        // the user's own text about the skill is not the block
        let write = |t: &str| std::fs::write(app.join("CLAUDE.md"), t).unwrap();
        write("Use `q-code:change`.\n");
        assert_eq!(guide_step(&env(&["q-code"])).unwrap().state, "todo");
        write("Mine\n<!-- BEGIN qkit:q-core -->\nopen it: change `q-code:change`.\n<!-- END qkit:q-core -->\n");
        assert_eq!(guide_step(&env(&["q-code"])).unwrap().state, "done");
        assert_eq!(guide_step(&env(&["q-code", "q-design"])).unwrap().state, "todo", "q-design came later");
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn setup_prints_commands_that_run() {
        let top = tree(&[("q-core", "q-core"), ("q-kb", "q-kb"), ("q-lab", "q-lab")]);
        let home = top.join("home");
        std::fs::create_dir_all(home.join("qkit").join("state")).unwrap();
        let mut env = Env {
            project: top.join("app"),
            root: top.join("plugins").join("q-core"),
            enabled: BTreeSet::from(["q-kb".to_owned()]),
            cloud: false,
        };
        let commands = |env: &Env| -> Vec<String> {
            setup_steps(env, &home).into_iter().filter_map(|s| s.command).filter(|c| c.starts_with("claude")).collect()
        };
        assert_eq!(
            commands(&env),
            [
                "claude plugin install q-core@qkit --scope project",
                "claude plugin install q-lab@qkit --scope project",
                "claude plugin uninstall q-core@qkit --scope project",
            ]
        );
        let last = |env: &Env| setup_steps(env, &home).pop().unwrap().text;
        assert!(last(&env).contains("qkit/state"), "{}", last(&env));
        assert!(!setup_steps(&env, &home).iter().any(|s| s.text.contains("cloud")));
        env.cloud = true;
        assert!(setup_steps(&env, &home).iter().any(|s| s.text.starts_with("cloud session") && s.state == "note"));
        assert_eq!(commands(&env).first().unwrap(), "claude plugin install q-core@qkit --scope user");
        assert!(!top.join("app").exists(), "nothing is written");
        std::fs::remove_dir_all(&top).unwrap();
    }
}
