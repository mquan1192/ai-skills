//! `test_b0_project.py`: `--project` filter and `project` field.

use crate::support::{Fixture, cfg, files, json, list, put, q_json, results, snapshot};
use qkb::engine::{self, Search};
use qlib::obj;
use qlib::pyjson::Value;
use qlib::re::Re;
use qlib::text::casefold;
use std::collections::BTreeSet;
use std::path::Path;

const CORPUS: [(&str, &str); 4] = [
    ("kb/alpha/a.md", "# Alpha topic\nShared word: invoice. See `b.md`.\n"),
    ("kb/alpha/b.md", "# Alpha second\ninvoice notes.\n"),
    ("kb/beta/c.md", "# Beta topic\ninvoice for beta. See `../alpha/a.md`.\n"),
    ("kb/root.md", "# Root page\ninvoice at the root.\n"),
];

fn build() -> Fixture {
    Fixture::of(&files(&CORPUS), &obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"]})
}

/// Every entry has a path below `folder`.
fn below(entries: &Value, folder: &str) -> bool {
    list(entries).iter().all(|e| e["path"].as_str().unwrap().starts_with(folder))
}

#[test]
fn project_field_default_roots() {
    let f = build();
    let hits = f.search_with("invoice", 10, None);
    let project = |path: &str| {
        let hit = results(&hits).iter().find(|h| h["path"] == path).unwrap();
        hit.get("project").unwrap().clone()
    };
    assert_eq!(project("kb/alpha/a.md"), "alpha");
    assert_eq!(project("kb/beta/c.md"), "beta");
    assert_eq!(project("kb/root.md"), Value::Null); // directly below the root: no project
}

#[test]
fn search_and_explore_filter() {
    let f = build();
    let alpha = f.search_with("invoice", 10, Some("alpha"));
    assert_eq!(alpha["project"], "alpha");
    assert!(!results(&alpha).is_empty());
    assert!(below(&alpha["results"], "kb/alpha/"));
    let explore =
        engine::explore(&f.store, "invoice", Search { top: 5, project: Some("beta"), semantic: None }, 2).unwrap();
    assert!(below(&explore["results"], "kb/beta/"));
    assert!(list(&explore["nodes"]).iter().all(|n| {
        n["project"] == "beta" || n["project"].is_null() || n["path"].as_str().unwrap().starts_with("kb/beta/")
    }));
}

#[test]
fn map_counts_and_filter() {
    let f = build();
    let full = engine::knowledge_map(&f.store, 30, None).unwrap();
    let counts: BTreeSet<(Option<&str>, i64)> =
        list(&full["projects"]).iter().map(|p| (p["project"].as_str(), p["files"].as_i64().unwrap())).collect();
    assert_eq!(counts, BTreeSet::from([(Some("alpha"), 2), (Some("beta"), 1), (None, 1)]));
    assert_eq!(list(&full["projects"]).len(), 3);
    let beta = engine::knowledge_map(&f.store, 30, Some("beta")).unwrap();
    assert!(below(&beta["nodes"], "kb/beta/"));
    assert_eq!(beta["groups"], Value::from(vec![obj! {"category" => "markdown", "files" => 1}]));
}

#[test]
fn related_and_impact_stay_in_project() {
    let f = build();
    let both = f.walk("kb/beta/c.md", 3, "both", false, None);
    assert!(list(&both["nodes"]).iter().any(|n| n["path"] == "kb/alpha/a.md"));
    let only = f.walk("kb/beta/c.md", 3, "both", false, Some("beta"));
    assert!(!list(&only["nodes"]).is_empty());
    assert!(list(&only["nodes"]).iter().all(|n| n["path"] == "kb/beta/c.md"));
    let impact = f.walk("kb/alpha/a.md", 3, "in", true, Some("alpha"));
    assert!(below(&impact["nodes"], "kb/alpha/"));
}

#[test]
fn explicit_project_roots() {
    let f = build();
    let roots =
        obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"], "project_roots" => vec!["kb/alpha"]};
    put(&f.root, ".qkb/config.json", json(&Value::Object(cfg(&roots))));
    let f = f.reopen();
    assert_eq!(f.store.scope.project("kb/alpha/a.md"), None); // file directly under the root
    assert_eq!(f.store.scope.project("kb/beta/c.md"), None); // outside every project root
}

#[test]
fn cli_project_option() {
    let f = build();
    let (code, data) = q_json(&f.root, &["search", "invoice", "--project", "alpha"]);
    assert_eq!(code, 0);
    assert!(below(&data["results"], "kb/alpha/"));
    for command in [&["explore", "invoice"][..], &["map"], &["related", "kb/beta/c.md"], &["impact", "kb/alpha/a.md"]] {
        let (code, data) = q_json(&f.root, &[command, &["--project", "alpha"]].concat());
        assert_eq!(code, 0, "{command:?}: {data}");
    }
}

/// Names from `QKB_FORBIDDEN_NAMES="name1,name2"` are not in the sources; nothing to check when it is unset.
#[test]
fn no_project_name_hard_coded() {
    let names = std::env::var("QKB_FORBIDDEN_NAMES").unwrap_or_default();
    let names: Vec<String> = names.split(',').map(|n| casefold(n.trim())).filter(|n| !n.is_empty()).collect();
    for (path, code) in snapshot(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let code = casefold(&String::from_utf8(code).unwrap());
        for name in &names {
            assert!(!Re::new(&format!(r"\b{name}\b"), 0).unwrap().is_match(&code), "{}: {name}", path.display());
        }
    }
}
