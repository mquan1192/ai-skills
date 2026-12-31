//! Port of plugins/q-flow/setup/install.py @c5b2de3c996e: the q-flow data of a project (config, model table,
//! CLAUDE.md pointer) and, with `--folder`, its skills and hooks.
//!
//! 4.0.0 (Rust): no script is copied any more; the hooks call `.claude/qkit/bin/`. The files of a Python install are
//! in its install record, so an update removes them (backed up) or keeps the edited ones.

use crate::core::plug::{self, Plugin, Run};
use crate::core::{self, FileItem, InstallError, Op, Owned, Package, Plan, Res, Src};
use crate::migrate_v3::{self, Moves, Obj, norm_mode, short};
use qlib::args::{Args, Opt, Spec};
use qlib::err::QErr;
use qlib::i18n::Strings;
use qlib::pyjson::{self, Map, Value, truthy};
use qlib::{config, fs as qfs, obj, out};
use std::path::{Path, PathBuf};

pub const NAME: &str = "q-flow";
const STATE: &str = ".workflow";
pub const CONFIG: &str = ".workflow/workflow.config.json";
/// The value of `paths.scripts`; the key stays in the config format.
const SCRIPTS_DEST: &str = ".workflow/scripts";
const FRAGMENT: &str = "templates/CLAUDE-fragment.md";
const FRAGMENT_MAX: usize = 400;
const COMPACT: &str = "templates/compact-instructions.md";
const CONFIG_EXAMPLE: &str = "config/workflow.config.example.json";
const CONFIG_TEAM: &str = "config/workflow.config.team.json";
const MODELS: &str = "config/models.json";
const MODELS_DEST: &str = ".workflow/models.json";
/// Price table and agent template of `q flow ma-run`.
const API_FILES: [(&str, &str); 2] = [
    ("config/prices.json", ".workflow/prices.json"),
    ("templates/agents/agent.example.json", ".workflow/agents/agent.json"),
];
const OLD_BLOCK: &str = "<!-- BEGIN workflow-skill-bundle -->";
const GITIGNORE: &str = "local/\nbackup/\npending/\n*.local.json\nlog/turns/\ntasks/.lock\n";
const GITIGNORE_DEST: &str = ".workflow/.gitignore";
/// New in 4.0.0: also added to a `.gitignore` that the user edited.
const LOCK_LINE: &str = "tasks/.lock";
/// The skill as a folder install and as the plugin name it.
const CARD_FOLDER: &str = "flow-card";
const CARD_PLUGIN: &str = "q-flow:card";
const FOLDER_MARK: &str = ".claude/skills/flow-card/SKILL.md";
/// State the package makes in the project; removed on uninstall (backed up first).
const STATE_DIRS: [&str; 2] = [".workflow/local", ".workflow/pending"];
const LEGACY_TEAM_KEYS: [&str; 6] = ["roles", "session_map_file", "report", "sprint", "docs", "stale"];
const INIT_PATH_KEYS: [&str; 4] = ["cards", "process_docs", "roles_docs", "lead"];
/// Kept on uninstall, one "Kept" line each: (config key holding the path or "", fixed path, string key).
const KEEP: [(&str, &str, &str); 8] = [
    ("", CONFIG, "flow.install.kept_config"),
    ("team.session_map_file", "", "flow.install.kept_config"),
    ("paths.cards", "", "flow.install.kept_data"),
    ("paths.process_docs", "", "flow.install.kept_data"),
    ("paths.lead", "", "flow.install.kept_data"),
    ("paths.process_log", "", "flow.install.kept_data"),
    ("paths.trash", "", "flow.install.kept_data"),
    ("", ".workflow/backup", "flow.install.kept_backup"),
];
/// The last two are the names of version 1 (setup/rename-map.json).
const OWNED: [Owned; 7] = [
    Owned { script: "flow_context.py", hook: Some("flow-context") },
    Owned { script: "flow_clearguard.py", hook: Some("flow-clearguard") },
    Owned { script: "flow_turnlog.py", hook: Some("flow-turnlog") },
    Owned { script: "flow_donewatch.py", hook: Some("flow-donewatch") },
    Owned { script: "flow_agentlog.py", hook: Some("flow-agentlog") }, // never was a Python script: only its key
    Owned { script: "turnlog.py", hook: None },
    Owned { script: "ctxwatch.py", hook: None },
];
const KINDS: [&str; 2] = ["local", "cloud"];
/// Copied from q-flow autonomy.py (K-1: no call between crates).
pub const ENV_QUESTION: &str = "QUESTION env: does this project run on this machine (local) or in a cloud session \
     (cloud)? The installer records the answer once: q setup apply ... --env local|cloud";

static I18N: [(&str, &str); 3] = [
    ("vi", include_str!("data/flow-i18n/vi.json")),
    ("en", include_str!("data/flow-i18n/en.json")),
    ("ja", include_str!("data/flow-i18n/ja.json")),
];

