//! `test_incremental.py`.

use crate::support::{Fixture, error, get, list};
use qkb::core::Scope;
use qkb::engine;
use qlib::obj;
use std::fs::{File, metadata, remove_file, rename};

const FILES: &str = "SELECT * FROM files ORDER BY path";

#[test]
fn unchanged_files_not_reparsed() {
    let f = Fixture::new();
    let times = || f.rows("SELECT path,indexed_at FROM files ORDER BY path");
    let before = times();
    let result = f.update();
    assert_eq!(result["unchanged"], 11);
    assert_eq!(result["modified"], 0);
    assert_eq!(before, times());
}

#[test]
fn add_modify_delete_and_history() {
    let f = Fixture::new();
    f.write("docs/new.md", "# New\nNew facts\n");
    assert_eq!(f.update()["added"], 1);
    f.write("docs/new.md", "# Changed heading\nModified\n");
    assert_eq!(f.update()["modified"], 1);
    assert!(!f.search("Changed heading")["results"].as_array().unwrap().is_empty());
    remove_file(f.root.join("docs/new.md")).unwrap();
    assert_eq!(f.update()["deleted"], 1);
    assert!(f.rows("SELECT * FROM sections WHERE path='docs/new.md'").is_empty());
    assert!(f.number("SELECT count(*) FROM history") >= 2);
}

#[test]
fn rename_detected_as_hash_preserving_move() {
    let f = Fixture::new();
    rename(f.root.join("docs/second/auth.md"), f.root.join("docs/second/moved.md")).unwrap();
    let result = f.update();
    let moved = obj! {"from" => "docs/second/auth.md", "to" => "docs/second/moved.md"};
    assert!(list(&result["renamed"]).contains(&moved));
    assert!(f.rows("SELECT * FROM files WHERE path='docs/second/auth.md'").is_empty());
}

#[test]
fn changed_anchor_invalidates_incoming_reference() {
    let f = Fixture::new();
    f.write("docs/audit.md", &get(&f.root, "docs/audit.md").replace("## Events", "## Renamed"));
    f.update();
    let refs = f.rows("SELECT * FROM edges WHERE path='docs/auth.md' AND relation='REFERENCES'");
    assert!(refs.iter().any(|r| r["state"] == "BROKEN"));
}

#[test]
fn modified_hash_detected_even_with_unchanged_timestamp() {
    let f = Fixture::new();
    let p = f.root.join("docs/legacy.md");
    let stamp = metadata(&p).unwrap().modified().unwrap();
    f.write("docs/legacy.md", "# Old policy\nChanged content\n");
    File::options().write(true).open(&p).unwrap().set_modified(stamp).unwrap();
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "STALE");
    assert_eq!(f.update()["modified"], 1);
}

/// Python makes `extract_markdown` fail; here the first section it stores is refused by the database.
#[test]
fn transaction_rolls_back_partial_update() {
    let f = Fixture::new();
    let previous = f.rows(FILES);
    f.write("docs/legacy.md", "# Changed\nNew\n");
    let stop = "CREATE TEMP TRIGGER stop BEFORE INSERT ON sections \
                BEGIN SELECT RAISE(ABORT, 'forced test interruption'); END";
    f.store.db.execute_batch(stop).unwrap();
    assert!(error(engine::update(&f.store, false)).contains("forced test interruption"));
    assert_eq!(previous, f.rows(FILES));
    assert!(!f.rows("SELECT * FROM edges WHERE relation='SUPERSEDES'").is_empty());
    f.store.db.execute_batch("DROP TRIGGER stop").unwrap();
    assert_eq!(f.update()["modified"], 1);
}

#[test]
fn scope_change_removes_indexed_content_retains_history() {
    let mut f = Fixture::new();
    f.store.cfg.insert("exclude_patterns".into(), vec!["docs/legacy.md"].into());
    f.store.scope = Scope::new(&f.root, &f.store.cfg);
    assert_eq!(engine::status(&f.store, false).unwrap()["state"], "STALE");
    f.update();
    assert!(f.rows("SELECT * FROM files WHERE path='docs/legacy.md'").is_empty());
    assert!(!f.rows("SELECT * FROM history WHERE path='docs/legacy.md'").is_empty());
}
