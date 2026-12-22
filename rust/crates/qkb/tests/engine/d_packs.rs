//! `test_d_packs.py`.

use crate::support::{Fixture, Tmp, get, names, put, q, q_json};
use qkb::core::{Cfg, VERSION, load_config, object, s, strs};
use qkb::packs::{self, version_key};
use qkb::{engine, retrieval};
use qlib::obj;
use qlib::pyjson::{self, Opts, Value, loads};

const PAGES: &str = r##"{
    "kb/own/notes.md": "# Own\n## Local page\nSee `main.cpp:1`.\n",
    "kb/lib/guide.md": "# Guide\n## Loader\nThe loader is in `LD/loader.cpp:3` and `gone.cpp:1`. Ticket LB-001 is open.\n## Terms\n- LB-001 · Status: open · Affects: `LD/loader.cpp`\n",
    "kb/lib/glossary.md": "# Glossary\n| English | Vietnamese |\n|---|---|\n| loader | bộ nạp |\n",
    "kb/lib/CHANGELOG.md": "# Changes\nloader renamed.\n",
    "src/main.cpp": "int main() { return 0; }\n"
}"##;

/// The manifest of the sample pack; `route_keywords` is a word list for the hook, which the engine does not read.
const MANIFEST: &str = r#"{
    "format": "kb-data-pack", "format_version": 1, "pack_id": "pk-lib-1", "project": "lib", "title": "Library",
    "kb_version": "2026.11.18-01", "created": "2026-11-18", "previous_version": null, "engine_min": "2.1.0-d2",
    "glossary_files": ["glossary.md"], "history_paths": ["CHANGELOG.md"], "code_aliases": {"LD/": "loader/"},
    "issue_id_patterns": ["LB-\\d{3}"], "id_patterns": {"requirement": ["RQ-\\d+"]},
    "query_routes": {"impact": {"en": ["what breaks if"]}}, "route_keywords": ["loader", "nạp"],
    "source_roots_expected": ["src/lib"]
}"#;

/// `MANIFEST` with other values (JSON).
pub fn manifest(extra: &str) -> Value {
    let mut data = object(MANIFEST);
    data.extend(object(extra));
    Value::Object(data)
}

pub fn write_pack(t: &Tmp, folder: &str, data: &Value) {
    put(&t.0, &format!(".qkb/packs/{folder}/PACK.json"), pyjson::dumps(data, Opts::utf8()));
}

