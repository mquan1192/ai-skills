//! `test_e2_pack_trust.py`: a data pack is untrusted input. Unsafe ID patterns and unsafe paths make the pack IGNORED; only
//! Markdown is indexed from the data folder of a pack, whatever `text_formats` / `source_paths` say.

use crate::d_packs::{build, loaded, manifest, own_config, project, write_pack};
use crate::support::{Tmp, names, put};
use qkb::core::{Cfg, s, strs};
use qkb::packs::{self, unsafe_pattern};
use qlib::obj;
use qlib::pyjson::{Value, loads};
use std::time::{Duration, Instant};

#[test]
fn safe_patterns() {
    for pattern in ["OP-\\d{3}", "C-\\d{2,3}", "[a-z]+-\\d+", "(OP|C)-\\d+", "(?:ab)+", "[1-9]x", "RQ-\\d+(?:\\.\\d+)?"] {
        assert_eq!(unsafe_pattern(pattern), None, "{pattern}");
    }
}

#[test]
fn unsafe_patterns() {
    let long = "A".repeat(201);
    for (pattern, word) in [
        ("(a+)+$", "nested"),
        ("((a+))*", "nested"),
        ("(a|aa)+", "nested"),
        ("(\\w*x)*", "nested"),
        ("(x{1,9}){2,}", "nested"),
        ("([a-z]+)*-1", "nested"),
        ("x*", "empty"),
        ("(", "compile"),
        ("(a)\\1", "back-reference"),
        ("(?P<n>a)(?P=n)", "back-reference"),
        ("(a)?(?(1)b|c)", "back-reference"),
        ("", "length"),
        (&long, "length"),
    ] {
        let why = unsafe_pattern(pattern).unwrap_or_default();
        assert!(why.contains(word), "{pattern}: {why}");
    }
    // Python also passes the number 5: here a pattern that is not a string is a key of the wrong type.
    let (_, state) = state(&project(), r#"{"issue_id_patterns": [5]}"#);
    assert!(state.starts_with("IGNORED"), "{state}");
}

#[test]
fn check_is_fast_on_hostile_pattern() {
    let started = Instant::now();
    assert!(unsafe_pattern(&format!("{}a+{}", "(".repeat(90), ")+".repeat(90))).is_some());
    assert!(started.elapsed() < Duration::from_millis(500));
}

fn state(t: &Tmp, extra: &str) -> (Cfg, String) {
    write_pack(t, "lib", &manifest(extra));
    loaded(t)
}

#[test]
fn unsafe_issue_pattern_ignored() {
    let (cfg, state) = state(&project(), r#"{"issue_id_patterns": ["LB-\\d{3}", "(a+)+$"]}"#);
    assert_eq!(state, "IGNORED (unsafe ID pattern (nested or alternated repetition))");
    assert_eq!(strs(&cfg, "issue_id_patterns"), ["OWN-\\d+"]); // nothing of the pack is merged
    assert!(!strs(&cfg, "glossary_paths").contains(&"kb/lib/glossary.md"));
}

#[test]
fn unsafe_id_pattern_ignored() {
    let (cfg, state) = state(&project(), r#"{"id_patterns": {"requirement": ["RQ-\\d+"], "route": ["(\\w|\\d)+R"]}}"#);
    assert!(state.starts_with("IGNORED (unsafe ID pattern"), "{state}");
    assert_eq!(cfg["id_patterns"], obj! {});
}

#[test]
fn back_reference_ignored() {
    let (_, state) = state(&project(), r#"{"issue_id_patterns": ["(LB)-\\1"]}"#);
    assert_eq!(state, "IGNORED (unsafe ID pattern (back-reference))");
}

#[test]
fn safe_pack_still_ok() {
    let (cfg, state) = state(&project(), "{}");
    assert_eq!(state, "OK");
    assert!(strs(&cfg, "issue_id_patterns").contains(&"LB-\\d{3}"));
}

#[test]
fn unsafe_paths_ignored() {
    let t = project();
    for (key, path) in [
        ("glossary_files", "../own/notes.md".to_owned()),
        ("history_paths", "/etc/x.md".to_owned()),
        ("glossary_files", "C:/x.md".to_owned()),
        ("history_paths", "../../x.md".replace('/', "\\")),
        ("glossary_files", "glossary.json".to_owned()),
    ] {
        let extra = qkb::core::json_text(&obj! {key => vec![path.as_str()]});
        let (cfg, state) = state(&t, &extra);
        let expected = state.starts_with("IGNORED (unsafe path") || state == "IGNORED (glossary file is not Markdown)";
        assert!(expected, "{path}: {state}");
        assert_eq!(strs(&cfg, "issue_id_patterns"), ["OWN-\\d+"]);
    }
}

/// `own_config` with more keys (JSON).
fn configure(t: &Tmp, extra: &str) {
    let mut config = own_config().as_object().unwrap().clone();
    config.extend(loads(extra).unwrap().as_object().unwrap().clone());
    t.configure(&Value::Object(config));
}

#[test]
fn only_markdown_indexed_from_pack_folder() {
    let t = project();
    put(&t.0, "kb/lib/run.ps1", "Write-Host loaderx\n");
    put(&t.0, "kb/lib/data.json", "{\"k\": \"loaderjson\"}\n");
    put(&t.0, "kb/lib/notes.txt", "loadertxt\n");
    put(&t.0, "kb/lib/tool.py", "print('loaderpy')\n");
    put(&t.0, "kb/own/extra.txt", "ownertxt\n");
    configure(&t, r#"{"text_formats": [".json", ".txt"], "source_paths": ["src", "kb"]}"#);
    let f = build(t);
    let files = f.rows("SELECT path FROM files");
    let files = names(&files, "path");
    assert!(files.contains(&"kb/lib/guide.md"));
    assert!(files.contains(&"kb/own/extra.txt")); // a local folder: text formats as configured
    for path in ["kb/lib/run.ps1", "kb/lib/data.json", "kb/lib/notes.txt", "kb/lib/tool.py"] {
        assert!(!files.contains(&path), "{path}");
        assert_eq!(f.store.scope.category(path), None, "{path}");
    }
}

#[test]
fn ignored_pack_folder_still_markdown_only() {
    let t = project();
    write_pack(&t, "lib", &manifest(r#"{"issue_id_patterns": ["(a+)+$"]}"#));
    put(&t.0, "kb/lib/notes.txt", "loadertxt\n");
    configure(&t, r#"{"text_formats": [".txt"]}"#);
    let f = build(t);
    assert!(s(packs::entries(&f.store.cfg)[0], "state").starts_with("IGNORED"));
    assert_eq!(f.store.scope.category("kb/lib/notes.txt"), None);
    assert_eq!(f.store.scope.category("kb/lib/guide.md"), Some("markdown"));
}

#[test]
fn route_keywords_carry_over() {
    let t = project();
    let mut data = manifest("{}").as_object().unwrap().clone();
    data.remove("query_routes");
    data.insert("route_keywords".into(), loads(r#"{"impact": {"vi": ["hỏng gì nếu"]}}"#).unwrap());
    write_pack(&t, "lib", &Value::Object(data));
    let (cfg, state) = loaded(&t);
    assert_eq!(state, "OK");
    assert!(cfg["query_routes"]["impact"]["vi"].as_array().unwrap().contains(&"hỏng gì nếu".into()));
}
