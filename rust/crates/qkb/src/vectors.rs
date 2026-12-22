//! Port of plugins/q-kb/engine/scripts/vectors.py @66dbb9aab16c (RS-09).
//!
//! Model search is not part of this version: the configuration keys stay valid, `status` still shows them, the router gate
//! still explains its choice, and a search that asks for the model answers `semantic: {"used": false, "state":
//! "unavailable", "reason": ...}` with the result of the text search. A search never fails because of the model.

use crate::core::{Cfg, KErr, Res, Store, connect_readonly, safe_path};
use crate::rx;
use qlib::pyjson::{Map, Value};
use qlib::re::StaticRe;
use qlib::text::slice;
use qlib::{obj, re_static};
use std::path::PathBuf;

/// Accepted values of `embedding.backend`.
pub const BACKENDS: [&str; 2] = ["none", "onnx-local"];
const STORE: &str = ".qkb/cache/vectors.sqlite3";

re_static!(
    EXACT,
    r"[/\\]|::|\w+\.\w{1,5}\b|\b[A-Z]{2,}[-_]?\d|\b\w*\d\w*\b|\b[a-z]+[A-Z]\w*|\b[A-Z][a-z0-9]+[A-Z]\w*|\b[A-Za-z]+_[A-Za-z_]+\b"
);
re_static!(PLAIN_WORD, r"[^\W\d_]{2,}");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 2] {
    [&EXACT, &PLAIN_WORD]
}

pub struct Settings {
    pub backend: String,
    pub model: String,
    pub mode: String,
    pub min_words: usize,
    pub min_coverage: f64,
}

pub fn settings(cfg: &Cfg) -> Settings {
    let e = cfg.get("embedding");
    let text = |key: &str, default: &str| e.and_then(|e| e.get(key)).and_then(Value::as_str).unwrap_or(default).to_owned();
    let number = |key: &str| e.and_then(|e| e.get(key)).and_then(Value::as_f64);
    Settings {
        backend: text("backend", "none"),
        model: text("model", ""),
        mode: text("mode", "auto"),
        min_words: number("min_words").map_or(3, |n| n as usize),
        min_coverage: number("min_coverage").unwrap_or(0.6),
    }
}

fn model_folder(store: &Store, name: &str) -> Res<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(KErr::q("embedding.model must name a folder under .qkb/models/"));
    }
    safe_path(&store.root, &format!(".qkb/models/{name}"))
}

/// Why no model can be used: always an error in this version.
fn unavailable(store: &Store) -> KErr {
    let s = settings(&store.cfg);
    if s.backend == "none" {
        return KErr::q("embedding backend is off");
    }
    let folder = match model_folder(store, &s.model) {
        Ok(f) => f,
        Err(e) => return e,
    };
    let model = [folder.join("onnx").join("model.onnx"), folder.join("model.onnx")].iter().any(|p| p.is_file());
    if !model || !folder.join("tokenizer.json").is_file() {
        return KErr::q(format!("model files missing (onnx/model.onnx and tokenizer.json) in {}", s.model));
    }
    KErr::q("model search is not part of this version; set embedding.backend to none")
}

/// The `embed` command: a clean error, nothing is written.
pub fn refresh(store: &Store) -> Res<Value> {
    Err(unavailable(store))
}

/// View for `status`.
pub fn status(store: &Store) -> Res<Value> {
    let s = settings(&store.cfg);
    let path = safe_path(&store.root, STORE)?;
    // The file of an older version may be there; it is only counted.
    let count = || connect_readonly(&path).and_then(|db| Ok(db.query_row("SELECT count(*) FROM vec", [], |r| r.get::<_, i64>(0))?));
    let vectors = if path.is_file() { count().map_or(Value::Null, Value::from) } else { Value::from(0) };
    let model = Some(s.model).filter(|m| !m.is_empty());
    Ok(obj! {"backend" => s.backend, "model" => model, "mode" => s.mode, "vectors" => vectors})
}

/// `(use, reason)`. Never for exact terms (numbers, dates, codes, paths, identifiers, error codes).
pub fn gate(store: &Store, query: &str, result: &Map<String, Value>, top: usize, mode: Option<&str>) -> (bool, String) {
    let s = settings(&store.cfg);
    let no = |why: &str| (false, why.to_owned());
    if s.backend == "none" {
        return no("model search off (embedding.backend none)");
    }
    match mode.unwrap_or(&s.mode) {
        "off" => return no("--semantic off"),
        "on" => return (true, "--semantic on".into()),
        _ => {}
    }
    if rx::hit(&EXACT, query) {
        return no("exact terms (number / code / path / identifier) stay on text search");
    }
    if rx::all(&PLAIN_WORD, query).len() < s.min_words {
        return no("short query: text search");
    }
    let results = result.get("results").and_then(Value::as_array).into_iter().flatten();
    let sections = results.filter(|r| r.get("section_id").is_some_and(|v| !v.is_null())).count();
    if sections < top {
        return (true, format!("weak text match ({sections} of {top} hits)"));
    }
    let covered = |key: &str| result.get("coverage").and_then(|c| c.get(key)).and_then(Value::as_u64).unwrap_or(0);
    let (best, concepts) = (covered("best"), covered("concepts"));
    if concepts > 0 && (best as f64 / concepts as f64) < s.min_coverage {
        return (true, format!("weak text match (best section covers {best} of {concepts} concepts)"));
    }
    no("text search strong enough")
}

/// Add `semantic` to a text-search result.
pub fn apply(store: &Store, query: &str, result: &mut Map<String, Value>, top: usize, mode: Option<&str>) {
    let (wanted, reason) = gate(store, query, result, top, mode);
    let view = if wanted {
        let e = unavailable(store);
        obj! {"used" => false, "state" => "unavailable", "reason" => format!("{}: {}", e.class(), slice(e.text(), 0, Some(200)))}
    } else {
        obj! {"used" => false, "reason" => reason}
    };
    result.insert("semantic".into(), view);
}
