//! Port of plugins/q-kb/engine/scripts/migrate.py @77b50b277a57 (RS-09).
//!
//! Index schema upgrade: backup -> keep proposals / reviews / history -> rebuild the rest from the sources -> verify. The
//! index is derived data except those three tables, so the upgrade rebuilds instead of altering columns. Rollback = copy
//! the backup file back to `.qkb/cache/index.sqlite3`.

use crate::core::{Cfg, INDEX, KErr, OLD_SCHEMAS, Res, Row, SCHEMA, Scope, Store, connect, owned, query, relative, resolved, safe_path, val};
use crate::{engine, ops};
use qlib::pyjson::{Map, Value};
use rusqlite::types::Value as Sql;
use rusqlite::{params, params_from_iter};
use std::path::Path;

const KEEP: [&str; 3] = ["proposals", "reviews", "history"];

struct Old {
    schema: Option<String>,
    kept: Vec<(&'static str, Vec<Row>)>,
    integrity: String,
}

fn read_index(path: &Path) -> Res<Old> {
    let db = connect(path)?;
    let table = |name: &str| -> Res<bool> {
        Ok(!query(&db, "SELECT name FROM sqlite_master WHERE type='table' AND name=?", params![name])?.is_empty())
    };
    if !table("meta")? {
        return Err(KErr::q("Index schema missing; restore a valid backup"));
    }
    let schema = query(&db, "SELECT value FROM meta WHERE key='schema'", [])?.first().map(|r| owned(r, "value"));
    let mut kept = Vec::new();
    for name in KEEP {
        kept.push((name, if table(name)? { query(&db, &format!("SELECT * FROM {name}"), [])? } else { Vec::new() }));
    }
    let integrity = query(&db, "PRAGMA integrity_check", [])?.first().map_or_else(String::new, |r| owned(r, "integrity_check"));
    Ok(Old { schema, kept, integrity })
}

fn cell(v: &Value) -> Sql {
    match v {
        Value::Number(n) => n.as_i64().map_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0)), Sql::Integer),
        Value::String(t) => Sql::Text(t.clone()),
        _ => Sql::Null,
    }
}

/// Rows of the kept tables after the rebuild, by table.
fn counts(kept: &[(&'static str, Vec<Row>)]) -> Map<String, Value> {
    kept.iter().map(|(t, rows)| ((*t).to_owned(), Value::from(rows.len()))).collect()
}

/// The new index: kept rows, sources read again, checked.
fn rebuild(root: &Path, cfg: &Cfg, old: &Old) -> Res<(Value, Map<String, Value>, String)> {
    let store = Store::open(root, cfg, true, false)?;
    store.tx(|| {
        for (table, rows) in &old.kept {
            for row in rows {
                let names: Vec<&str> = row.keys().map(String::as_str).collect();
                let marks = vec!["?"; names.len()].join(",");
                let sql = format!("INSERT INTO {table} ({}) VALUES ({marks})", names.join(","));
                store.run(&sql, params_from_iter(row.values().map(cell)))?;
            }
        }
        Ok(())
    })?;
    let update = engine::update(&store, true)?;
    let (mut after, mut lost) = (Map::new(), false);
    for (table, rows) in &old.kept {
        let n = store.count(table)?;
        lost |= n < crate::core::line_no(rows.len());
        after.insert((*table).to_owned(), Value::from(n));
    }
    let check = engine::integrity(&store)?;
    if check != "ok" || lost {
        return Err(KErr::q("Migration verification failed (kept rows or integrity); old index restored"));
    }
    Ok((update, after, check))
}

pub fn run(root: &Path, cfg: &Cfg, dry_run: bool) -> Res<Row> {
    let index = safe_path(root, INDEX)?;
    if !index.exists() {
        return Err(KErr::q("Index missing; nothing to migrate. Use init --dry-run, init and build"));
    }
    let old = read_index(&index)?;
    let schema = old.schema.as_deref().unwrap_or("None");
    let name = format!(".qkb/backups/index-{}-schema{schema}", ops::stamp());
    let backup = safe_path(root, &format!("{name}-pre-migrate.sqlite3"))?;
    let base = resolved(root);
    let mut plan = Row::new();
    let mut put = |key: &str, value: Value| {
        plan.insert(key.to_owned(), value);
    };
    put("from_schema", Value::from(old.schema.clone()));
    put("to_schema", Value::from(SCHEMA));
    put("keep", Value::Object(counts(&old.kept)));
    put("sqlite_integrity", Value::from(old.integrity.as_str()));
    put("backup", Value::from(relative(&backup, &base)));
    let steps = ["backup", "keep proposals/reviews/history", "rebuild files/sections/nodes/edges/refs from sources", "verify"];
    put("steps", Value::from(steps.to_vec()));
    let rollback = format!("copy the backup file to {INDEX} (and restore the old skill folder and .qkb/config.json)");
    put("rollback", Value::from(rollback));
    if schema == SCHEMA {
        put("dry_run", Value::from(dry_run));
        put("state", Value::from("CURRENT"));
        put("note", Value::from("Index already at the current schema; nothing to do"));
        return Ok(plan);
    }
    if !OLD_SCHEMAS.contains(&schema) {
        // An unknown or newer schema is never rebuilt down to this version.
        return Err(KErr::q(format!(
            "Index schema {schema} is not a known older schema ({}); use the engine version that wrote it or restore a backup",
            OLD_SCHEMAS.join(", ")
        )));
    }
    if old.integrity != "ok" {
        return Err(KErr::q("SQLite integrity check failed; restore a valid backup before migrating"));
    }
    put("dry_run", Value::from(dry_run));
    if dry_run {
        put("state", Value::from("PLANNED"));
        put("files_to_index", Value::from(Scope::new(root, cfg).scan()?.len()));
        return Ok(plan);
    }
    ops::copy_index(&connect(&index)?, &backup)?;
    let moved = safe_path(root, &format!("{name}-replaced.sqlite3"))?;
    std::fs::rename(&index, &moved)?; // the old file is kept too; the copy above is the documented rollback
    let (update, after, check) = match rebuild(root, cfg, &old) {
        Ok(done) => done,
        Err(e) => {
            // Automatic rollback; the store is closed here.
            if index.exists() {
                std::fs::rename(&index, safe_path(root, &format!("{name}-failed-migrate.sqlite3"))?)?;
            }
            std::fs::rename(&moved, &index)?;
            return Err(e);
        }
    };
    let update = update.as_object().cloned().unwrap_or_default();
    let rebuilt: Row = ["added", "modified", "deleted", "unchanged"].iter().map(|k| ((*k).to_owned(), val(&update, k))).collect();
    put("state", Value::from("MIGRATED"));
    put("kept_after", Value::Object(after));
    put("sqlite_integrity_after", Value::from(check));
    put("rebuilt", Value::Object(rebuilt));
    put("replaced_index", Value::from(relative(&moved, &base)));
    Ok(plan)
}
