//! Port of plugins/q-kb/setup/install.py @af8e53e2a63f: the q-kb data of a project (`kb.config.json`,
//! `.qkb/`), its page templates and, for a folder install, its skills and hooks. It never touches `kb/`.
//!
//! 4.0.0 (Rust): the engine is `q kb`, so no script, library or string table is copied and `qkb_command` is `q kb`.
//! `.qkb/engine/references/` and `.qkb/engine/templates/` stay: the skills and the engine read them in the project.

use crate::core::plug::{self, Plugin, Run};
use crate::core::{self, Owned, Package, Res, Src};
use qlib::args::{Args, Opt, Spec};
use qlib::err::QErr;
use qlib::i18n::Strings;
use qlib::pyjson::{Map, Value};
use qlib::{config, fs as qfs, obj, out};
use std::path::Path;

pub const NAME: &str = "q-kb";
const STATE: &str = ".qkb";
const ENGINE: &str = ".qkb/engine";
/// The command written to `kb.config.json`; the skills read it there.
const QKB_COMMAND: &str = "q kb";
/// The user's settings: never removed by this installer.
const INDEX_CONFIG: &str = ".qkb/config.json";
const USER_CONFIGS: [&str; 2] = ["kb.config.json", INDEX_CONFIG];
const READ_COMMANDS: [&str; 9] =
    ["status", "query", "search", "read", "explore", "related", "path", "impact", "verify"];
const MANAGER: &str = ".qkb/local/kb-manager.json";
const GITIGNORE: &str = "cache/\nexports/\nproposals/\nbackups/\nbackup/\npending/\nlocal/\nmodels/\n";
const ASK_FIRST: [&str; 6] = [
    "policy finding",
    "conflict or reversed user decision",
    "deletion or loosened rule",
    "permissions or settings",
    "unclear source",
    "very large change",
];
/// The last four are the names of version 1 (setup/rename-map.json).
const OWNED: [Owned; 7] = [
    Owned { script: "kb_session.py", hook: Some("kb-session") },
    Owned { script: "kb_route.py", hook: Some("kb-route") },
    Owned { script: "kb_guard.py", hook: Some("kb-guard") },
    Owned { script: "kbwatch.py", hook: None },
    Owned { script: "kbroute.py", hook: None },
    Owned { script: "kbguard.py", hook: None },
    Owned { script: "hook_reminder.py", hook: None },
];

static I18N: [(&str, &str); 3] = [
    ("vi", include_str!("data/kb-i18n/vi.json")),
    ("en", include_str!("data/kb-i18n/en.json")),
    ("ja", include_str!("data/kb-i18n/ja.json")),
];

const OPTS: &[Opt] = &[
    Opt::value("target").help("the project folder (required)"),
    Opt::flag("apply").help("write; without it nothing is written"),
    Opt::flag("init-data").help("data for the plugin only: no skills and no hooks in the project"),
    Opt::flag("plugin").help("the same as --init-data"),
    Opt::value("mode").choices(&config::MODES),
    Opt::flag("manager").help("team mode: this checkout is the KB manager's"),
    Opt::flag("no-manager"),
    Opt::value("manager-folder").help("project folder that gets the kb-update skill in team mode"),
    Opt::value("env").choices(&["local", "cloud"]).help("accepted; 4.0.0 writes the same for both"),
    Opt::flag("guard").help("add the optional tool-use reminders; kept until --no-guard"),
    Opt::flag("no-guard"),
    Opt::flag("allow").help("add permissions.allow lines for the read commands"),
    Opt::value("language").choices(&["auto", "vi", "en", "ja"]),
    Opt::value("docs").choices(&["direct", "kb"]).help("documents the project has: direct = search them as they are (recommended), kb = write KB pages from them"),
    Opt::value("python").help("accepted and not used: 4.0.0 needs no Python"),
    Opt::flag("adopt").help("take over files with the same name that the install record does not list"),
    Opt::flag("uninstall"),
    Opt::value("rollback").help("undo the run with this backup stamp"),
    Opt::flag("list-backups"),
    Opt::value("source").help("install from this Q Kit repository"),
];
const SPEC: Spec = Spec::new("q setup plugin kb", OPTS, &[]);

