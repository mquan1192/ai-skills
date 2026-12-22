//! Port of plugins/q-kb/engine/scripts/usage.py @c15ea02621ad.
//!
//! Optional usage log: one JSON line per search / query / explore / related / impact call, so that the routing and the
//! misses can be reviewed later. Off unless the configuration names a folder:
//!
//! `"usage_log": {"path": "<folder relative to the root>", "query_text": true | false, "miss_score": <number>}`
//!
//! The query text is written only when `query_text` is true; result text never. Any error while writing (locked folder,
//! full disk, bad path) is ignored: a log must never break a search.

use crate::cli::Call;
use crate::core::{Cfg, Res, Row, s, safe_path, val};
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::text::slice;
use qlib::time::{Clock, strftime_local};
use qlib::{fs, num};
use std::path::Path;

const COMMANDS: [&str; 5] = ["search", "query", "explore", "related", "impact"];

/// The log line for one call; `result` may be an error object.
pub fn entry(cfg: &Cfg, call: &Call, result: &Row, ms: f64) -> Row {
    let empty = Map::new();
    let part = |m: &Row, key: &str| m.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
    let log = cfg.get("usage_log").and_then(Value::as_object).unwrap_or(&empty);
    let list = |key: &str| result.get(key).and_then(Value::as_array).filter(|a| !a.is_empty());
    let items = list("results").or_else(|| list("nodes")).map_or(&[][..], Vec::as_slice);
    let top = items.first().and_then(|i| i.get("score")).and_then(Value::as_f64);
    let (model, coverage) = (part(result, "semantic"), part(result, "coverage"));
    let error = result.get("ok") == Some(&Value::Bool(false));
    let low = top.is_some_and(|t| t < log.get("miss_score").and_then(Value::as_f64).unwrap_or(0.0));
    let or = |text: &str, default: &str| Value::from(if text.is_empty() { default } else { text });
    let route = if matches!(call.command, "related" | "impact") { "graph" } else { "text" };
    let covered = || format!("{}/{}", pyjson::repr(&val(&coverage, "best")), pyjson::repr(&val(&coverage, "concepts")));
    let time = strftime_local(&Clock::system(), "%Y-%m-%dT%H:%M:%S%z").unwrap_or_default();
    let mut line = Row::new();
    let mut put = |key: &str, value: Value| line.insert(key.to_owned(), value);
    put("time", Value::from(time));
    put("command", Value::from(call.command));
    put("scope", or(call.args.value("project").unwrap_or(""), "all"));
    put("route", or(s(result, "route"), route));
    put("reason", Value::from(s(result, "reason")));
    put("model", Value::from(model.get("used") == Some(&Value::Bool(true))));
    put("model_reason", Value::from(s(&model, "reason")));
    put("ms", pyjson::f64_value(num::round_n(ms, 1)));
    put("results", Value::from(items.len()));
    put("top_score", top.map_or(Value::Null, |t| pyjson::f64_value(num::round_n(t, 2))));
    put("coverage", if coverage.is_empty() { Value::Null } else { Value::from(covered()) });
    put("miss", Value::from(error || items.is_empty() || low));
    put("error", Value::from(error));
    if log.get("query_text") == Some(&Value::Bool(true)) {
        put("query", Value::from(slice(call.subject(), 0, Some(500))));
    }
    line
}

/// Append one line to `<path>/<yyyy-MM-dd>.jsonl` below the root; true when it was written.
pub fn record(root: &Path, cfg: &Cfg, call: &Call, result: &Row, ms: f64) -> bool {
    let write = || -> Res<bool> {
        let folder = cfg.get("usage_log").and_then(|l| l.get("path")).and_then(Value::as_str).unwrap_or("");
        if folder.is_empty() || !COMMANDS.contains(&call.command) {
            return Ok(false);
        }
        let folder = safe_path(root, folder)?;
        std::fs::create_dir_all(&folder)?;
        let line = pyjson::dumps(&Value::Object(entry(cfg, call, result, ms)), Opts::utf8());
        let file = folder.join(format!("{}.jsonl", Clock::system().today_iso()));
        fs::append_text_native(&file, &format!("{line}\n"))?; // Python wrote this file in text mode
        Ok(true)
    };
    write().unwrap_or(false)
}
