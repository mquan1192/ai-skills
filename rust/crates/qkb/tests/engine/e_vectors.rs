//! `test_e_vectors.py`: what stays of the model search without a model: configuration, router gate, fallback.

use crate::support::{Fixture, error, is_refusal, put, q_json, results};
use qkb::core::{Row, defaults, load_config};
use qkb::engine::{self, Search};
use qkb::vectors;
use qlib::obj;
use qlib::pyjson::Value;

const PAGES: [(&str, &str); 3] = [
    (
        "kb/demo/garage.md",
        "# Garage\n## Car fix guide\nHow to fix a car engine at the garage: open the hood, check oil.\n",
    ),
    ("kb/demo/kitchen.md", "# Kitchen\n## Recipes\nBake bread with flour and water.\n"),
    ("kb/demo/codes.md", "# Codes\n## Error E-1001\nError E-1001 means the job stopped.\n"),
];
pub const MODEL: &str = ".qkb/models/mock-model";
const QUESTION: &str = "how do I mend my automobile";

fn embedding() -> Value {
    obj! {"backend" => "onnx-local", "model" => "mock-model", "mode" => "auto", "weight" => 1.0, "min_words" => 3}
}

fn config(embedding: Value) -> Value {
    obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"], "embedding" => embedding}
}

/// Pages, a model folder with files that are no model, and their hash record.
pub fn garage() -> Fixture {
    let f = Fixture::files(&PAGES, &config(embedding()));
    put(&f.root, &format!("{MODEL}/onnx/model.onnx"), "not a real model");
    put(&f.root, &format!("{MODEL}/tokenizer.json"), "{}");
    record(&f, &qlib::hash::sha256_hex(b"not a real model"));
    f
}

fn record(f: &Fixture, model_hash: &str) {
    let tokenizer = qlib::hash::sha256_hex(b"{}");
    let text = format!("model: mock-model\nonnx/model.onnx  sha256 {model_hash}\ntokenizer.json  sha256 {tokenizer}\n");
    put(&f.root, &format!("{MODEL}/MODEL.txt"), text);
}

/// `--semantic on`, 5 hits.
pub fn search_on(f: &Fixture, question: &str) -> Row {
    engine::search(&f.store, question, Search { top: 5, project: None, semantic: Some("on") }).unwrap()
}

/// The text search that the gate looks at.
struct Text {
    mode: Option<&'static str>,
    match_mode: &'static str,
    hits: usize,
    best: usize,
    concepts: usize,
}

const STRONG: Text = Text { mode: None, match_mode: "all_terms", hits: 5, best: 4, concepts: 4 };
/// Partial terms: the best section covers 1 of 4 concepts.
const PARTIAL: Text = Text { match_mode: "partial_terms", best: 1, ..STRONG };

fn gate(f: &Fixture, query: &str, t: &Text) -> (bool, String) {
    let hits: Vec<Value> = (0..t.hits).map(|i| obj! {"section_id" => i.to_string()}).collect();
    let result = obj! {"match_mode" => t.match_mode, "results" => hits,
    "coverage" => obj! {"best" => t.best, "concepts" => t.concepts}};
    vectors::gate(&f.store, query, result.as_object().unwrap(), 5, t.mode)
}

#[test]
fn exact_terms_never_use_the_model() {
    let f = garage();
    for query in [
        "error E-1001 when the job stops",
        "job stops after 30 minutes",
        "see src/job.cpp for the fix",
        "what does stopJob do here",
        "what does stop_job do here",
        "ERR50012B shown on screen",
        "version 2.1 changes",
        "MaxRetryCount default value",
        "where is OrderService created", // PascalCase names
    ] {
        let (wanted, reason) = gate(&f, query, &Text { hits: 0, ..PARTIAL });
        assert!(!wanted, "{query}");
        assert!(reason.starts_with("exact terms"), "{query}: {reason}");
    }
}

