//! `test_b0_migrate.py`: an index of schema 1 keeps proposals, reviews and history.

use crate::support::{Fixture, Tmp, error, put, q, q_json, results};
use qkb::core::{Cfg, INDEX, Store, connect, defaults, query, s};
use qkb::semantic::{Review, review};
use qkb::{engine, migrate};
use qlib::hash::sha256_hex;
use qlib::obj;
use qlib::pyjson::Value;
use std::path::{Path, PathBuf};

/// Turn a fresh index into the layout of 2.0.0: the old `refs` table and schema 1 (the only difference of the tables).
pub fn to_schema_1(path: &Path) {
    let sql = "DROP TABLE refs;
        CREATE TABLE refs(id TEXT PRIMARY KEY, source TEXT, path TEXT, target_path TEXT,
         anchor TEXT, relation TEXT, start INTEGER, end INTEGER, evidence TEXT, hash TEXT);
        UPDATE meta SET value='1' WHERE key='schema';";
    connect(path).unwrap().execute_batch(sql).unwrap();
}

/// SHA-256 of the index file.
pub fn sha(root: &Path) -> String {
    sha256_hex(&std::fs::read(root.join(INDEX)).unwrap())
}

struct Old {
    t: Tmp,
    index: PathBuf,
    id: String,
    /// Rows of proposals, reviews and history.
    counts: Value,
    decision: String,
}

/// The sample project with a reviewed proposal and a history row, in an index of schema 1.
fn old_index() -> Old {
    let f = Fixture::new();
    let id = f.import(&f.proposal("REQUIRES", false));
    let checked = Review {
        approve: true,
        reviewer: "Reviewer",
        rationale: "Checked both sections",
        human_approved: true,
        ack_conflicts: false,
    };
    review(&f.store, &id, &checked).unwrap();
    f.write("docs/legacy.md", "# Old policy\nEdited so history gets a row.\n");
    f.update();
    let n = |table: &str| f.store.count(table).unwrap();
    let counts = obj! {"proposals" => n("proposals"), "reviews" => n("reviews"), "history" => n("history")};
    assert!(["proposals", "reviews", "history"].iter().all(|t| counts[*t].as_i64().unwrap() > 0), "{counts:?}");
    let decision = s(&f.rows(&format!("SELECT decision FROM proposals WHERE id='{id}'"))[0], "decision").to_owned();
    let index = f.store.path.clone();
    let t = f.close();
    to_schema_1(&index);
    Old { t, index, id, counts, decision }
}

fn open(root: &Path, cfg: &Cfg) -> qkb::core::Res<Store> {
    Store::open(root, cfg, false, false)
}

#[test]
fn old_index_is_refused_with_a_migrate_hint() {
    let old = old_index();
    assert!(error(open(&old.t.0, &defaults())).contains("migrate"));
}

#[test]
fn dry_run_changes_nothing() {
    let old = old_index();
    let before = sha(&old.t.0);
    let plan = migrate::run(&old.t.0, &defaults(), true).unwrap();
    assert_eq!([s(&plan, "state"), s(&plan, "from_schema"), s(&plan, "to_schema")], ["PLANNED", "1", "2"]);
    assert_eq!(plan["keep"], old.counts);
    assert_eq!(sha(&old.t.0), before);
    assert!(!old.t.0.join(".qkb/backups").exists());
}

#[test]
fn migrate_keeps_reviews_and_rebuilds() {
    let Old { t, id, counts, decision, .. } = old_index();
    let result = migrate::run(&t.0, &defaults(), false).unwrap();
    assert_eq!(result["state"], "MIGRATED");
    assert!(t.0.join(s(&result, "backup")).exists());
    let store = open(&t.0, &defaults()).unwrap();
    for table in ["proposals", "reviews"] {
        assert_eq!(store.count(table).unwrap(), counts[table], "{table}");
    }
    assert!(store.count("history").unwrap() >= counts["history"].as_i64().unwrap());
    let rows = store.rows("SELECT decision FROM proposals WHERE id=?", [&id]).unwrap();
    assert_eq!(s(&rows[0], "decision"), decision);
    assert_eq!(store.getmeta("schema").unwrap().as_deref(), Some("2"));
    assert_eq!(engine::status(&store, false).unwrap()["state"], "CURRENT");
    let found = engine::search(&store, "Audit workflow", engine::Search { top: 3, project: None, semantic: None }).unwrap();
    assert!(!results(&found).is_empty());
    let inferred = engine::graph_edges(&store).unwrap();
    assert!(inferred.iter().any(|e| s(e, "origin") == "INFERRED" && s(e, "id") == id));
    drop(store);
    assert_eq!(migrate::run(&t.0, &defaults(), false).unwrap()["state"], "CURRENT"); // a second run does nothing
}

#[test]
fn rollback_by_copying_the_backup() {
    let old = old_index();
    let result = migrate::run(&old.t.0, &defaults(), false).unwrap();
    std::fs::copy(old.t.0.join(s(&result, "backup")), &old.index).unwrap();
    let db = connect(&old.index).unwrap();
    assert_eq!(s(&query(&db, "SELECT value FROM meta WHERE key='schema'", []).unwrap()[0], "value"), "1");
    assert_eq!(query(&db, "SELECT count(*) AS n FROM proposals", []).unwrap()[0]["n"], old.counts["proposals"]);
}

#[test]
fn failed_migration_restores_the_old_index() {
    // Python makes `engine.update` fail; here a page that is not UTF-8 stops it before anything is written.
    let old = old_index();
    let before = sha(&old.t.0);
    put(&old.t.0, "docs/bad.md", b"# Bad \xff\n");
    assert_eq!(error(migrate::run(&old.t.0, &defaults(), false)), "Source is not UTF-8");
    assert_eq!(sha(&old.t.0), before);
}

#[test]
fn cli_migrate() {
    let old = old_index();
    let root = &old.t.0;
    assert_eq!(q(root, &["status", "--format", "json"]).0, 2);
    let (code, dry) = q_json(root, &["migrate", "--dry-run"]);
    assert_eq!((code, &dry["state"]), (0, &"PLANNED".into()));
    assert_eq!(q_json(root, &["migrate"]).1["state"], "MIGRATED");
    assert!([0, 1].contains(&q(root, &["verify", "--format", "json"]).0));
}