const OPTS: &[Opt] = &[
    Opt::value("target").help("the project folder (required)"),
    Opt::flag("apply").help("write; without it nothing is written"),
    Opt::value("mode").choices(&["solo", "multi", "team"]).help("team = old name of multi"),
    Opt::value("language").choices(&["auto", "vi", "en", "ja"]),
    Opt::flag("init-data").help("create the card templates; multi mode also the lead folder and role files"),
    Opt::flag("turnlog").help("optional turn log hooks; kept on later runs until --no-turnlog"),
    Opt::flag("no-turnlog"),
    Opt::flag("donewatch").help("optional reminder to send a [DONE] / [BLOCKED]; kept until --no-donewatch"),
    Opt::flag("no-donewatch"),
    Opt::flag("agents-md").help("also write AGENTS.md; kept until --no-agents-md"),
    Opt::flag("no-agents-md"),
    Opt::flag("folder").help("folder install: skills and hooks in .claude/; kept until --no-folder"),
    Opt::flag("no-folder"),
    Opt::flag("with-compact").help("add the Compact instructions to the CLAUDE.md block"),
    Opt::flag("no-compact"),
    Opt::flag("adopt").help("take over files with the same name that the install record does not list"),
    Opt::flag("uninstall"),
    Opt::value("rollback").help("undo the run with this backup stamp"),
    Opt::flag("list-backups"),
    Opt::flag("migrate-only").help("only move .workflow/workflow.config.json to schema 3"),
    Opt::value("backup-dir").help("with --migrate-only --apply: where the old file is copied"),
    Opt::flag("json").help("with --migrate-only: one JSON object on stdout"),
    Opt::value("env").choices(&KINDS).help("where the project runs: environment.kind (asked once)"),
    Opt::value("source").help("install from this Q Kit repository"),
];
const SPEC: Spec = Spec::new("q setup plugin flow", OPTS, &[]);

fn parse(argv: &[String]) -> Result<Option<Args>, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(None) };
    if a.value("target").is_none() {
        return Err(QErr::usage("the following arguments are required: --target"));
    }
    let pairs = [
        ("turnlog", "no-turnlog"),
        ("donewatch", "no-donewatch"),
        ("agents-md", "no-agents-md"),
        ("folder", "no-folder"),
        ("with-compact", "no-compact"),
    ];
    plug::exclusive(&a, &pairs)?;
    if (a.value("backup-dir").is_some() || a.flag("json")) && !a.flag("migrate-only") {
        return Err(QErr::usage("--backup-dir and --json need --migrate-only"));
    }
    Ok(Some(a))
}

// ---------------------------------------------------------------- configuration

fn embedded(text: &str) -> Obj {
    match pyjson::loads(text) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// `config/workflow.config.example.json`: schema 3, the same keys in every mode.
fn config_template(p: &Plugin) -> Obj {
    let own = config::read_json(&p.path(CONFIG_EXAMPLE)).0;
    own.unwrap_or_else(|| embedded(include_str!("data/workflow.config.example.json")))
}

/// Old top-level keys that now live under "team": the fixed list plus the keys of the team template that are not
/// also top-level keys of the example.
fn team_keys(p: &Plugin, template: &Obj) -> Vec<String> {
    let own = config::read_json(&p.path(CONFIG_TEAM)).0.filter(|d| d.get("team").is_some_and(Value::is_object));
    let data = own.unwrap_or_else(|| embedded(include_str!("data/workflow.config.team.json")));
    let mut keys: Vec<String> = LEGACY_TEAM_KEYS.iter().map(|k| (*k).to_owned()).collect();
    for k in data.get("team").and_then(Value::as_object).into_iter().flat_map(Map::keys) {
        if !template.contains_key(k) && !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    keys
}

/// None, "", {} or [].
fn empty(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(Value::Array(l)) => l.is_empty(),
        Some(Value::Object(m)) => m.is_empty(),
        _ => false,
    }
}

/// Add the keys of `base` that `data` lacks (nested too); values already there stay. `roles` is the user's own map.
fn fill(data: &mut Obj, base: &Obj) {
    for (key, value) in base {
        match (data.get_mut(key), value) {
            (None, v) => {
                data.insert(key.clone(), v.clone());
            }
            (Some(Value::Object(d)), Value::Object(b)) if key != "roles" => fill(d, b),
            _ => {}
        }
    }
}

fn text_of(v: &Value) -> String {
    v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned)
}

/// `data[group][key] = value`; a group that is missing or not an object becomes one.
fn set_in(data: &mut Obj, group: &str, key: &str, value: Value) {
    match data.get_mut(group) {
        Some(Value::Object(g)) => {
            g.insert(key.to_owned(), value);
        }
        _ => {
            data.insert(group.to_owned(), obj! {key => value});
        }
    }
}

