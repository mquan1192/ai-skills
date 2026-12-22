//! `test_b1_ops.py`.

use crate::support::{Fixture, error, get, put, q_json, results};
use qkb::core::{Store, connect_readonly, object, query, s};
use qkb::engine::{self, quick_status, status};
use qkb::ops::{self, WriterLock, prune_history};
use rusqlite::params;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Set the modification time of a file.
fn touch(path: &Path, at: SystemTime) {
    std::fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
}

#[test]
fn readonly_connection_cannot_write() {
    let f = Fixture::new();
    let db = connect_readonly(&f.store.path).unwrap();
    assert!(query(&db, "SELECT count(*) AS n FROM files", []).unwrap()[0]["n"].as_i64().unwrap() > 0);
    let refused = db.execute("DELETE FROM files", []).unwrap_err();
    assert_eq!(refused.sqlite_error_code(), Some(rusqlite::ErrorCode::ReadOnly));
    let store = Store::open(&f.root, &f.store.cfg, false, true).unwrap();
    assert!(store.readonly);
    let found = engine::search(&store, "Audit workflow", engine::Search { top: 5, project: None, semantic: None });
    assert!(!results(&found.unwrap()).is_empty());
}

#[test]
fn writer_lock() {
    let f = Fixture::new();
    let path = f.root.join(ops::LOCK);
    let lock = WriterLock::take(&f.root).unwrap();
    assert!(path.exists() && !lock.took_over);
    assert!(error(WriterLock::take(&f.root)).contains("writer"));
    let (code, data) = q_json(&f.root, &["update"]);
    assert_eq!(code, 2);
    assert!(data["error"].as_str().unwrap().contains("writer"));
    assert_eq!(q_json(&f.root, &["search", "Audit workflow"]).0, 0); // readers are not blocked
    drop(lock);
    assert!(!path.exists());
    // A stale lock (crashed writer) is taken over.
    put(&f.root, ops::LOCK, "{}");
    touch(&path, SystemTime::now() - Duration::from_secs(3600));
    let taken = WriterLock::take(&f.root).unwrap();
    assert!(taken.took_over);
    drop(taken);
    assert_eq!(q_json(&f.root, &["update"]).0, 0);
    assert!(!path.exists());
}

#[test]
fn quick() {
    let f = Fixture::new();
    let quick = quick_status(&f.store).unwrap();
    assert_eq!((&quick["state"], &quick["hashed"], &quick["quick"]), (&"CURRENT".into(), &0.into(), &true.into()));
    for key in status(&f.store, false).unwrap().keys() {
        assert!(quick.contains_key(key), "{key}");
    }
    let path = f.root.join("docs/legacy.md");
    let stamp = std::fs::metadata(&path).unwrap().modified().unwrap() + Duration::from_secs(5);
    touch(&path, stamp); // same content
    let quick = quick_status(&f.store).unwrap();
    assert_eq!((&quick["state"], &quick["hashed"]), (&"CURRENT".into(), &1.into()));
    f.write("docs/legacy.md", "# Old policy\nchanged\n");
    let quick = quick_status(&f.store).unwrap();
    assert_eq!(quick["state"], "STALE");
    assert_eq!(quick["changed"], qlib::pyjson::Value::from(vec!["docs/legacy.md"]));
    f.update();
    assert_eq!(quick_status(&f.store).unwrap()["hashed"], 0);
    let (code, data) = q_json(&f.root, &["status", "--quick"]);
    assert_eq!((code, &data["quick"]), (0, &true.into()));
}

