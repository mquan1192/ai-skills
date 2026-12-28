//! `test_b0_cli_compat.py`: commands, options, keys and exit codes of 2.0.0.

use crate::support::{DOCUMENTS, QUESTIONS, Tmp, put, q, q_json};
use qkb::benchmark::percentile;
use qkb::core::{Cfg, defaults};
use qlib::obj;
use qlib::pyjson::{self, Opts, Value, loads};
use std::collections::BTreeSet;

const V200_KEYS: [&str; 12] = [
    "project_name",
    "knowledge_paths",
    "source_paths",
    "network_enabled",
    "auto_modify_docs",
    "semantic_mode",
    "query_top_k",
    "query_max_chars",
    "graph_default_depth",
    "chunk_lines",
    "exclude_patterns",
    "fts_enabled",
];

fn text(v: &Value) -> String {
    pyjson::dumps(v, Opts::utf8())
}

/// The sample documents, indexed, with a configuration file of 2.0.0: exactly the 12 old keys.
fn project() -> Tmp {
    let t = Tmp::project(DOCUMENTS, &obj! {});
    let old: Cfg = defaults().into_iter().filter(|(k, _)| V200_KEYS.contains(&k.as_str())).collect();
    assert_eq!(old.len(), 12);
    put(&t.0, ".qkb/config.json", text(&Value::Object(old)));
    put(&t.0, "questions.json", QUESTIONS);
    let mut questions = loads(QUESTIONS).unwrap().as_array().unwrap().clone();
    for (i, q) in questions.iter_mut().enumerate() {
        q.as_object_mut().unwrap().insert("kind".into(), Value::from(format!("k{}", i % 2)));
    }
    put(&t.0, "questions-kind.json", text(&Value::from(questions.clone())));
    questions[0].as_object_mut().unwrap().insert("category".into(), Value::from(7));
    put(&t.0, "questions-bad.json", text(&Value::from(questions)));
    assert_eq!(q_json(&t.0, &["build"]).0, 0);
    t
}

#[test]
fn v200_commands_keep_their_keys() {
    let t = project();
    let auth = q_json(&t.0, &["search", "Authentication"]).1;
    let section = auth["results"][0]["id"].as_str().unwrap();
    let cases: [(&[&str], &[&str]); 14] = [
        (&["doctor"], &["version", "sqlite", "fts5_available"]), // no "python": 4.0 has none
        (&["init", "--dry-run"], &["dry_run", "files", "count"]),
        (&["update"], &["added", "modified", "deleted", "unchanged"]),
        (&["status"], &["state", "changed", "deleted", "files", "edges"]),
        (&["search", "Audit workflow"], &["results", "candidates", "match_mode"]),
        (&["explore", "Audit workflow"], &["results", "nodes", "edges"]),
        (&["read", section], &["sections"]),
        (&["map"], &["nodes", "groups"]),
        (&["related", "docs/auth.md"], &["nodes", "edges", "direction", "depth"]),
        (&["path", "src/users.py", "src/audit.py"], &["found"]),
        (&["impact", "src/audit.py"], &["nodes", "edges"]),
        (&["semantic", "list"], &[]),
        (&["export", "--kind", "json"], &[]),
        (&["backup"], &["output"]),
    ];
    for (args, keys) in cases {
        let (code, data) = q_json(&t.0, args);
        assert_eq!(code, 0, "{args:?}: {data:?}");
        for key in keys {
            assert!(data.get(key).is_some(), "{args:?} {key}");
        }
    }
    assert!(auth["results"][0].get("project").is_some()); // new keys are only added
}

#[test]
fn verify_exit_codes_and_links() {
    let t = project();
    let (code, data) = q_json(&t.0, &["verify"]);
    assert!([0, 1].contains(&code));
    assert!(data.get("links").is_none());
    let (code_links, data) = q_json(&t.0, &["verify", "--links", "--top", "5"]);
    assert_eq!(code_links, code);
    let links = data["links"].as_object().unwrap();
    for key in
        ["references", "resolved", "by_resolution", "broken", "broken_by_cause", "outside_index", "skipped_not_a_path"]
    {
        assert!(links.contains_key(key), "{key}");
    }
    let causes = links["broken_by_cause"].as_object().unwrap().values();
    assert_eq!(links["broken"], causes.map(|c| c["count"].as_i64().unwrap()).sum::<i64>());
}