/// Move schema 1 keys to their schema 2 place.
fn map_legacy(data: &mut Obj, team_keys: &[String]) -> Vec<(String, String, String)> {
    let mut moved = Vec::new();
    for old in ["approval_name", "owner_name"] {
        if let Some(value) = data.shift_remove(old)
            && !data.contains_key("approver")
            && config::valid("approver", &value)
        {
            moved.push((old.to_owned(), "approver".to_owned(), text_of(&value)));
            data.insert("approver".into(), value);
        }
    }
    if let Some(mut value) = data.shift_remove("writing_style_skill") {
        if matches!(value.as_str(), Some("q-doc-edit" | "q-writing-style")) {
            value = Value::from("writing-style");
        }
        let now = data.get("integrations").and_then(|i| i.get("writing_style_skill"));
        if empty(now) || now.and_then(Value::as_str) == Some("auto") {
            let to = "integrations.writing_style_skill".to_owned();
            moved.push(("writing_style_skill".into(), to, text_of(&value)));
            set_in(data, "integrations", "writing_style_skill", value);
        }
    }
    // top-level team keys exist only in schema 1; schema 3 has its own top-level "report"
    let schema1 = data.get("schema").is_none_or(|v| schema_text(v) == "1");
    for key in team_keys.iter().filter(|_| schema1) {
        let Some(value) = data.shift_remove(key) else { continue };
        if empty(data.get("team").and_then(|t| t.get(key))) {
            moved.push((key.clone(), format!("team.{key}"), short(&value)));
            set_in(data, "team", key, value);
        }
    }
    let scripts = Value::from(SCRIPTS_DEST);
    if let Some(paths) = data.get_mut("paths").and_then(Value::as_object_mut)
        && paths.get("scripts").is_some_and(|s| *s != scripts)
    {
        moved.push(("paths.scripts".into(), "paths.scripts".into(), SCRIPTS_DEST.into()));
        paths.insert("scripts".into(), scripts);
        let line = Value::from(format!("{SCRIPTS_DEST}/"));
        if let Some(protected) = data.get_mut("protected_paths").and_then(Value::as_array_mut)
            && !protected.contains(&line)
        {
            protected.push(line);
        }
    }
    moved
}

/// `str(schema)` for the values that count: 1 and "1".
fn schema_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => pyjson::number(n),
        other => pyjson::repr(other),
    }
}

/// Schema 1 → 2 → 3, then the missing schema 3 keys added.
fn migrate_data(p: &Plugin, existing: Option<&Obj>) -> (Obj, Moves) {
    let mut data = existing.cloned().unwrap_or_default();
    let template = config_template(p);
    let keys = team_keys(p, &template);
    let mut moved = map_legacy(&mut data, &keys);
    if !data.contains_key("mode") && existing.and_then(|e| e.get("schema")).and_then(Value::as_i64) == Some(1) {
        data.insert("mode".into(), Value::from("multi")); // the old workflow bundle was for teams only
    }
    let mut m = migrate_v3::map_v3(&mut data);
    fill(&mut data, &template);
    data.insert("schema".into(), Value::from(migrate_v3::SCHEMA));
    moved.append(&mut m.moved);
    m.moved = moved;
    (data, m)
}

/// `environment.kind` when it is local or cloud, else "".
fn environment_of(cfg: Option<&Obj>) -> String {
    let kind = cfg.and_then(|c| c.get("environment")).and_then(|e| e.get("kind")).and_then(Value::as_str);
    let kind = qlib::text::strip(kind.unwrap_or("")).to_lowercase();
    if KINDS.contains(&kind.as_str()) { kind } else { String::new() }
}

fn env_question(env: Option<&str>, existing: Option<&Obj>) -> bool {
    env.is_none() && environment_of(existing).is_empty()
}

/// True for a plain relative path inside the project.
fn plain_rel(v: Option<&Value>) -> bool {
    let Some(s) = v.and_then(Value::as_str) else { return false };
    let s = s.replace('\\', "/");
    let s = qlib::text::strip(&s);
    let drive = s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && s.as_bytes().get(1) == Some(&b':');
    !s.is_empty()
        && !s.starts_with('/')
        && !drive
        && s.trim_matches('/').split('/').all(|p| !matches!(p, "" | "." | ".."))
}

fn clean_rel(v: Option<&Value>) -> String {
    let s = v.map(text_of).unwrap_or_default().replace('\\', "/");
    qlib::text::strip(&s).trim_matches('/').to_owned()
}

/// `tiers.table` of the config, the default when unset; None when it is not a plain relative path.
fn models_dest(cfg: &Obj) -> Option<String> {
    let table = cfg.get("tiers").and_then(|t| t.get("table"));
    if empty(table) {
        return Some(MODELS_DEST.to_owned());
    }
    plain_rel(table).then(|| clean_rel(table))
}

/// The first setting that is not a plain relative path: (key, value).
fn bad_path(cfg: &Obj) -> Option<(String, String)> {
    let shown = |v: Option<&Value>| v.map_or_else(|| "None".to_owned(), text_of);
    let paths = cfg.get("paths");
    for key in INIT_PATH_KEYS.iter().chain(&["process_log"]) {
        let v = paths.and_then(|p| p.get(key));
        if !plain_rel(v) {
            return Some((format!("paths.{key}"), shown(v)));
        }
    }
    let table = cfg.get("tiers").and_then(|t| t.get("table"));
    models_dest(cfg).is_none().then(|| ("tiers.table".to_owned(), shown(table)))
}

// ---------------------------------------------------------------- package

/// The options of this run, or the earlier choice.
struct Choice {
    folder: bool,
    turnlog: bool,
    donewatch: bool,
    agents: bool,
    compact: bool,
}

fn choices(a: &Args, raw: Option<&Obj>, target: &Path) -> Choice {
    let have = core::read_record(target, STATE).ok().flatten();
    let have = core::record_files(have.as_ref());
    let on = |group: &str, key: &str| raw.and_then(|r| r.get(group)).and_then(|g| g.get(key)) == Some(&Value::Bool(true));
    let pick = |yes: &str, no: &str, old: bool| a.flag(yes) || (!a.flag(no) && old);
    Choice {
        folder: pick("folder", "no-folder", have.contains_key(FOLDER_MARK)),
        turnlog: pick("turnlog", "no-turnlog", on("turnlog", "enabled")),
        donewatch: pick("donewatch", "no-donewatch", on("donewatch", "enabled")),
        agents: pick("agents-md", "no-agents-md", have.contains_key("AGENTS.md")),
        compact: pick("with-compact", "no-compact", on("context", "compact_instructions")),
    }
}

