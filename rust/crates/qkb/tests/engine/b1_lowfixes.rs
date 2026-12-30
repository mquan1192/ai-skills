//! `test_b1_lowfixes.py`: no edge for an ambiguous name, no name match across projects, schema check of `migrate`.

use crate::support::{DOCUMENTS, Fixture, Tmp, files, is_refusal, list};
use qkb::core::{Cfg, INDEX, Store, connect, defaults};
use qkb::{engine, migrate};
use qlib::obj;
use qlib::pyjson;
use rusqlite::params;

const CORPUS: [(&str, &str); 7] = [
    ("kb/alpha/a.md", "# A\nSee `twin.md` and `only-beta.md` and `root-note.md`.\n"),
    ("kb/alpha/x/twin.md", "# Twin 1\n"),
    ("kb/alpha/y/twin.md", "# Twin 2\n"),
    ("kb/beta/only-beta.md", "# Only beta\n"),
    ("kb/beta/b.md", "# B\nSee `a.md`.\n"),
    ("kb/root.md", "# Root\nSee `only-beta.md` and `root-note.md`.\n"),
    ("kb/root-note.md", "# Root note\n"),
];

fn build() -> Fixture {
    Fixture::of(&files(&CORPUS), &obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"]})
}

/// A project with a closed index.
fn indexed() -> (Tmp, Cfg) {
    let (t, cfg) = (Tmp::project(DOCUMENTS, &obj! {}), defaults());
    engine::update(&Store::open(&t.0, &cfg, true, false).unwrap(), false).unwrap();
    (t, cfg)
}

#[test]
fn l1_ambiguous_creates_no_edge() {
    let f = build();
    let refs = f.refs("kb/alpha/a.md");
    let found = &refs["twin.md"];
    assert_eq!(found["resolution"], "AMBIGUOUS");
    assert_eq!(list(&pyjson::loads(found["candidates"].as_str().unwrap()).unwrap()).len(), 2);
    let edges = f.rows("SELECT * FROM edges WHERE relation='REFERENCES' AND path='kb/alpha/a.md'");
    let twins = f.rows("SELECT id FROM nodes WHERE path LIKE '%twin.md'");
    assert!(!twins.is_empty());
    assert!(!edges.iter().any(|e| twins.iter().any(|n| n["id"] == e["target"]))); // neither a twin nor a placeholder
    // A name in backticks that finds nothing (only-beta.md) has no edge either: it is a mention, not a link.
    assert_eq!(edges.iter().filter(|e| e["state"] == "BROKEN").count(), 0);
    let placeholders = "SELECT * FROM nodes WHERE status='CANDIDATE' AND hash='' AND path LIKE '%twin.md'";
    assert!(f.rows(placeholders).is_empty());
    let result = engine::verify(&f.store, true, 30).unwrap();
    assert_eq!(result["links"]["backtick_paths"]["by_cause"]["AMBIGUOUS"], 1); // still reported
}

#[test]
fn l3_unique_name_never_crosses_projects() {
    let f = build();
    let alpha = f.refs("kb/alpha/a.md");
    assert_eq!(alpha["only-beta.md"]["resolution"], "NOT_FOUND"); // exists only in project beta
    let root = f.refs("kb/root.md");
    // A file without a project matches only files without a project.
    assert_eq!(root["only-beta.md"]["resolution"], "NOT_FOUND");
    assert_eq!(root["root-note.md"]["resolution"], "relative");
    assert_eq!(alpha["root-note.md"]["resolution"], "ancestor"); // written path steps, not the unique name rule
    assert_eq!(f.refs("kb/beta/b.md")["a.md"]["resolution"], "NOT_FOUND");
}

#[test]
fn l2_newer_or_unknown_schema_refused() {
    let (t, cfg) = indexed();
    let index = t.0.join(INDEX);
    for value in ["3", "99", "x"] {
        connect(&index).unwrap().execute("UPDATE meta SET value=? WHERE key='schema'", params![value]).unwrap();
        let before = std::fs::read(&index).unwrap();
        for dry_run in [true, false] {
            assert!(is_refusal(&migrate::run(&t.0, &cfg, dry_run).unwrap_err()), "{value}");
        }
        assert!(std::fs::read(&index).unwrap() == before, "{value}");
        assert!(!t.0.join(".qkb/backups").exists());
    }
}

#[test]
fn current_schema_is_a_no_op() {
    let (t, cfg) = indexed();
    assert_eq!(migrate::run(&t.0, &cfg, false).unwrap()["state"], "CURRENT");
}
