//! `test_f_data_kept.py`, the engine side: no data of a knowledge base is lost by an upgrade, a way back or an index
//! migration. What engine 3.0.1 accepts is fixed here as data: the configuration hash it stores, the exact fields of a
//! proposal it reads, the configuration keys it knows.

use crate::b0_migrate::{sha, to_schema_1};
use crate::support::{Fixture, Tmp, error, get, put, q};
use qkb::core::{Store, config_text, connect, defaults, digest, object, query, s};
use qkb::semantic::{self, Review};
use qkb::{engine, migrate};
use qlib::obj;
use qlib::pyjson::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FIELDS_301: [&str; 5] = ["evidence", "rationale", "relation", "source", "target"];
/// Configuration keys engine 3.0.1 does not know.
const NEW_KEYS: [&str; 1] = ["page_frontmatter"];
const TABLES: [&str; 3] = ["proposals", "reviews", "history"];

/// Every row of the three tables that are not derived from the sources.
fn rows(path: &Path) -> Vec<Vec<qkb::core::Row>> {
    let db = connect(path).unwrap();
    TABLES.iter().map(|t| query(&db, &format!("SELECT * FROM {t} ORDER BY id"), []).unwrap()).collect()
}

/// SHA-256 of every page and of the configuration.
fn pages(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut folders = vec![root.join("docs")];
    let mut files = vec![root.join(".qkb/config.json")];
    while let Some(folder) = folders.pop() {
        for e in std::fs::read_dir(folder).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { folders.push(p) } else { files.push(p) }
        }
    }
    for p in files {
        out.insert(p.to_string_lossy().into_owned(), qlib::hash::sha256_hex(&std::fs::read(&p).unwrap()));
    }
    assert!(out.len() > 5);
    out
}

/// Approved, rejected and pending proposals, one with a confidence, and history rows; the ID of the approved one.
fn fill() -> (Fixture, String) {
    let f = Fixture::new();
    let mut first = f.proposal("REQUIRES", false);
    first.as_object_mut().unwrap().insert("confidence".into(), Value::from(0.85));
    let approved = f.import(&first);
    let rejected = f.import(&f.proposal("USES", false));
    f.import(&f.proposal("IMPLEMENTS", false));
    let decide = |id: &str, approve, rationale| {
        let r = Review { approve, reviewer: "Reviewer", rationale, human_approved: approve, ack_conflicts: false };
        semantic::review(&f.store, id, &r).unwrap();
    };
    decide(&approved, true, "Checked both sections");
    decide(&rejected, false, "Not supported");
    f.write("docs/legacy.md", "# Old policy\nEdited so history gets a row.\n");
    f.update();
    (f, approved)
}

#[test]
fn index_of_301_is_current_and_not_reparsed() {
    let (f, _) = fill();
    let old_hash = digest(&config_text(&f.store.cfg, &NEW_KEYS)); // as 3.0.1 stores it
    f.store.setmeta("config_hash", &old_hash).unwrap();
    let (before, files) = (rows(&f.store.path), pages(&f.root));
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "CURRENT");
    let result = f.update();
    for key in ["added", "modified", "deleted", "semantic_stale"] {
        assert_eq!(result[key], 0, "{key}");
    }
    assert_eq!(rows(&f.store.path), before);
    assert_eq!(pages(&f.root), files);
    assert_eq!(f.store.getmeta("config_hash").unwrap(), Some(old_hash)); // 3.0.1 stays CURRENT too
}

#[test]
fn report_setting_does_not_touch_the_index_but_scope_does() {
    let f = Fixture::new();
    let state = |f: &Fixture| engine::status(&f.store, false).unwrap()["state"].clone();
    let mut cfg = f.store.cfg.clone();
    cfg.insert("page_frontmatter".into(), obj! {"topic" => vec!["owner"]});
    let f = f.reopen_with(&cfg);
    assert_eq!(state(&f), "CURRENT");
    cfg.insert("chunk_lines".into(), Value::from(50));
    assert_eq!(state(&f.reopen_with(&cfg)), "STALE");
}

#[test]
fn stored_proposals_keep_the_301_fields() {
    let (f, approved) = fill();
    for row in f.rows("SELECT payload FROM proposals") {
        let payload = object(s(&row, "payload"));
        assert_eq!(payload.keys().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(FIELDS_301));
    }
    let shown = semantic::show(&f.store, None).unwrap();
    let shown = shown["proposals"].as_array().unwrap().iter().find(|p| p["id"] == approved.as_str()).unwrap();
    assert_eq!(shown["confidence"], 0.85);
    assert_eq!(shown["decision"], "APPROVED");
}

#[test]
fn init_writes_no_key_unknown_to_301() {
    let t = Tmp::new();
    let (code, stdout, _) = q(&t.0, &["init"]);
    assert_eq!(code, 0, "{stdout}");
    let written = object(&get(&t.0, ".qkb/config.json"));
    assert!(NEW_KEYS.iter().all(|k| !written.contains_key(*k)));
}

#[test]
fn migrate_keeps_every_row_and_the_backup() {
    let (f, approved) = fill();
    let index = f.store.path.clone();
    let t = f.close();
    to_schema_1(&index);
    let (before, files) = (rows(&index), pages(&t.0));
    let result = migrate::run(&t.0, &defaults(), false).unwrap();
    for ((after, before), table) in rows(&index).iter().zip(&before).zip(TABLES) {
        assert!(!before.is_empty(), "{table}");
        assert_eq!(after[..before.len()], before[..], "{table}"); // the content, not only the counts
    }
    assert_eq!(rows(&t.0.join(s(&result, "backup"))), before);
    assert_eq!(pages(&t.0), files);
    let store = Store::open(&t.0, &defaults(), false, false).unwrap();
    let edges = engine::graph_edges(&store).unwrap();
    assert!(edges.iter().any(|e| s(e, "state") == "CURRENT" && s(e, "id") == approved));
    assert_eq!(semantic::show(&store, Some(&approved)).unwrap()["proposals"][0]["confidence"], 0.85);
}

#[test]
fn migrate_that_breaks_half_way_gives_the_old_index_back() {
    let (f, _) = fill();
    let index = f.store.path.clone();
    let t = f.close();
    to_schema_1(&index);
    let (before, hash) = (rows(&index), sha(&t.0));
    // Python makes `resolve_refs` fail; here a glossary that is not UTF-8 stops the rebuild after the pages were written.
    put(&t.0, "terms.md", b"| English | Vietnamese |\n|---|---|\n| a\xff | b |\n");
    let mut cfg = defaults();
    cfg.insert("glossary_paths".into(), Value::from(vec!["terms.md"]));
    assert_eq!(error(migrate::run(&t.0, &cfg, false)), "Expected UTF-8 or UTF-8 BOM text");
    assert_eq!(sha(&t.0), hash);
    assert_eq!(rows(&index), before);
    assert_eq!(migrate::run(&t.0, &defaults(), false).unwrap()["state"], "MIGRATED"); // and it can be run again
}