/// Hook entries of this run. `router`: q-core is on and gives the context line, so `flow-context` is left out; the
/// clear guard stays (silent unless `clearguard.enabled`).
fn hooks(c: &Choice, router: bool) -> Map<String, Value> {
    let mut out: Vec<(&str, Vec<Value>)> = Vec::new();
    let mut add = |event: &'static str, matcher: Option<&str>, args: &str| {
        let group = plug::hook_group(event, matcher, args);
        match out.iter_mut().find(|(e, _)| *e == event) {
            Some((_, l)) => l.push(group),
            None => out.push((event, vec![group])),
        }
    };
    if c.folder {
        if !router {
            add("UserPromptSubmit", None, "flow-context");
        }
        add("PreToolUse", Some("mcp__.*clear_session"), "flow-clearguard");
    }
    if c.turnlog {
        for event in ["UserPromptSubmit", "Stop", "SubagentStop"] {
            add(event, None, "flow-turnlog");
        }
        add("SubagentStop", None, "flow-agentlog");
    }
    if c.donewatch {
        add("Stop", None, "flow-donewatch");
    }
    out.into_iter().map(|(e, l)| (e.to_owned(), Value::Array(l))).collect()
}

fn read_text(p: &Plugin, rel: &str) -> Res<String> {
    qfs::read_text(&p.path(rel)).map_err(|e| InstallError::raw(format!("{rel}: {}", e.msg)))
}

/// The Compact instructions of the mode: the part between `<!-- <mode> -->` and `<!-- /<mode> -->`.
fn read_compact(p: &Plugin, multi: bool) -> Res<String> {
    let text = read_text(p, COMPACT)?;
    let want = if multi { "team" } else { "solo" };
    text.split_once(&format!("<!-- {want} -->"))
        .and_then(|(_, t)| t.split_once(&format!("<!-- /{want} -->")))
        .map(|(t, _)| t.trim_matches(['\r', '\n']).to_owned())
        .ok_or_else(|| InstallError::raw(format!("{COMPACT}: no {want} part")))
}

/// The `CLAUDE.md` block names the skill as this install type calls it: one name, without the note of the template
/// about the other install type.
fn name_skill(text: &str, folder: bool) -> String {
    let text = text.replace(CARD_PLUGIN, CARD_FOLDER);
    let text = text.replace(&format!("`{CARD_FOLDER}` (folder install: `{CARD_FOLDER}`)"), &format!("`{CARD_FOLDER}`"));
    if folder { text } else { text.replace(CARD_FOLDER, CARD_PLUGIN) }
}

/// `.workflow/.gitignore`, and whether it holds the user's own lines: a file that the user edited stays theirs and
/// only gets the new line.
fn gitignore(target: &Path) -> Res<(Vec<u8>, bool)> {
    let ours = || (GITIGNORE.as_bytes().to_vec(), false);
    let record = core::read_record(target, STATE)?;
    let known = core::record_files(record.as_ref());
    let path = core::safe_join(target, GITIGNORE_DEST)?;
    let (Some(was), true) = (known.get(GITIGNORE_DEST), path.is_file()) else { return Ok(ours()) };
    let mut data = core::read_bytes(&path)?;
    let text = String::from_utf8_lossy(&data).into_owned();
    let there = text.lines().any(|l| l.trim().trim_start_matches('/') == LOCK_LINE);
    let edited = core::content_sha(&data, Some(GITIGNORE_DEST)) != *was;
    if !core::record_user(record.as_ref()).contains(GITIGNORE_DEST) && (!edited || there) {
        return Ok(ours());
    }
    if !there {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let open = !data.is_empty() && !data.ends_with(b"\n");
        data.extend_from_slice(format!("{}{LOCK_LINE}{eol}", if open { eol } else { "" }).as_bytes());
    }
    Ok((data, true))
}

/// The merged `.gitignore` replaces the edited one in place (backed up first) and stays on uninstall.
fn merge_ignore(plan: &mut Plan) {
    for f in plan.files.iter_mut().filter(|f| f.dest == GITIGNORE_DEST) {
        f.user = true;
        if f.op == Op::KeepUser {
            f.op = Op::Update;
            plan.pending.retain(|(d, _)| d != GITIGNORE_DEST);
        }
    }
}

type Files = Vec<(Src, String)>;

/// Templates for `--init-data` whose destination does not exist yet, and the destinations already there.
fn init_files(p: &Plugin, target: &Path, cfg: &Obj, multi: bool) -> (Files, Vec<String>) {
    let at = |key: &str| clean_rel(cfg.get("paths").and_then(|p| p.get(key)));
    let mut wanted = p.tree("templates/cards", &at("cards"));
    if multi {
        wanted.extend(p.tree("templates/lead", &at("lead")));
        wanted.extend(p.tree("templates/roles", &at("roles_docs")));
        let docs = at("process_docs");
        for (src, name) in [
            ("ROLES.md", "ROLES.md"),
            ("NAMES.md", "NAMES.md"),
            ("RULES-HISTORY.md", "RULES-HISTORY.md"),
            ("POLICY.default.md", "POLICY.md"),
        ] {
            let src = format!("templates/{src}");
            if p.path(&src).is_file() {
                wanted.push(p.file(&src, &format!("{docs}/{name}")));
            }
        }
    }
    let there = |dest: &str| dest.split('/').fold(target.to_path_buf(), |p, x| p.join(x)).symlink_metadata().is_ok();
    let (kept, files): (Files, Files) = wanted.into_iter().partition(|(_, d)| there(d));
    (files, kept.into_iter().map(|(_, d)| d).collect())
}