/// A manager folder as stored: "a/b", "" for the whole checkout; None when it is not a folder inside the project.
fn folder_value(value: &str) -> Option<String> {
    let text = qlib::text::strip(value).replace('\\', "/");
    let drive = text.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && text.as_bytes().get(1) == Some(&b':');
    let parts: Vec<&str> = text.split('/').filter(|p| !matches!(*p, "" | ".")).collect();
    (!text.starts_with('/') && !drive && !parts.contains(&"..")).then(|| parts.join("/"))
}

/// Values taken from the version 1 keys of `kb.config.json`.
#[derive(Default)]
struct V1 {
    mode: Option<&'static str>,
    language: Option<String>,
    moved: Vec<(&'static str, &'static str, String)>,
}

fn v1_values(data: &Map<String, Value>) -> V1 {
    let mut v = V1::default();
    if !data.contains_key("mode")
        && let Some(solo) = data.get("manager").and_then(|m| m.get("solo")).and_then(Value::as_bool)
    {
        let mode = if solo { "solo" } else { "team" };
        v.mode = Some(mode);
        v.moved.push(("manager.solo", "mode", mode.to_owned()));
    }
    if !data.contains_key("language")
        && let Some(reply) = data.get("languages").and_then(|l| l.get("reply"))
        && config::valid("language", reply)
        && let Some(reply) = reply.as_str()
    {
        v.language = Some(reply.to_owned());
        v.moved.push(("languages.reply", "language", reply.to_owned()));
    }
    v
}

fn list(items: &[&str]) -> Value {
    Value::Array(items.iter().map(|s| Value::from(*s)).collect())
}

/// Names of folders that hold documents, in any place of the project; lower case, composed letters (NFC).
const DOCUMENT_FOLDERS: [&str; 29] = [
    "docs", "doc", "documents", "documentation", "document", "wiki", "handbook", "manual", "manuals", "guides", "specs",
    "spec", "requirements", "design-docs", "adr", "adrs", "tài liệu", "tài-liệu", "tài_liệu", "tàiliệu", "tai lieu",
    "tai-lieu", "tai_lieu", "tailieu", "ドキュメント", "資料", "文書", "仕様書", "設計書",
];
/// Folders that are never looked into: other people's code, build results, and the two of the KB layout, whose documents
/// `q-kb:update` takes in.
const NOT_LOOKED_INTO: [&str; 14] = [
    "kb", "projects", "node_modules", "bower_components", "vendor", "third_party", "external", "target", "dist", "build",
    "out", "venv", "env", "site-packages",
];
/// Folders below the project folder that are looked at: `packages/shop/api/docs`.
const DOCUMENT_DEPTH: usize = 4;

fn has_markdown(dir: &Path) -> bool {
    let mut found = false;
    qfs::walk(dir, &mut |w| {
        found |= w.files.iter().any(|f| f.to_lowercase().ends_with(".md"));
        if found {
            w.dirs.clear();
        }
        w.dirs.retain(|d| !d.starts_with('.'));
    });
    found
}

/// The folders of documents that the project has, by path; the README of the root with them. Empty: no such folder.
fn documents(target: &Path) -> Vec<String> {
    let mut found = Vec::new();
    qfs::walk(target, &mut |w| {
        let at = w.dir.strip_prefix(target).map(qfs::as_posix).unwrap_or_default();
        let depth = if at.is_empty() { 0 } else { at.split('/').count() };
        w.dirs.retain(|d| {
            // macOS and some zip tools store the marks apart (NFD)
            let name = qlib::text::nfc(&d.to_lowercase());
            let path = w.dir.join(d);
            if d.starts_with('.') || NOT_LOOKED_INTO.contains(&name.as_str()) || qfs::is_link(&path) {
                return false;
            }
            if DOCUMENT_FOLDERS.contains(&name.as_str()) && has_markdown(&path) {
                found.push(if at.is_empty() { d.clone() } else { format!("{at}/{d}") });
                return false;
            }
            depth + 1 < DOCUMENT_DEPTH
        });
    });
    found.sort();
    if !found.is_empty() && target.join("README.md").is_file() {
        found.push("README.md".to_owned());
    }
    found
}

