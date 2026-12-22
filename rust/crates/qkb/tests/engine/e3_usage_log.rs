//! `test_e3_usage_log.py`: one JSON line per lookup call, no result text, never breaks a search.

use crate::support::{DOCUMENTS, Fixture, cfg, error, put, q_json};
use qkb::core::{Row, defaults, object, s, validate_config};
use qlib::obj;
use qlib::pyjson::{Value, loads};
use std::path::Path;

/// The sample documents with this `usage_log` setting.
fn project(log: Value) -> Fixture {
    Fixture::of(DOCUMENTS, &obj! {"usage_log" => log})
}

fn log_text(root: &Path) -> String {
    let files = std::fs::read_dir(root.join("logs/usage")).unwrap().map(|e| e.unwrap().path());
    let files = files.filter(|p| p.extension().is_some_and(|x| x == "jsonl"));
    files.map(|p| std::fs::read_to_string(p).unwrap()).collect()
}

fn lines(root: &Path) -> Vec<Row> {
    log_text(root).lines().map(object).collect()
}

#[test]
fn off_by_default() {
    assert_eq!(defaults()["usage_log"]["path"], "");
    let f = Fixture::new();
    assert_eq!(q_json(&f.root, &["search", "audit workflow"]).0, 0);
    assert!(!f.root.join("logs").exists());
}

#[test]
fn one_line_per_call_without_result_text() {
    let f = project(obj! {"path" => "logs/usage", "query_text" => true});
    q_json(&f.root, &["search", "audit workflow"]);
    q_json(&f.root, &["query", "Which service owns authentication?"]);
    q_json(&f.root, &["search", "zzqx nothingmatches"]);
    q_json(&f.root, &["status"]); // not a lookup command: no line
    let rows = lines(&f.root);
    assert_eq!(rows.iter().map(|r| s(r, "command")).collect::<Vec<_>>(), ["search", "query", "search"]);
    let first = &rows[0];
    for key in [
        "time",
        "scope",
        "route",
        "reason",
        "model",
        "model_reason",
        "ms",
        "results",
        "top_score",
        "coverage",
        "miss",
    ] {
        assert!(first.contains_key(key), "{key}");
    }
    assert_eq!(first["query"], "audit workflow");
    assert_eq!(first["model"], false);
    assert!(first["results"].as_i64().unwrap() > 0);
    assert_eq!(first["miss"], false);
    assert_eq!(rows[2]["miss"], true);
    // Never the text of a section or a snippet.
    assert!(!log_text(&f.root).contains("Deleting a user requires an audit event"));
}

#[test]
fn query_text_switch() {
    let f = project(obj! {"path" => "logs/usage", "query_text" => false});
    q_json(&f.root, &["search", "audit workflow"]);
    let rows = lines(&f.root);
    assert!(rows.len() == 1 && !rows[0].contains_key("query"));
}

#[test]
fn write_failure_is_ignored() {
    let f = project(obj! {"path" => "blocked/usage", "query_text" => true});
    put(&f.root, "blocked", "a file where the log folder should be");
    let (code, data) = q_json(&f.root, &["search", "audit workflow"]);
    assert_eq!(code, 0);
    assert!(!data["results"].as_array().unwrap().is_empty());
}

#[test]
fn path_must_stay_inside_the_root() {
    let f = Fixture::new();
    for bad in [r#"{"path": "../outside"}"#, r#"{"path": "C:/temp/log"}"#, r#"{"path": 1}"#] {
        let changed = cfg(&obj! {"usage_log" => loads(bad).unwrap()});
        assert!(!error(validate_config(&f.root, &changed)).is_empty(), "{bad}");
    }
}