fn uninstall_package(source: Option<&str>) -> Package {
    let p = Plugin::or_name(NAME, source);
    Package { name: p.name, version: p.version, state_dir: STATE.into(), owned: OWNED.to_vec(), ..Package::default() }
}

// ---------------------------------------------------------------- plan edits

fn item(plan: &Plan, dest: &str) -> Res<FileItem> {
    let path = core::safe_join(&plan.target, dest)?;
    let old = Some(core::content_sha(&core::read_bytes(&path)?, Some(dest)));
    Ok(FileItem { op: Op::Remove, dest: dest.to_owned(), src: None, old, new: None, user: false })
}

/// A folder of the project that is a real folder at its own place (no link, no junction).
fn real_dir(target: &Path, rel: &str) -> Option<PathBuf> {
    let base = core::safe_join(target, rel).ok()?;
    let same = |p: PathBuf| qfs::normcase(&p.to_string_lossy());
    (base.is_dir() && !qfs::is_link(&base) && same(qfs::realpath(&base)) == same(qfs::abspath(&base))).then_some(base)
}

/// Uninstall: the hook state and pending copies go away too, backed up like every other file.
fn remove_state(plan: &mut Plan) -> Res<()> {
    for folder in STATE_DIRS {
        let Some(base) = real_dir(&plan.target, folder) else { continue };
        for rel in plug::walk_all(&base) {
            let dest = format!("{folder}/{rel}");
            let Ok(path) = core::safe_join(&plan.target, &dest) else { continue };
            if plan.files.iter().any(|f| f.dest == dest) || qfs::is_link(&path) || !path.is_file() {
                continue;
            }
            plan.look(&dest)?;
            plan.files.push(item(plan, &dest)?);
        }
    }
    Ok(())
}

/// After an uninstall: remove the state folders that hold no file any more. A link is never followed.
fn prune_state_dirs(target: &Path) {
    fn prune(dir: &Path) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() && !qfs::is_link(&e.path()) {
                prune(&e.path());
            }
        }
        // refuses a folder that is not empty
        let _ = std::fs::remove_dir(dir);
    }
    STATE_DIRS.iter().filter_map(|f| real_dir(target, f)).for_each(|d| prune(&d));
}

/// True when the oldest backup that names `rel` says it did not exist before.
fn created_by_package(target: &Path, rel: &str) -> bool {
    let folder = target.join(STATE).join(core::BACKUP);
    for stamp in core::list_backups(target, STATE).unwrap_or_default() {
        let data = config::read_json(&folder.join(stamp).join(core::BACKUP_MANIFEST)).0.unwrap_or_default();
        for e in data.get("entries").and_then(Value::as_array).into_iter().flatten() {
            if e.get("path").and_then(Value::as_str) == Some(rel) {
                return e.get("before").is_none_or(Value::is_null);
            }
        }
    }
    false
}

/// Uninstall: `CLAUDE.md` and `settings.json` that the install created and that would be left empty go away.
fn drop_empty_created(plan: &mut Plan) -> Res<()> {
    let mut gone = Vec::new();
    for b in plan.blocks.iter_mut().filter(|b| b.op == Op::Remove) {
        let blank = b.data.as_ref().is_some_and(|d| d.iter().all(u8::is_ascii_whitespace));
        if blank && created_by_package(&plan.target, &b.file) {
            b.data = None;
            gone.push(b.file.clone());
        }
    }
    if let Some(s) = &mut plan.settings
        && s.data.as_ref().is_some_and(|d| pyjson::loads_bytes(d).is_ok_and(|v| v == obj! {}))
        && created_by_package(&plan.target, core::SETTINGS)
    {
        s.data = None;
        gone.push(core::SETTINGS.to_owned());
    }
    for dest in gone {
        plan.files.push(item(plan, &dest)?);
    }
    Ok(())
}

/// (string key, path) of what an uninstall leaves in the project on purpose.
fn kept_items(target: &Path) -> Vec<(&'static str, String)> {
    let raw = config::read_json(&target.join(CONFIG)).0.map(Value::Object).unwrap_or(Value::Null);
    let mut out: Vec<(&'static str, String)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (key, fixed, string) in KEEP {
        let mut rel = fixed.to_owned();
        if !key.is_empty() {
            let mut node = key.split('.').try_fold(&raw, |n, part| n.get(part)).filter(|v| !v.is_null());
            if key == "team.session_map_file" {
                node = node.or_else(|| raw.get("session_map_file")); // schema 1 place
            }
            rel = if plain_rel(node) { clean_rel(node) } else { String::new() };
        }
        let path = rel.split('/').fold(target.to_path_buf(), |p, x| p.join(x));
        if rel.is_empty() || seen.contains(&rel) || path.symlink_metadata().is_err() {
            continue;
        }
        out.push((string, format!("{rel}{}", if path.is_dir() { "/" } else { "" })));
        seen.push(rel);
    }
    out
}