/// What the project does with the documents it has.
enum Docs {
    /// None found, or an install that exists already and gave no `--docs`: nothing changes.
    Leave,
    /// The index and the search read them where they are.
    Direct(Vec<String>),
    /// They are sources: `q kb changes` lists them until a page names them.
    Kb(Vec<String>),
}

/// Adds the entries that a list of the config lacks.
fn add_entries(list: Option<&mut Value>, entries: &[String]) {
    if let Some(a) = list.and_then(Value::as_array_mut) {
        for e in entries {
            let bare = e.trim_end_matches('/');
            if !a.iter().any(|x| x.as_str().is_some_and(|x| x.trim_end_matches('/') == bare)) {
                a.push(Value::from(e.as_str()));
            }
        }
    }
}

/// Takes the entries out of a list of the config: the documents are sources now.
fn drop_entries(list: Option<&mut Value>, entries: &[String]) {
    if let Some(a) = list.and_then(Value::as_array_mut) {
        a.retain(|x| !x.as_str().is_some_and(|x| entries.iter().any(|e| e.trim_end_matches('/') == x.trim_end_matches('/'))));
    }
}

/// `docs` → `docs/`, a file stays.
fn as_folders(found: &[String]) -> Vec<String> {
    found.iter().map(|f| if f.to_lowercase().ends_with(".md") { f.clone() } else { format!("{f}/") }).collect()
}

/// `kb.config.json`: the existing values kept (version 1 keys converted), the options of this run on top.
fn kb_config(
    existing: Option<&Map<String, Value>>,
    mode: &str,
    language: Option<&str>,
    guard: bool,
    manager_folder: Option<&str>,
    docs: &Docs,
) -> Value {
    let mut data = existing.cloned().unwrap_or_default();
    let language = language.map(str::to_owned).or(v1_values(&data).language);
    // the pages of a new KB are written in the language the user chose; a config that lacks the key had English pages
    let content = language.as_deref().filter(|l| existing.is_none() && *l != "auto").unwrap_or("en").to_owned();
    if let Some(l) = data.get_mut("languages").and_then(Value::as_object_mut) {
        l.shift_remove("reply");
        if l.is_empty() {
            data.shift_remove("languages");
        }
    }
    let hooks = obj! {"mode" => "on", "route" => true, "route_keywords" => list(&[]), "route_id_patterns" => list(&[])};
    let base = obj! {
        "mode" => mode, "language" => language.as_deref().unwrap_or("auto"), "approver" => "user", "kb_root" => "kb",
        "projects_root" => "projects", "qkb_command" => QKB_COMMAND, "work_folder" => ".qkb/work",
        "requests_folder" => ".qkb/work/requests", "locks_folder" => ".qkb/work/locks",
        "staging_folder" => ".qkb/work/staging", "request_prefixes" => list(&["REQ-"]),
        "version_file" => "kb/VERSION", "changelog_file" => "kb/CHANGELOG.md", "policy_file" => "",
        "glossary_files" => list(&[]), "languages" => obj! {"kb_content" => content}, "project_scopes" => obj! {},
        "default_scope" => "all", "manager_folder" => "",
        "search" => obj! {"read_paths" => list(&["kb/"]), "never_read" => list(&["projects/", ".qkb/work/"])},
        "issue_id_patterns" => list(&["OPEN-\\d+", "OP-\\d+"]), "source_labels" => true,
        "ask_first" => list(&ASK_FIRST), "hooks" => hooks.clone(),
    };
    for (key, value) in base.as_object().into_iter().flatten() {
        data.entry(key.clone()).or_insert_with(|| value.clone());
    }
    data.insert("mode".into(), Value::from(mode));
    if let Some(l) = language {
        data.insert("language".into(), Value::from(l));
    }
    data.insert("qkb_command".into(), Value::from(QKB_COMMAND));
    if let Some(f) = manager_folder {
        data.insert("manager_folder".into(), Value::from(f));
    }
    if !data.get("hooks").is_some_and(Value::is_object) {
        data.insert("hooks".into(), hooks);
    }
    if let Some(h) = data.get_mut("hooks").and_then(Value::as_object_mut) {
        h.insert("guard".into(), Value::Bool(guard));
    }
    data.shift_remove("manager"); // version 1 key, converted to mode above
    docs_in_config(&mut data, docs);
    Value::Object(data)
}

