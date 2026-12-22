//! `test_b0_resolver.py`: ordered path resolver, non-path strings, history_paths.

use crate::support::{Fixture, files, list, results};
use qkb::core::{Row, object};
use qkb::engine;
use qlib::obj;
use qlib::pyjson::{self, Value};

const TOPIC: &str = "kb/alpha/sub/topics/a.md";

const CORPUS: [(&str, &str); 11] = [
    (
        TOPIC,
        "# A\n\
         Same folder: `b.md`.\n\
         Root: `kb/alpha/sub/docs/c.md`.\n\
         Sub-project root: `docs/c.md`.\n\
         Project root: `shared/s.md`.\n\
         Bare unique: `deep.md`.\n\
         Bare ambiguous: `twin.md`.\n\
         Missing: `nothing-here.md`.\n\
         Outside index: `notes/outside.md`.\n\
         Pattern: `*.md`, placeholder `<name>.md`, prose `a b.md`.\n\
         Code: `tool.py`.\n",
    ),
    ("kb/alpha/sub/topics/b.md", "# B\n"),
    ("kb/alpha/sub/docs/c.md", "# C\n"),
    ("kb/alpha/shared/s.md", "# S\n"),
    ("kb/alpha/sub/very/deep/deep.md", "# Deep\n"),
    ("kb/alpha/sub/x/twin.md", "# Twin X\n"),
    ("kb/alpha/sub/y/twin.md", "# Twin Y\n"),
    ("kb/beta/deep.md", "# Other project's deep\n"), // same name in another project: ignored by the unique name rule
    ("kb/CHANGELOG.md", "# Changelog\n## 2026-11-17\nAdded `alpha/sub/topics/a.md` and `missing-old.md`.\n"),
    ("notes/outside.md", "# Outside\n"),
    ("src/tool.py", "def run():\n    return 1\n"),
];

fn build(history: &[&str]) -> Fixture {
    let config =
        obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"], "history_paths" => history.to_vec()};
    Fixture::of(&files(&CORPUS), &config)
}

fn target_path(f: &Fixture, edge: &Row) -> String {
    let sql = format!("SELECT path FROM nodes WHERE id='{}'", edge["target"].as_str().unwrap());
    f.rows(&sql)[0]["path"].as_str().unwrap().to_owned()
}

#[test]
fn ordered_resolution_rules() {
    let f = build(&[]);
    let (refs, edges) = (f.refs(TOPIC), f.edges());
    for (written, rule, target) in [
        ("b.md", "relative", "kb/alpha/sub/topics/b.md"),
        ("kb/alpha/sub/docs/c.md", "root", "kb/alpha/sub/docs/c.md"),
        ("docs/c.md", "ancestor", "kb/alpha/sub/docs/c.md"),
        ("shared/s.md", "ancestor", "kb/alpha/shared/s.md"),
        ("deep.md", "unique_name", "kb/alpha/sub/very/deep/deep.md"),
        ("tool.py", "source_root", "src/tool.py"),
    ] {
        let found = &refs[written];
        assert_eq!(found["resolution"], rule, "{written}");
        let here = |e: &&Row| e["relation"] == "REFERENCES" && e["path"] == TOPIC && e["start"] == found["start"];
        let edge = edges.iter().rfind(here).unwrap();
        assert_eq!(edge["state"], "CURRENT", "{written}");
        assert_eq!(target_path(&f, edge), target, "{written}");
    }
}

#[test]
fn ambiguous_is_never_guessed() {
    let f = build(&[]);
    let refs = f.refs(TOPIC);
    let found = &refs["twin.md"];
    assert_eq!(found["resolution"], "AMBIGUOUS");
    let twins = ["kb/alpha/sub/x/twin.md", "kb/alpha/sub/y/twin.md"];
    let candidates = pyjson::loads(found["candidates"].as_str().unwrap()).unwrap();
    let mut candidates: Vec<&str> = list(&candidates).iter().map(|c| c.as_str().unwrap()).collect();
    candidates.sort_unstable();
    assert_eq!(candidates, twins);
    for edge in f.edges().iter().filter(|e| e["path"] == TOPIC && e["start"] == found["start"]) {
        assert!(!twins.contains(&target_path(&f, edge).as_str()));
    }
}

/// `kb/beta/deep.md` (another project) is not a tie.
#[test]
fn unique_name_stays_inside_the_project() {
    let f = build(&[]);
    assert_eq!(f.refs(TOPIC)["deep.md"]["resolution"], "unique_name");
}

#[test]
fn not_found_and_outside_index() {
    let f = build(&[]);
    let refs = f.refs(TOPIC);
    assert_eq!(refs["nothing-here.md"]["resolution"], "NOT_FOUND");
    let outside = &refs["notes/outside.md"];
    assert_eq!(outside["resolution"], "OUTSIDE_INDEX");
    assert!(!f.edges().iter().any(|e| e["path"] == TOPIC && e["start"] == outside["start"]));
}

#[test]
fn non_path_strings_are_skipped() {
    let f = build(&[]);
    let written = f.refs(TOPIC);
    for text in ["*.md", "<name>.md", "a b.md"] {
        assert!(!written.contains_key(text), "{text}");
    }
    let row = &f.rows(&format!("SELECT metadata FROM files WHERE path='{TOPIC}'"))[0];
    assert_eq!(object(row["metadata"].as_str().unwrap())["qkb_skipped_refs"], 3);
}

#[test]
fn history_paths_searchable_without_edges_and_ranked_last() {
    let f = build(&["**/CHANGELOG.md", "CHANGELOG.md"]);
    assert!(f.refs("kb/CHANGELOG.md").is_empty());
    assert!(!f.edges().iter().any(|e| e["path"] == "kb/CHANGELOG.md" && e["relation"] == "REFERENCES"));
    let hits = f.search_with("Changelog", 5, None);
    assert!(results(&hits).iter().any(|h| h["path"] == "kb/CHANGELOG.md" && h["history"] == true));
    let mixed = f.search_with("deep", 10, None);
    let flags = results(&mixed).iter().map(|h| h.get("history").and_then(Value::as_bool).unwrap_or(false));
    assert!(flags.is_sorted()); // non-history first
}

#[test]
fn without_history_paths_changelog_links_like_2_0_0() {
    let f = build(&[]);
    let refs = f.refs("kb/CHANGELOG.md");
    assert_eq!(refs["alpha/sub/topics/a.md"]["resolution"], "relative");
    assert_eq!(refs["missing-old.md"]["resolution"], "NOT_FOUND");
}

#[test]
fn verify_links_groups_causes() {
    let f = build(&[]);
    let result = engine::verify(&f.store, true, 30).unwrap();
    let links = &result["links"];
    assert_eq!(links["broken_by_cause"]["AMBIGUOUS"]["count"], 1);
    assert_eq!(links["outside_index"]["count"], 1);
    let items = list(&links["broken_by_cause"]["NOT_FOUND"]["items"]);
    let item = items.iter().find(|i| i["path"] == TOPIC).unwrap();
    assert_eq!(item["written"], "nothing-here.md");
    assert_eq!(item["line"], 8);
    assert!(!engine::verify(&f.store, false, 30).unwrap().contains_key("links")); // plain verify unchanged
}