#[test]
fn weak_or_short() {
    let f = garage();
    let wanted = |query: &str, t: Text| gate(&f, query, &t).0;
    assert!(wanted(QUESTION, PARTIAL));
    assert!(wanted(QUESTION, Text { hits: 2, ..STRONG }));
    assert!(!wanted(QUESTION, STRONG)); // strong text search
    assert!(!wanted(QUESTION, Text { best: 3, concepts: 5, ..STRONG })); // 60 % covered = strong enough
    assert!(wanted(QUESTION, Text { best: 2, ..STRONG })); // 50 % is weak (default 0.6)
    assert!(wanted(QUESTION, Text { best: 1, ..STRONG }));
    assert!(!wanted("automobile", PARTIAL)); // short
    assert!(wanted("automobile", Text { mode: Some("on"), ..STRONG }));
    assert!(!wanted(QUESTION, Text { mode: Some("off"), ..PARTIAL }));
}

#[test]
fn backend_off_by_default() {
    let off = defaults()["embedding"].clone();
    assert_eq!(off["backend"], "none");
    let mut f = garage();
    f.store.cfg.insert("embedding".into(), off);
    let (wanted, reason) = gate(&f, QUESTION, &PARTIAL);
    assert!(!wanted);
    assert!(reason.contains("off"));
}

/// The folder name of `test_profile_and_folder_name`; profiles are not read any more.
#[test]
fn folder_name() {
    let mut f = garage();
    for bad in ["../x", "", ".", "..", "a/b", "a\\b"] {
        let mut e = embedding();
        e["model"] = bad.into();
        f.store.cfg.insert("embedding".into(), e);
        assert!(error(vectors::refresh(&f.store)).contains("must name a folder"), "{bad}");
    }
}

/// The text-only half of `test_paraphrase_found_by_model_only_when_needed`.
#[test]
fn exact_question_stays_on_text_search() {
    let f = garage();
    let exact = f.search5("Error E-1001");
    assert_eq!(exact["semantic"]["used"], false);
    assert!(exact["semantic"].get("state").is_none());
    assert_eq!(results(&exact)[0]["heading"], "Error E-1001");
}

#[test]
fn any_problem_falls_back_to_text() {
    let f = garage();
    let unavailable = |f: &Fixture| {
        let result = search_on(f, QUESTION);
        assert_eq!(result["semantic"]["used"], false);
        assert_eq!(result["semantic"]["state"], "unavailable");
        let mut plain =
            engine::search(&f.store, QUESTION, Search { top: 5, project: None, semantic: Some("off") }).unwrap();
        plain["semantic"] = result["semantic"].clone();
        assert_eq!(result, plain); // the result of the text search, nothing else
    };
    unavailable(&f); // no vectors yet
    record(&f, &"1".repeat(64)); // broken model hash
    unavailable(&f);
    std::fs::remove_dir_all(f.root.join(MODEL)).unwrap(); // no model files
    unavailable(&f);
}

#[test]
fn status_and_cli() {
    let f = garage();
    assert_eq!(engine::status(&f.store, false).unwrap()["embedding"]["backend"], "onnx-local");
    f.configure(&config(defaults()["embedding"].clone()));
    let (code, data) = q_json(&f.root, &["search", QUESTION, "--semantic", "auto"]);
    assert_eq!(code, 0, "{data}");
    assert_eq!(data["semantic"]["used"], false);
    assert_eq!(q_json(&f.root, &["embed"]).0, 2); // backend none -> clear error, nothing written
    assert!(!f.root.join(".qkb/cache/vectors.sqlite3").exists());
    assert_eq!(q_json(&f.root, &["status", "--quick"]).1["embedding"]["backend"], "none");
}

#[test]
fn invalid_embedding_config() {
    let f = garage();
    for (key, bad) in [
        ("backend", Value::from("cloud")),
        ("mode", "always".into()),
        ("weight", "x".into()),
        ("min_words", 0.into()),
        ("other", 1.into()),
        ("min_coverage", 2.into()),
    ] {
        let mut e = defaults()["embedding"].clone();
        e.as_object_mut().unwrap().insert(key.into(), bad);
        f.configure(&config(e));
        assert!(load_config(&f.root, true).is_err_and(|e| is_refusal(&e)), "{key}");
    }
}