/// Writes the choice for the documents into `kb.config.json`, no other key. False: `search.read_paths` is no list.
fn docs_in_config(data: &mut Map<String, Value>, docs: &Docs) -> bool {
    if matches!(docs, Docs::Leave) {
        return true;
    }
    if !data.contains_key("search") {
        data.insert("search".into(), obj! {});
    }
    let Some(search) = data.get_mut("search").and_then(Value::as_object_mut) else { return false };
    if !search.contains_key("read_paths") {
        search.insert("read_paths".into(), list(&["kb/"]));
    }
    let Some(paths) = search.get_mut("read_paths").filter(|x| x.is_array()) else { return false };
    match docs {
        Docs::Leave => {}
        Docs::Direct(found) => {
            add_entries(Some(paths), &as_folders(found));
            data.shift_remove("document_folders");
        }
        Docs::Kb(found) => {
            drop_entries(Some(paths), found);
            data.insert("document_folders".into(), Value::Array(as_folders(found).into_iter().map(Value::from).collect()));
        }
    }
    true
}

/// The same for the scope of the index, `knowledge_paths` of `.qkb/config.json`.
fn docs_in_index(data: &mut Map<String, Value>, docs: &Docs) -> bool {
    let Some(paths) = data.get_mut("knowledge_paths").filter(|x| x.is_array()) else { return matches!(docs, Docs::Leave) };
    match docs {
        Docs::Leave => {}
        Docs::Direct(found) => add_entries(Some(paths), found),
        Docs::Kb(found) => drop_entries(Some(paths), found),
    }
    true
}

/// `--docs` also counts for a config file that the user edited: only the keys of the choice change in it. What else is new
/// in the version of this package stays a copy in `pending/`.
fn docs_in_edited(plan: &mut core::Plan, dest: &str, old: &Map<String, Value>, new: Map<String, Value>) {
    let Some(item) = plan.files.iter_mut().find(|f| f.dest == dest && f.op == core::Op::KeepUser) else { return };
    if *old == new {
        return;
    }
    let data = plug::dump(&Value::Object(new)).into_bytes();
    item.op = core::Op::Update;
    item.new = Some(core::content_sha(&data, Some(dest)));
    plan.pending.retain(|(d, full)| d != dest || *full != data);
    item.src = Some(Src::Bytes(data));
}

/// `page_frontmatter` of a fresh `.qkb/config.json`: the front matter keys that a page of this `type` must have
/// (`q kb verify` warns). The page templates of q-kb own the list; `review_by` is optional and not here.
const PAGE_KEYS: [(&str, &[&str]); 4] = [
    ("decision", &["type", "status", "date", "owner"]),
    ("document", &["type", "owner", "verified"]),
    ("module", &["type", "owner", "verified"]),
    ("topic", &["type", "owner", "verified"]),
];

/// `.qkb/config.json` of a fresh install. `mixed` as in the engine: `en` would switch off the ranking by Vietnamese
/// diacritics.
fn engine_config(project_name: &str) -> Value {
    let pages: Map<String, Value> = PAGE_KEYS.iter().map(|(kind, keys)| ((*kind).to_owned(), list(keys))).collect();
    obj! {
        "project_name" => project_name, "knowledge_paths" => list(&["kb"]), "source_paths" => list(&["projects"]),
        "project_roots" => list(&["kb", "projects"]), "history_paths" => list(&["**/CHANGELOG.md"]),
        "issue_id_patterns" => list(&["OPEN-\\d+", "OP-\\d+"]), "languages" => obj! {"kb_content" => "mixed"},
        "page_frontmatter" => Value::Object(pages),
        "usage_log" => obj! {"path" => "", "query_text" => false, "miss_score" => 0},
    }
}