#[test]
fn status_hashes_only_changed_files() {
    let f = Fixture::new();
    let full = status(&f.store, false).unwrap();
    assert_eq!((&full["state"], &full["hashed"], &full["deep"]), (&"CURRENT".into(), &0.into(), &false.into()));
    let deep = status(&f.store, true).unwrap();
    assert_eq!(deep["hashed"], deep["files"]);
    let page = "docs/legacy.md";
    f.write(page, "# Old policy\nchanged\n");
    let full = status(&f.store, false).unwrap();
    assert_eq!((&full["state"], &full["hashed"]), (&"STALE".into(), &1.into()));
    assert_eq!(full["changed"], qlib::pyjson::Value::from(vec![page]));
    f.update();
    // Same size and modification time but other bytes: only the deep check sees it.
    let path = f.root.join(page);
    let stored = object(s(&f.rows("SELECT metadata FROM files WHERE path='docs/legacy.md'")[0], "metadata"));
    let stamp = SystemTime::UNIX_EPOCH + Duration::from_nanos(stored["qkb_mtime"].as_u64().unwrap());
    f.write(page, &get(&f.root, page).replace("changed\n", "changeX\n"));
    touch(&path, stamp);
    assert_eq!(status(&f.store, false).unwrap()["state"], "CURRENT");
    assert_eq!(status(&f.store, true).unwrap()["state"], "STALE");
    assert_eq!(engine::verify(&f.store, false, 30).unwrap()["ok"], false); // verify always hashes every file
    let (code, data) = q_json(&f.root, &["status", "--deep"]);
    assert_eq!((code, &data["state"], &data["deep"]), (0, &"STALE".into(), &true.into()));
}

/// A folder link: a symlink, on Windows a junction (needs no special right).
fn link_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("cmd");
        let done = c.args(["/d", "/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    }
}

#[test]
fn scan_link_check_cache_is_per_scan() {
    // `scan` remembers the folders it found free of links, but only while it runs. Python patches the check of a link; here
    // the folder is a link during one scan and a folder again in the next one.
    let f = Fixture::new();
    f.write("docs/a/one.md", "# One\n");
    f.write("docs/b/two.md", "# Two\n");
    let elsewhere = f.root.join("elsewhere");
    for (linked, page, other) in [("b", "docs/b/two.md", "docs/a/one.md"), ("a", "docs/a/one.md", "docs/b/two.md")] {
        assert!(f.store.scope.scan().unwrap().contains_key(page));
        let folder = f.root.join("docs").join(linked);
        std::fs::rename(&folder, &elsewhere).unwrap();
        link_folder(&elsewhere, &folder);
        let found = f.store.scope.scan().unwrap();
        assert!(!found.contains_key(page) && found.contains_key(other), "{linked}: {found:?}");
        if cfg!(windows) { std::fs::remove_dir(&folder).unwrap() } else { std::fs::remove_file(&folder).unwrap() }
        std::fs::rename(&elsewhere, &folder).unwrap();
    }
}

#[test]
fn prune_history_needs_backup() {
    let f = Fixture::new();
    let old = params!["2020-01-01T00:00:00+00:00", "old", "docs/x.md", "{}"];
    f.store.run("INSERT INTO history(at,reason,path,snapshot) VALUES (?,?,?,?)", old).unwrap();
    assert!(error(prune_history(&f.store, 30, false)).contains("backup"));
    assert_eq!(q_json(&f.root, &["maintain", "prune-history", "--days", "30"]).0, 2);
    assert_eq!(q_json(&f.root, &["backup"]).0, 0);
    let dry = prune_history(&f.store, 30, false).unwrap();
    assert_eq!((&dry["rows"], &dry["dry_run"]), (&1.into(), &true.into()));
    assert!(dry["backup"].as_str().unwrap().starts_with(".qkb/backups/"));
    let (code, data) = q_json(&f.root, &["maintain", "prune-history", "--days", "30", "--apply"]);
    assert_eq!(code, 0, "{data:?}");
    assert_eq!(data["rows"], 1);
    assert_eq!(f.number("SELECT count(*) FROM history WHERE at < '2021'"), 0);
    assert_eq!(prune_history(&f.store, 30, false).unwrap()["rows"], 0);
}