/// `--init-data` files are the user's; the user's files the package no longer ships and the config are kept and not
/// reported.
fn keep_user_files(plan: &mut Plan, init: &[String]) {
    for f in plan.files.iter_mut().filter(|f| init.contains(&f.dest)) {
        f.user = true;
    }
    plug::keep_configs(plan, &[CONFIG]);
    plan.files.retain(|f| !(f.user && f.op == Op::KeepOrphan));
}

/// The config is merged, not replaced: an edited or unknown file is updated in place (backed up first).
fn merge_config(plan: &mut Plan) {
    for f in plan.files.iter_mut().filter(|f| f.dest == CONFIG) {
        match f.op {
            Op::KeepUser => {
                f.op = Op::Update;
                plan.pending.retain(|(d, _)| d != CONFIG);
            }
            Op::Foreign => {
                f.op = Op::Adopt;
                f.user = true;
                plan.blocked.retain(|(_, fields)| plug::blocked_path(fields) != Some(CONFIG));
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- --migrate-only

/// Result of `--migrate-only`: exit code and the JSON object of `--json`.
pub struct Migrated {
    pub code: i32,
    pub info: Obj,
}

/// Schema 1 / 2 / 3 config → schema 3, nothing else touched. The old file is copied byte for byte into the backup
/// folder before it is replaced. Code 0 done, nothing to do or no config; 1 refused, nothing written.
pub fn migrate_only(
    source: Option<&str>,
    target: &Path,
    env: Option<&str>,
    apply: bool,
    backup_dir: Option<&Path>,
) -> Result<Migrated, QErr> {
    let path = target.join(STATE).join("workflow.config.json");
    let info = obj! {
        "status" => "ok", "config" => CONFIG, "from_schema" => Value::Null, "to_schema" => migrate_v3::SCHEMA,
        "changed" => false, "moved" => Value::Array(vec![]), "dropped" => Value::Array(vec![]),
        "unknown" => Value::Array(vec![]), "backup" => Value::Null, "applied" => false, "environment" => Value::Null,
        "env_question" => Value::Null,
    };
    let Value::Object(mut info) = info else { return Err(QErr::failed("migrate-only: no result")) };
    let refused = |mut info: Obj, why: String| {
        info.insert("status".into(), Value::from("refused"));
        info.insert("reason".into(), Value::from(why));
        Ok(Migrated { code: 1, info })
    };
    if let Err(e) = core::check_link(target, CONFIG) {
        return refused(info, e.english());
    }
    if !path.is_file() {
        info.insert("status".into(), Value::from("absent"));
        return Ok(Migrated { code: 0, info });
    }
    let (raw, err) = config::read_json(&path);
    let Some(raw) = raw else { return refused(info, err.unwrap_or_default()) };
    let schema = raw.get("schema").cloned().unwrap_or(Value::from(1));
    info.insert("from_schema".into(), schema.clone());
    if !matches!(schema_text(&schema).as_str(), "1" | "2" | "3") {
        return refused(info, format!("unknown schema {}", pyjson::repr(&schema)));
    }
    let plugin = Plugin::or_name(NAME, source);
    let (mut data, m) = migrate_data(&plugin, Some(&raw));
    if let Some(env) = env {
        set_in(&mut data, "environment", "kind", Value::from(env));
    }
    let kind = environment_of(Some(&data));
    info.insert("environment".into(), if kind.is_empty() { Value::Null } else { Value::from(kind) });
    if env_question(env, Some(&raw)) {
        info.insert("env_question".into(), Value::from(ENV_QUESTION));
    }
    if let Some(mode) = raw.get("mode").filter(|v| !v.is_null())
        && norm_mode(mode.as_str()).is_none()
    {
        return refused(info, format!("unknown mode {}", pyjson::repr(mode)));
    }
    let row = |l: &[&String]| Value::Array(l.iter().map(|s| Value::from((*s).clone())).collect());
    info.insert("moved".into(), Value::Array(m.moved.iter().map(|(a, b, c)| row(&[a, b, c])).collect()));
    info.insert("dropped".into(), Value::Array(m.dropped.iter().map(|(a, b)| row(&[a, b])).collect()));
    info.insert("unknown".into(), Value::from(m.unknown));
    let changed = data != raw;
    info.insert("changed".into(), Value::Bool(changed));
    if changed && apply {
        let clock = qlib::time::Clock::system();
        let stamp = qlib::time::strftime_local(&clock, "%Y%m%d-%H%M%S")?;
        let folder = backup_dir.map_or_else(|| target.join(STATE).join(core::BACKUP).join(stamp), Path::to_path_buf);
        std::fs::create_dir_all(&folder)?;
        let copy = folder.join("workflow.config.json");
        let before = qfs::read_bytes(&path)?;
        core::write_like(&copy, &before, Some(&path))?;
        info.insert("backup".into(), Value::from(copy.to_string_lossy().into_owned()));
        if qfs::read_bytes(&copy)? != before {
            return refused(info, format!("backup copy differs from {CONFIG}"));
        }
        core::write_bytes(&path, plug::dump(&Value::Object(data)).as_bytes())?;
        info.insert("applied".into(), Value::Bool(true));
    }
    Ok(Migrated { code: 0, info })
}

fn migrate_main(a: &Args, target: &Path) -> Result<i32, QErr> {
    let backup = a.value("backup-dir").map(|d| qfs::abspath(Path::new(d)));
    let Migrated { code, info } = migrate_only(a.value("source"), target, a.value("env"), a.flag("apply"), backup.as_deref())?;
    if a.flag("json") {
        out::line(&pyjson::dumps(&Value::Object(info), pyjson::Opts::utf8()));
        return Ok(code);
    }
    let text = |k: &str| info.get(k).map(text_of).unwrap_or_default();
    let rows = |k: &str| info.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let cell = |r: &Value, i: usize| r.get(i).map(text_of).unwrap_or_default();
    if text("status") == "absent" {
        out::line(&format!("migrate-only: OK - no {CONFIG} - nothing to change"));
        return Ok(0);
    }
    if text("status") == "refused" {
        out::line(&format!("migrate-only: REFUSED - {}", text("reason")));
        return Ok(code);
    }
    let (moved, dropped, unknown) = (rows("moved"), rows("dropped"), rows("unknown"));
    for r in &moved {
        out::line(&format!("  moved   {} -> {} = {}", cell(r, 0), cell(r, 1), cell(r, 2)));
    }
    for r in &dropped {
        out::line(&format!("  dropped {} = {}", cell(r, 0), cell(r, 1)));
    }
    for k in &unknown {
        out::line(&format!("  WARN unknown key {} (kept)", text_of(k)));
    }
    if info.get("env_question").is_some_and(truthy) {
        out::line(ENV_QUESTION);
    }
    let state = if info.get("applied").is_some_and(truthy) {
        format!("written, backup {}", text("backup"))
    } else if info.get("changed").is_some_and(truthy) {
        "dry run (add --apply)".to_owned()
    } else {
        "nothing to change".to_owned()
    };
    out::line(&format!(
        "migrate-only: OK - schema {} -> {} - {} moved - {} dropped - {} unknown - {state}",
        text("from_schema"),
        text("to_schema"),
        moved.len(),
        dropped.len(),
        unknown.len(),
    ));
    Ok(code)
}

// ---------------------------------------------------------------- main

/// `q setup plugin flow …`. Exit 0 done or dry run, 1 error, 2 stopped or bad use.
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = parse(argv)? else { return Ok(0) };
    let target_arg = a.value("target").unwrap_or("");
    let target = qfs::abspath(Path::new(target_arg));
    if a.flag("migrate-only") {
        return migrate_main(&a, &target);
    }
    let (cfg, language, shown) = plug::languages(&target, Some(CONFIG), a.value("language"));
    let strings = plug::strings(&I18N, &shown);
    let v1_mode = cfg.source("mode") == Some("default");
    Ok(install(&a, target_arg, &target, language.as_deref(), v1_mode, &strings)
        .unwrap_or_else(|e| plug::failed(&e, &strings)))
}

fn install(
    a: &Args,
    target_arg: &str,
    target: &Path,
    language: Option<&str>,
    mode_unset: bool,
    strings: &Strings,
) -> Res<i32> {
    let source = a.value("source");
    let say = |key: &str, fields: &[(&str, &str)]| out::line(&strings.t(key, fields));
    let old = uninstall_package(source);
    if let Some(code) = plug::undo(target, &old, a.flag("list-backups"), a.value("rollback"), strings)? {
        return Ok(code);
    }
    let record_rel = format!("{STATE}/{}", core::RECORD);
    if config::read_json(&target.join(&record_rel)).0.is_some_and(|d| !d.contains_key("schema")) {
        say("flow.install.v1_record", &[("path", &record_rel)]);
        return Ok(2);
    }
    let run = |plan: &Plan, next: Option<&str>| {
        let r = Run {
            apply: a.flag("apply"),
            target_arg,
            word: "flow",
            pending_counts: true,
            backup_key: Some("flow.install.backup"),
            next_key: next,
        };
        plug::run(plan, strings, &r)
    };
    if a.flag("uninstall") {
        let mut plan = core::plan_uninstall(target, &old)?;
        keep_user_files(&mut plan, &[]);
        let stopped = !plan.blocked.is_empty();
        if !stopped {
            remove_state(&mut plan)?;
            drop_empty_created(&mut plan)?;
        }
        let code = run(&plan, None);
        if a.flag("apply") && code == 0 && !stopped {
            prune_state_dirs(target);
        }
        if !stopped {
            kept_items(target).iter().for_each(|(key, path)| say(key, &[("path", path)]));
        }
        return Ok(code);
    }

    let p = plug::plugin(NAME, source)?;
    // before anything else is read from the plugin
    let mut rels = p.sources(&["templates", "skills"]);
    let single = [CONFIG_EXAMPLE, CONFIG_TEAM, MODELS, "config/prices.json"];
    rels.extend(single.iter().filter(|r| p.path(r).is_file()).map(|r| (*r).to_owned()));
    let bad = p.check(&rels).unwrap_or(rels);
    if let Some(first) = bad.first() {
        say("flow.install.manifest_bad", &[("count", &bad.len().to_string()), ("path", first)]);
        return Ok(2);
    }
    let raw = config::read_json(&target.join(CONFIG)).0;
    let c = choices(a, raw.as_ref(), target);
    let fragment = name_skill(read_text(&p, FRAGMENT)?.trim_matches(['\r', '\n']), c.folder);
    let size = qlib::text::len(&fragment);
    if size > FRAGMENT_MAX {
        let f = [("count", &*size.to_string()), ("limit", &*FRAGMENT_MAX.to_string())];
        say("flow.install.fragment_long", &f);
        return Ok(2);
    }
    let raw_mode = raw.as_ref().and_then(|r| r.get("mode"));
    let schema1 = raw.as_ref().and_then(|r| r.get("schema")).and_then(Value::as_i64) == Some(1);
    // the old workflow bundle was for teams only
    let v1_team = a.value("mode").is_none() && schema1 && raw_mode.is_none() && mode_unset;
    let mode = if v1_team {
        "multi"
    } else {
        norm_mode(a.value("mode")).or_else(|| norm_mode(raw_mode.and_then(Value::as_str))).unwrap_or("solo")
    };
    let multi = mode == "multi";

    let (mut new, mut moves) = migrate_data(&p, raw.as_ref());
    if let Some(env) = a.value("env") {
        set_in(&mut new, "environment", "kind", Value::from(env));
    }
    new.insert("mode".into(), Value::from(mode));
    if let Some(l) = language {
        new.insert("language".into(), Value::from(l));
    }
    set_in(&mut new, "turnlog", "enabled", Value::Bool(c.turnlog));
    set_in(&mut new, "donewatch", "enabled", Value::Bool(c.donewatch));
    if empty(new.get("project_name")) {
        new.insert("project_name".into(), Value::from(plug::project_name(target)));
    }
    if let Some(ctx) = new.get_mut("context").and_then(Value::as_object_mut) {
        ctx.insert("compact_instructions".into(), Value::Bool(c.compact));
    }

    say("flow.install.title", &[("version", &p.version), ("target", &target.to_string_lossy())]);
    if let Some((setting, path)) = bad_path(&new) {
        say("flow.install.bad_path", &[("setting", &setting), ("path", &path)]);
        return Ok(2);
    }
    let mut files: Files = Vec::new();
    if c.folder || c.turnlog || c.donewatch {
        files.extend(plug::bin_files(source)?);
    }
    files.push((Src::Bytes(plug::dump(&Value::Object(new.clone())).into_bytes()), CONFIG.to_owned()));
    let (ignore, own_lines) = gitignore(target)?;
    files.push((Src::Bytes(ignore), GITIGNORE_DEST.to_owned()));
    if let Some(table) = models_dest(&new).filter(|_| p.path(MODELS).is_file()) {
        files.push(p.file(MODELS, &table)); // a newer release brings a newer table
    }
    files.extend(API_FILES.iter().filter(|(s, _)| p.path(s).is_file()).map(|(s, d)| p.file(s, d)));
    if c.folder {
        for skill in ["card", "tasks"].iter().take(if multi { 2 } else { 1 }) {
            let name = format!("flow-{skill}");
            files.extend(p.skill(skill, &name, &format!(".claude/skills/{name}"))?.0);
        }
    }
    if c.agents {
        files.push(p.file("templates/AGENTS.md", "AGENTS.md"));
    }
    let (init, init_kept) = if a.flag("init-data") { init_files(&p, target, &new, multi) } else { Default::default() };
    let init_dests: Vec<String> = init.iter().map(|(_, d)| d.clone()).collect();
    files.extend(init);
    let block = if c.compact { format!("{fragment}\n\n{}", read_compact(&p, multi)?) } else { fragment };
    let package = Package {
        name: p.name.clone(),
        version: p.version.clone(),
        state_dir: STATE.into(),
        files,
        hooks: hooks(&c, c.folder && plug::router_on(target)),
        allow: Vec::new(),
        owned: OWNED.to_vec(),
        blocks: vec![("CLAUDE.md".into(), block)],
    };

    let shown = new.get("language").map(text_of).unwrap_or_default();
    say("flow.install.mode", &[("mode", mode), ("language", &shown)]);
    if env_question(a.value("env"), raw.as_ref()) {
        out::line(ENV_QUESTION);
    }
    say(if c.folder { "flow.install.kind_folder" } else { "flow.install.kind_plugin" }, &[]);
    if v1_team {
        moves.moved.insert(0, ("schema 1".into(), "mode".into(), mode.into()));
    }
    for (old, new, value) in &moves.moved {
        say("flow.install.legacy_key", &[("old", old), ("new", new), ("value", value)]);
    }
    for (old, value) in &moves.dropped {
        out::line(&format!("  dropped {old} = {value}"));
    }
    for key in &moves.unknown {
        out::line(&format!("  WARN unknown key {key} (kept)"));
    }
    if let Some(first) = init_kept.first() {
        say("flow.install.init_kept", &[("count", &init_kept.len().to_string()), ("path", first)]);
    }
    let claude = std::fs::read(target.join("CLAUDE.md")).unwrap_or_default();
    if String::from_utf8_lossy(&claude).contains(OLD_BLOCK) {
        say("flow.install.v1_block", &[("path", "CLAUDE.md")]);
    }
    let mut plan = core::plan_install(target, &package, a.flag("adopt"))?;
    keep_user_files(&mut plan, &init_dests);
    merge_config(&mut plan);
    if own_lines {
        merge_ignore(&mut plan);
    }
    Ok(run(&plan, Some(if c.folder { "flow.install.next_folder" } else { "flow.install.next" })))
}