/// Hook entries of this run. `router`: q-core is on and gives the KB line, so `kb-route` is left out.
fn hooks(folder: bool, guard: bool, router: bool) -> Map<String, Value> {
    let mut out = Map::new();
    let mut add = |event: &str, matcher: Option<&str>, args: &str| {
        out.insert(event.to_owned(), Value::Array(vec![plug::hook_group(event, matcher, args)]));
    };
    if folder {
        add("SessionStart", Some("startup|clear|compact|fork"), "kb-session");
        if !router {
            add("UserPromptSubmit", None, "kb-route");
        }
    }
    if guard {
        add("PreToolUse", Some("Grep|Glob"), "kb-guard pre");
        add("PostToolUse", Some("Bash"), "kb-guard post");
    }
    out
}

/// `--guard` / `--no-guard` of this run, else `hooks.guard` of the config, else guard entries in the install record.
fn guard_wanted(a: &Args, raw: Option<&Map<String, Value>>, target: &Path) -> bool {
    if a.flag("guard") || a.flag("no-guard") {
        return a.flag("guard");
    }
    let set = raw.and_then(|r| r.get("hooks")).and_then(|h| h.get("guard")).and_then(Value::as_bool);
    set.unwrap_or_else(|| {
        let record = core::read_record(target, STATE).ok().flatten().unwrap_or_default();
        let entries = record.get("settings").and_then(|s| s.get("entries")).and_then(Value::as_object);
        entries.is_some_and(|e| e.keys().any(|k| k.contains("|kb_guard.py|")))
    })
}

/// `.qkb/local/kb-manager.json`: `--manager` makes it; an existing one is kept byte for byte unless `--no-manager`.
fn manager_marker(a: &Args, target: &Path) -> Res<Option<Vec<u8>>> {
    let path = target.join(".qkb").join("local").join("kb-manager.json");
    if a.flag("no-manager") {
        return Ok(None);
    }
    if path.is_file() && !qfs::is_link(&path) {
        return core::read_bytes(&path).map(Some);
    }
    Ok(a.flag("manager").then(|| plug::dump(&obj! {"manager" => true}).into_bytes()))
}

/// `--docs`, or for a new install the recommended way: search the documents as they are. A project whose `kb/` holds pages
/// already took them in.
fn documents_choice(a: &Args, target: &Path, installed: bool) -> Docs {
    let given = a.value("docs");
    if given.is_none() && installed || target.join(INDEX_CONFIG).is_file() && given.is_none() {
        return Docs::Leave;
    }
    let found = documents(target);
    match given {
        _ if found.is_empty() => Docs::Leave,
        Some("kb") => Docs::Kb(found.into_iter().filter(|f| f != "README.md").collect()),
        None if has_markdown(&target.join("kb")) => Docs::Kb(found.into_iter().filter(|f| f != "README.md").collect()),
        _ => Docs::Direct(found),
    }
}

/// `q setup plugin kb …`. Exit 0 done or dry run, 1 error, 2 stopped or bad use.
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let Some(target_arg) = a.value("target") else {
        return Err(QErr::usage("the following arguments are required: --target"));
    };
    plug::exclusive(&a, &[("manager", "no-manager"), ("guard", "no-guard")])?;
    if let Some(f) = a.value("manager-folder").filter(|f| folder_value(f).is_none()) {
        let shown = qlib::text::repr(f);
        return Err(QErr::usage(format!(
            "argument --manager-folder: a folder inside the project is needed, e.g. kb-manager (got {shown})"
        )));
    }
    let target = qfs::abspath(Path::new(target_arg));
    let (cfg, language, shown) = plug::languages(&target, Some("kb.config.json"), a.value("language"));
    let strings = plug::strings(&I18N, &shown);
    Ok(install(&a, target_arg, &target, &cfg, language.as_deref(), &strings)
        .unwrap_or_else(|e| plug::failed(&e, &strings)))
}