#[test]
fn errors_and_budgets_unchanged() {
    let t = project();
    assert_eq!(q_json(&t.0, &["search", "x", "--max-chars", "199"]).0, 2);
    assert_eq!(q_json(&t.0, &["read", "no-such-id"]).0, 4); // since 3.1.0 an unknown name is 4 (was 2)
    let (code, data) = q_json(&t.0, &["search", "Authentication", "--max-chars", "400"]);
    assert_eq!(code, 0);
    assert!(pyjson::dumps(&data, Opts::utf8().compact()).chars().count() <= 400);
    t.configure(&obj! {"unknown_key" => 1});
    assert_eq!(q_json(&t.0, &["status"]).0, 2);
}

#[test]
fn benchmark_new_measures() {
    let t = project();
    let (code, data) = q_json(&t.0, &["benchmark", "questions.json", "--max-chars", "100000"]);
    assert_eq!(code, 0, "{data:?}");
    for key in [
        "recall_at_5",
        "relevant_section_precision",
        "average_search_ms",
        "p50_search_ms",
        "p95_search_ms",
        "precision_at_5",
    ] {
        assert!(data.get(key).is_some(), "{key}");
    }
    let number = |v: &Value, key: &str| v[key].as_f64().unwrap();
    assert!(number(&data, "p50_search_ms") <= number(&data, "p95_search_ms"));
    assert!((0.0..=1.0).contains(&number(&data, "precision_at_5")));
    assert_eq!(data["by_category"], obj! {});
    let hits = number(&data["results"][0], "precision_at_5") * 5.0;
    assert!((hits - hits.round()).abs() < 1e-7, "{hits}");
}

#[test]
fn benchmark_kind_and_category() {
    let t = project();
    let (code, data) = q_json(&t.0, &["benchmark", "questions-kind.json", "--max-chars", "100000"]);
    assert_eq!(code, 0, "{data:?}");
    let kinds = data["by_category"].as_object().unwrap();
    assert_eq!(kinds.keys().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(["k0", "k1"]));
    let questions = loads(QUESTIONS).unwrap().as_array().unwrap().len();
    assert_eq!(kinds.values().map(|v| v["questions"].as_u64().unwrap()).sum::<u64>(), questions as u64);
    assert_eq!(q(&t.0, &["benchmark", "questions-bad.json", "--format", "json"]).0, 2);
}

#[test]
fn a_small_budget_keeps_the_link_counts() {
    let items: Vec<Value> = (0..300_usize)
        .map(|i| obj! {"path" => format!("kb/page-{i}.md"), "line" => i, "written" => "../gone.md"})
        .collect();
    let groups = obj! {"NOT_FOUND" => obj! {"count" => 300_usize, "items" => Value::from(items)}};
    let data = obj! {"ok" => false, "state" => "CURRENT",
        "links" => obj! {"references" => 900_usize, "broken" => 300_usize, "broken_by_cause" => groups}};
    let out = loads(&qkb::cli::fitted(data, 2000, None, true).unwrap()).unwrap();
    assert_eq!(out["links"]["broken"].as_i64(), Some(300));
    assert_eq!(out["links"]["broken_by_cause"]["NOT_FOUND"]["count"].as_i64(), Some(300));
    assert_eq!(out["_output"]["truncated"].as_bool(), Some(true));
}

#[test]
fn a_subfolder_finds_the_project_above() {
    let t = project();
    let sub = t.0.join("docs");
    assert_eq!(qkb::cli::project_root(&sub, false, "status"), t.0);
    assert_eq!(qkb::cli::project_root(&sub, true, "status"), sub); // --root is taken as written
    assert_eq!(qkb::cli::project_root(&sub, false, "init"), sub);
    assert_eq!(qkb::cli::project_root(&t.0, false, "status"), t.0);
}

#[test]
fn percentile_nearest_rank() {
    assert_eq!(percentile(&[5.0], 95), 5.0);
    assert_eq!(percentile(&[1.0, 2.0, 3.0, 4.0], 50), 2.0);
    assert_eq!(percentile(&(1..=100).map(f64::from).collect::<Vec<_>>(), 95), 95.0);
}