/// Settings of the project before any pack.
pub fn own_config() -> Value {
    loads(r#"{"knowledge_paths": ["kb"], "source_paths": ["src"], "issue_id_patterns": ["OWN-\\d+"]}"#).unwrap()
}

/// The sample project; the pack is in the folder `folder`.
fn project_in(folder: &str) -> Tmp {
    let t = Tmp::project(PAGES, &own_config());
    write_pack(&t, folder, &manifest("{}"));
    put(&t.0, &format!(".qkb/packs/{folder}/CHANGELOG.md"), "# Pack changes\n");
    t
}

pub fn project() -> Tmp {
    project_in("lib")
}

pub fn build(t: Tmp) -> Fixture {
    let f = Fixture::open(t);
    f.update();
    f
}

/// The configuration with its packs and the state of the first pack.
pub fn loaded(t: &Tmp) -> (Cfg, String) {
    let cfg = load_config(&t.0, true).unwrap();
    let state = s(packs::entries(&cfg)[0], "state").to_owned();
    (cfg, state)
}

fn impact_words(cfg: &Cfg) -> Vec<String> {
    cfg["query_routes"]["impact"]["en"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_owned()).collect()
}

fn has(words: &[String], word: &str) -> bool {
    words.iter().any(|w| w == word)
}

// ---------------------------------------------------------------- settings

#[test]
fn settings_merged_own_wins() {
    let t = project();
    let cfg = load_config(&t.0, true).unwrap();
    assert!(strs(&cfg, "glossary_paths").contains(&"kb/lib/glossary.md"));
    assert!(strs(&cfg, "history_paths").contains(&"kb/lib/CHANGELOG.md"));
    assert_eq!(strs(&cfg, "issue_id_patterns"), ["OWN-\\d+", "LB-\\d{3}"]); // local first, then the pack
    assert_eq!(cfg["id_patterns"], obj! {"requirement" => vec!["RQ-\\d+"]});
    assert!(has(&impact_words(&cfg), "what breaks if"));
    assert!(has(&impact_words(&cfg), "impact")); // the defaults stay
    assert_eq!(strs(&cfg, "source_paths"), ["src"]); // never extended by a pack
    let plain = load_config(&t.0, false).unwrap();
    assert!(!plain.contains_key("_packs"));
    assert!(strs(&plain, "glossary_paths").is_empty());
}

#[test]
fn ignored_packs() {
    let t = project();
    for extra in [
        r#"{"format": "zip"}"#,
        r#"{"engine_min": "9.0.0"}"#,
        r#"{"project": "other"}"#,
        r#"{"issue_id_patterns": ["("]}"#,
        r#"{"code_aliases": {"A/": "b.cpp"}}"#,
        r#"{"query_routes": ["x"]}"#,
        r#"{"query_routes": {"impact": ["x"]}}"#,
        r#"{"glossary_files": "g.md"}"#,
        r#"{"issue_fields": {"status": "open"}}"#,
        r#"{"source_roots_expected": "src"}"#,
    ] {
        write_pack(&t, "lib", &manifest(extra));
        let (cfg, state) = loaded(&t);
        assert!(state.starts_with("IGNORED"), "{extra}: {state}");
        assert!(!strs(&cfg, "glossary_paths").contains(&"kb/lib/glossary.md"), "{extra}");
    }
    put(&t.0, ".qkb/packs/lib/PACK.json", "{not json");
    assert!(loaded(&t).1.starts_with("IGNORED"));
}

#[test]
fn version_order() {
    assert!(version_key("2.1.0-c1") < version_key("2.1.0-d2"));
    assert!(version_key("2.1.0-d2") < version_key("2.1.0"));
    assert!(version_key("2.1.0") < version_key("2.2.0-a1"));
    assert!(version_key("2.1.0-c1").is_some());
    assert!(version_key("v2").is_none());
    assert!(version_key(VERSION) >= version_key("2.1.0-d2"));
}

#[test]
fn init_never_writes_pack_settings() {
    let t = project();
    std::fs::remove_file(t.0.join(".qkb/config.json")).unwrap();
    let (code, data) = q_json(&t.0, &["init"]);
    assert_eq!(code, 0, "{data:?}");
    let written = object(&get(&t.0, ".qkb/config.json"));
    assert!(!written.contains_key("_packs"));
    assert_eq!(written["glossary_paths"], Value::from(Vec::<Value>::new()));
}

// ---------------------------------------------------------------- packs of a part of a project

#[test]
fn sub_project_folder() {
    let t = project_in("lib__core");
    write_pack(&t, "lib__core", &manifest(r#"{"sub": "core"}"#));
    let (cfg, _) = loaded(&t);
    let entry = packs::entries(&cfg)[0];
    let found = [s(entry, "folder"), s(entry, "project"), s(entry, "sub"), s(entry, "state")];
    assert_eq!(found, ["lib__core", "lib", "core", "OK"]);
    assert!(packs::of_project(&cfg, Some("lib")).is_some());
    write_pack(&t, "lib__core", &manifest(r#"{"sub": "other"}"#));
    assert!(loaded(&t).1.starts_with("IGNORED"));
    write_pack(&t, "lib__core", &manifest(r#"{"project": "core"}"#));
    assert!(loaded(&t).1.starts_with("IGNORED"));
}

#[test]
fn other_files_in_pack_folder_ignored() {
    let t = project();
    put(&t.0, ".qkb/packs/lib/state.json", "{not json");
    assert_eq!(loaded(&t).1, "OK");
}

#[test]
fn no_crash_on_untrusted_types() {
    let t = project();
    write_pack(&t, "lib", &manifest(r#"{"route_keywords": {"bad": 1}, "query_routes": {"impact": {"en": "x"}}}"#));
    let (code, stdout, stderr) = q(&t.0, &["status", "--format", "json"]);
    assert!(code == 0 && stderr.is_empty(), "{code}: {stderr}");
    assert_eq!(loads(&stdout).unwrap()["state"], "UNVERIFIED");
}

#[test]
fn route_keywords_dict_accepted_list_ignored() {
    let t = project();
    let mut data = object(MANIFEST);
    data.remove("query_routes");
    let mut write = |words: &str| {
        data.insert("route_keywords".into(), loads(words).unwrap());
        write_pack(&t, "lib", &Value::Object(data.clone()));
        loaded(&t)
    };
    let (cfg, state) = write(r#"{"impact": {"en": ["what breaks if"]}}"#);
    assert_eq!(state, "OK");
    assert!(has(&impact_words(&cfg), "what breaks if"));
    assert_eq!(write(r#"["loader"]"#).1, "OK"); // the word list of the hook: not for the engine, not an error
    assert!(write(r#"{"impact": ["x"]}"#).1.starts_with("IGNORED")); // a router table of the wrong shape
}

// ---------------------------------------------------------------- index

#[test]
fn status_lists_packs() {
    let f = build(project());
    for status in [engine::status(&f.store, false).unwrap(), engine::quick_status(&f.store).unwrap()] {
        let entry = status["packs"][0].as_object().unwrap();
        let found = [s(entry, "project"), s(entry, "pack_id"), s(entry, "kb_version"), s(entry, "state")];
        assert_eq!(found, ["lib", "pk-lib-1", "2026.11.18-01", "OK"]);
        assert_eq!(entry["changelog"], ".qkb/packs/lib/CHANGELOG.md");
    }
    assert!(engine::verify(&f.store, true, 30).unwrap()["links"].get("packs").is_some());
}

#[test]
fn pack_settings_used() {
    let f = build(project());
    assert_eq!(names(&f.rows("SELECT label FROM nodes WHERE type='ISSUE'"), "label"), ["LB-001"]);
    let groups = retrieval::analyse(&f.store, "bộ nạp").unwrap().groups;
    assert!(groups.iter().any(|g| has(&g.alternatives, "loader"))); // glossary of the pack
    let history = f.rows("SELECT metadata FROM files WHERE path='kb/lib/CHANGELOG.md'");
    assert_eq!(object(s(&history[0], "metadata"))["qkb_history"], true);
}

/// Resolution of the reference `written` of a page.
fn resolution(f: &Fixture, page: &str, written: &str) -> String {
    let sql = format!("SELECT resolution FROM refs WHERE path='{page}' AND relation='REFERENCES' AND written='{written}'");
    let rows = f.rows(&sql);
    assert!(!rows.is_empty(), "{page} {written}");
    s(&rows[0], "resolution").to_owned()
}

#[test]
fn source_not_on_this_machine() {
    let f = build(project());
    let guide = "kb/lib/guide.md";
    assert_eq!(resolution(&f, guide, "loader/loader.cpp"), "SOURCE_NOT_ON_MACHINE"); // alias LD/ of the pack applied
    assert_eq!(resolution(&f, guide, "gone.cpp"), "SOURCE_NOT_ON_MACHINE");
    assert_ne!(resolution(&f, "kb/own/notes.md", "main.cpp"), "SOURCE_NOT_ON_MACHINE"); // local pages unchanged
    let verified = engine::verify(&f.store, true, 30).unwrap();
    // Two in "Loader" and the Affects line.
    assert_eq!(verified["links"]["code"]["by_resolution"]["SOURCE_NOT_ON_MACHINE"], 3);
    let broken = "SELECT * FROM edges WHERE relation='REFERENCES' AND path='kb/lib/guide.md' AND state='BROKEN'";
    assert!(f.rows(broken).is_empty());
}

#[test]
fn source_present_means_not_found() {
    let t = project();
    std::fs::create_dir_all(t.0.join("src/lib")).unwrap();
    assert_eq!(resolution(&build(t), "kb/lib/guide.md", "gone.cpp"), "NOT_FOUND");
}

#[test]
fn alias_only_for_pack_project() {
    let t = project();
    put(&t.0, "kb/own/more.md", "# More\nSee `LD/x.cpp`.\n");
    let f = build(t);
    let rows = f.rows("SELECT written FROM refs WHERE path='kb/own/more.md' AND relation='REFERENCES'");
    assert_eq!(s(&rows[0], "written"), "LD/x.cpp"); // the alias of the pack is not applied
}

#[test]
fn no_packs_folder() {
    let t = project();
    std::fs::remove_dir_all(t.0.join(".qkb/packs")).unwrap();
    assert!(!load_config(&t.0, true).unwrap().contains_key("_packs"));
    let f = build(t);
    assert_eq!(engine::status(&f.store, false).unwrap()["packs"], Value::from(Vec::<Value>::new()));
}
