//! `test_semantic_model.py`: search works with and without a model folder, whatever is in it.

use crate::support::{Tmp, put, q, q_json};
use qlib::obj;
use qlib::pyjson::{self, Opts, Value};

const PAGE: &str = "# Garage\n## Car fix\nHow to fix a car engine at the garage: open the hood, check the oil.\n";

fn on(mode: &str) -> Value {
    obj! {"backend" => "onnx-local", "model" => "e5", "mode" => mode}
}

/// A built project, then configured. The file holds only the keys given.
fn project(embedding: Option<Value>) -> Tmp {
    let t = Tmp::new();
    let write = |cfg: &Value| put(&t.0, ".qkb/config.json", pyjson::dumps(cfg, Opts::utf8()));
    let mut cfg = obj! {"knowledge_paths" => vec!["kb"]};
    put(&t.0, "kb/garage.md", PAGE);
    write(&cfg);
    let (code, stdout, stderr) = q(&t.0, &["build"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    if let Some(e) = embedding {
        cfg.as_object_mut().unwrap().insert("embedding".into(), e);
    }
    write(&cfg);
    t
}

/// Keyword results are still returned; the `semantic` part says why there was no model.
fn fallback(t: &Tmp, extra: &[&str], reason: &str) -> Value {
    let (code, data) = q_json(&t.0, &[&["search", "fix car engine"], extra].concat());
    assert_eq!(code, 0, "{data}");
    assert_eq!(data["results"][0]["path"], "kb/garage.md", "{data}");
    let semantic = data["semantic"].clone();
    assert_eq!(semantic["used"], false);
    assert!(semantic["reason"].as_str().unwrap().contains(reason), "{semantic}");
    semantic
}

const ON: &[&str] = &["--semantic", "on"];

#[test]
fn default_config_is_keyword_only() {
    assert!(fallback(&project(None), &[], "off").get("state").is_none());
}

#[test]
fn model_absent() {
    let semantic = fallback(&project(Some(on("on"))), ON, "model files missing");
    assert_eq!(semantic["state"], "unavailable");
}

#[test]
fn model_absent_auto_mode_and_text_output() {
    let t = project(Some(on("auto")));
    fallback(&t, &[], "");
    let (code, stdout, _) = q(&t.0, &["search", "fix car engine"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("kb/garage.md"));
}

#[test]
fn embed_without_model_is_a_clean_error() {
    let (code, stdout, stderr) = q(&project(Some(on("on"))).0, &["embed"]);
    assert_ne!(code, 0);
    assert!((stdout + &stderr).contains("model files missing"));
}

#[test]
fn broken_wrong_files() {
    let t = project(Some(on("on")));
    put(&t.0, ".qkb/models/e5/readme.txt", "not a model");
    assert_eq!(fallback(&t, ON, "model files missing")["state"], "unavailable");
}

/// `test_broken_no_record`, `test_broken_hash_mismatch`, `test_matching_hashes_depend_on_runtime_only`: this version opens
/// no model file, so each folder gives the same answer.
#[test]
fn any_model_folder_falls_back() {
    let hash = |data: &[u8]| qlib::hash::sha256_hex(data);
    let record = |model: &str| format!("onnx/model.onnx  sha256 {model}\ntokenizer.json  sha256 {}\n", hash(b"{}"));
    for record in [None, Some(record(&"0".repeat(64))), Some(record(&hash(b"fake")))] {
        let t = project(Some(on("on")));
        put(&t.0, ".qkb/models/e5/onnx/model.onnx", "fake");
        put(&t.0, ".qkb/models/e5/tokenizer.json", "{}");
        if let Some(text) = record {
            put(&t.0, ".qkb/models/e5/MODEL.txt", text);
        }
        let semantic = fallback(&t, ON, "model search is not part of this version");
        assert_eq!(semantic["state"], "unavailable");
    }
}

/// The engine side of `test_bad_config_value_is_reported`.
#[test]
fn bad_model_name_falls_back() {
    let bad = obj! {"backend" => "onnx-local", "model" => "../x", "mode" => "on"};
    let semantic = fallback(&project(Some(bad)), ON, "must name a folder");
    assert_eq!(semantic["state"], "unavailable");
}