fn install(
    a: &Args,
    target_arg: &str,
    target: &Path,
    cfg: &config::Config,
    language: Option<&str>,
    strings: &Strings,
) -> Res<i32> {
    let source = a.value("source");
    let say = |key: &str, fields: &[(&str, &str)]| out::line(&strings.t(key, fields));
    let known = Plugin::or_name(NAME, source);
    let mut package = Package {
        name: known.name,
        version: known.version,
        state_dir: STATE.into(),
        owned: OWNED.to_vec(),
        ..Package::default()
    };
    if let Some(code) = plug::undo(target, &package, a.flag("list-backups"), a.value("rollback"), strings)? {
        return Ok(code);
    }
    let mut r = Run {
        apply: a.flag("apply"),
        target_arg,
        word: "kb",
        pending_counts: false,
        backup_key: Some("kb.install.backup"),
        next_key: None,
    };
    if a.flag("uninstall") {
        let mut plan = core::plan_uninstall(target, &package)?;
        let kept = plug::keep_configs(&mut plan, &USER_CONFIGS);
        let code = plug::run(&plan, strings, &r);
        kept.iter().for_each(|p| say("kb.install.kept_config", &[("path", p)]));
        return Ok(code);
    }

    let p = plug::plugin(NAME, source)?;
    let tops = ["engine/references", "templates/pages", "templates/kb"];
    let single = ["templates/kb-policy.default.md", "templates/request.md"];
    let mut rels = p.sources(&tops);
    rels.extend(single.iter().map(|s| (*s).to_owned()));
    rels.extend(p.sources(&["skills/search", "skills/update", "skills/index", "skills/request"]));
    let bad = p.check(&rels).unwrap_or(rels);
    if let Some(first) = bad.first() {
        say("kb.install.manifest_bad", &[("count", &bad.len().to_string()), ("path", first)]);
        return Ok(2);
    }
    let raw = config::read_json(&target.join("kb.config.json")).0;
    let v1 = raw.as_ref().map(v1_values).unwrap_or_default();
    let set = cfg.get_str("mode").unwrap_or("solo");
    let old = v1.mode.filter(|_| cfg.source("mode") == Some("default"));
    let mode = a.value("mode").or(old).unwrap_or(set).to_owned();
    let team = mode == "team";
    if a.flag("manager") && !team {
        say("kb.install.manager_solo", &[]);
        return Ok(2);
    }
    let given = a.value("manager-folder").and_then(folder_value);
    let stored = raw.as_ref().and_then(|r| r.get("manager_folder")).and_then(Value::as_str).and_then(folder_value);
    let manager_folder = given.clone().or(stored).unwrap_or_default();
    let folder = !(a.flag("init-data") || a.flag("plugin"));
    let guard = guard_wanted(a, raw.as_ref(), target);

    let mut files: Vec<(Src, String)> = Vec::new();
    if folder || guard {
        files.extend(plug::bin_files(source)?);
    }
    files.extend(p.tree("engine/references", &format!("{ENGINE}/references")));
    files.extend(p.tree("templates/pages", &format!("{ENGINE}/templates/pages")));
    files.extend(p.tree("templates/kb", &format!("{ENGINE}/templates/kb")));
    files.extend(single.iter().map(|s| p.file(s, &format!("{ENGINE}/{s}"))));
    let docs = documents_choice(a, target, raw.is_some());
    let index = config::read_json(&target.join(INDEX_CONFIG)).0;
    let choice = a.value("docs");
    let (mut own_config, mut own_index) = (raw.clone(), index.clone());
    if let Some(word) = choice {
        // both files or none: the index and the search must name the same documents
        let ok = |own: &mut Option<Map<String, Value>>, rel: &str, set: fn(&mut Map<String, Value>, &Docs) -> bool| match own {
            Some(data) => set(data, &docs),
            None => !target.join(rel).is_file(),
        };
        let bad = [
            ("kb.config.json", ok(&mut own_config, "kb.config.json", docs_in_config)),
            (INDEX_CONFIG, ok(&mut own_index, INDEX_CONFIG, docs_in_index)),
        ];
        if let Some((path, _)) = bad.iter().find(|(_, ok)| !ok) {
            say("kb.install.docs_not_applied", &[("choice", word), ("path", path)]);
            return Ok(2);
        }
        if matches!(docs, Docs::Leave) {
            say("kb.install.docs_none", &[("choice", word)]);
        }
    }
    let config = kb_config(raw.as_ref(), &mode, language, guard, given.as_deref(), &docs);
    files.push((Src::Bytes(plug::dump(&config).into_bytes()), "kb.config.json".into()));
    // an existing file is the user's index scope: left as it is, unless `--docs` says what to do with the documents
    if !target.join(INDEX_CONFIG).is_file() {
        let mut engine = engine_config(&plug::project_name(target));
        engine.as_object_mut().map(|e| docs_in_index(e, &docs));
        files.push((Src::Bytes(plug::dump(&engine).into_bytes()), INDEX_CONFIG.into()));
    } else if let Some(own) = own_index.as_ref().filter(|_| choice.is_some()) {
        files.push((Src::Bytes(plug::dump(&Value::Object(own.clone())).into_bytes()), INDEX_CONFIG.into()));
    }
    files.push((Src::Bytes(GITIGNORE.as_bytes().to_vec()), ".qkb/.gitignore".into()));
    let marker = manager_marker(a, target)?;
    let manager = marker.is_some();
    if let Some(m) = marker {
        files.push((Src::Bytes(m), MANAGER.into()));
    }
    // `skip_skills` of kb.config.json: the skills this project replaces with its own, e.g. ["request"]
    let skip: Vec<&str> = raw
        .as_ref()
        .and_then(|r| r.get("skip_skills"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    for skill in ["search", "update", "index", "request"].iter().filter(|s| folder && !skip.contains(*s)) {
        let at = match (*skill, team) {
            ("request", false) => continue,
            ("update", true) if !manager => continue, // only the KB manager's checkout, in its folder
            ("update", true) if !manager_folder.is_empty() => format!("{manager_folder}/"),
            _ => String::new(),
        };
        let name = format!("kb-{skill}");
        files.extend(p.skill(skill, &name, &format!("{at}.claude/skills/{name}"))?.0);
    }
    package.files = files;
    package.hooks = hooks(folder, guard, folder && plug::router_on(target));
    if a.flag("allow") {
        package.allow = READ_COMMANDS.iter().map(|c| format!("Bash({QKB_COMMAND} {c} *)")).collect();
    }

    say("kb.install.title", &[("version", &package.version), ("target", &target.to_string_lossy())]);
    say("kb.install.mode", &[("mode", &mode), ("language", language.unwrap_or("auto"))]);
    say(if folder { "kb.install.kind_folder" } else { "kb.install.kind_plugin" }, &[]);
    for (old, new, value) in &v1.moved {
        say("kb.install.v1_key", &[("old", old), ("new", new), ("value", value)]);
    }
    let paths = |found: &[String]| found.join(", ");
    match &docs {
        Docs::Leave => {}
        Docs::Direct(found) => {
            say("kb.install.docs_direct", &[("paths", &paths(found))]);
            say("kb.install.docs_other_kb", &[]);
        }
        Docs::Kb(found) => {
            say("kb.install.docs_kb", &[("paths", &paths(found))]);
            say("kb.install.docs_other_direct", &[]);
        }
    }
    // written by an older version: the user's file, so it is only named
    let content = index.as_ref().and_then(|c| c.get("languages")).and_then(|l| l.get("kb_content"));
    if content.and_then(Value::as_str) == Some("en") {
        say("kb.install.content_en", &[("path", INDEX_CONFIG)]);
    }
    let mut plan = core::plan_install(target, &package, a.flag("adopt"))?;
    plug::keep_configs(&mut plan, &USER_CONFIGS);
    if choice.is_some() {
        for (dest, old, new) in [("kb.config.json", &raw, own_config), (INDEX_CONFIG, &index, own_index)] {
            if let (Some(old), Some(new)) = (old, new) {
                docs_in_edited(&mut plan, dest, old, new);
            }
        }
    }
    r.next_key = Some(match (&docs, folder) {
        (Docs::Direct(_), true) => "kb.install.next_docs",
        (Docs::Direct(_), false) => "kb.install.next_docs_plugin",
        (_, true) => "kb.install.next",
        (_, false) => "kb.install.next_plugin",
    });
    Ok(plug::run(&plan, strings, &r))
}
