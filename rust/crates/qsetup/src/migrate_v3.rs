//! Port of plugins/q-flow/setup/migrate_v3.py @15209a6ded84 (RS-06): move a flow config (`workflow.config.json`)
//! from schema 2 to schema 3. Pure functions on JSON objects. Schema 1 keys are first moved by `flow::map_legacy`;
//! `map_v3` then applies this table:
//!
//! - mode "team" → "multi"
//! - `team.roles.<ROLE>.writes` → `write_set_templates.<role>` (lower case)
//! - `team.roles.<ROLE>.session_title / session_id / model`, `team.session_map_file`, `team.sprint`, `models` dropped
//! - `team.stale.accepted_hours` → `tasks.lease_minutes` (× 60); the rest of `team.stale` dropped
//! - `team.report.max_waiting_items` → `report.max_waiting_items`; `batch_minute`, `from`, `to`,
//!   `team.docs.publish_windows` dropped
//! - `team.steplog.*` → `steplog.*`; `team.limits`, `policy_file`, `shared_paths`, `shared_paths_except` → top level
//! - any other key is kept and listed as unknown
//!
//! A value already at the new place is never overwritten; the old value is then listed as dropped.

use qlib::pyjson::{self, Map, Value};

pub const SCHEMA: i64 = 3;
const ROLE_DROP: [&str; 3] = ["session_title", "session_id", "model"];
const TEAM_UP: [&str; 4] = ["limits", "policy_file", "shared_paths", "shared_paths_except"];
const TEAM_DROP: [&str; 2] = ["session_map_file", "sprint"];
const REPORT_DROP: [&str; 3] = ["batch_minute", "from", "to"];
/// Top-level keys of schema 3; anything else is "unknown".
const KNOWN_TOP: [&str; 34] = [
    "_note", "schema", "mode", "language", "approver", "project_name", "paths", "zones", "solo", "gate", "release",
    "protected_paths", "context", "clearguard", "preload", "usage", "trash", "daily", "outscan", "turnlog",
    "donewatch", "integrations", "environment", "tasks", "tiers", "autonomy", "report", "limits", "policy_file",
    "shared_paths", "shared_paths_except", "write_set_templates", "api", "steplog",
];

pub type Obj = Map<String, Value>;

/// What a migration did.
#[derive(Debug, Clone, Default)]
pub struct Moves {
    /// (old key, new key, value)
    pub moved: Vec<(String, String, String)>,
    /// (old key, value)
    pub dropped: Vec<(String, String)>,
    pub unknown: Vec<String>,
}

/// The value as JSON on one line, 40 characters at most.
pub fn short(value: &Value) -> String {
    let text = pyjson::dumps(value, pyjson::Opts::utf8());
    if qlib::text::len(&text) <= 40 { text } else { format!("{}…", qlib::text::slice(&text, 0, Some(39))) }
}

/// "team" → "multi"; solo / multi unchanged; anything else None.
pub fn norm_mode(value: Option<&str>) -> Option<&'static str> {
    match value {
        Some("solo") => Some("solo"),
        Some("multi" | "team") => Some("multi"),
        _ => None,
    }
}

impl Moves {
    fn drop(&mut self, old: &str, value: &Value) {
        self.dropped.push((old.to_owned(), short(value)));
    }

    /// Set `data[a][b]… = value` unless a value is already there; record the move or the drop.
    fn put(&mut self, data: &mut Obj, path: &[&str], value: &Value, old: &str) {
        let Some((last, heads)) = path.split_last() else { return };
        let mut node = data;
        for key in heads {
            let next = node.entry((*key).to_owned()).or_insert_with(|| Value::Object(Map::new()));
            let Some(n) = next.as_object_mut() else { return self.drop(old, value) };
            node = n;
        }
        if node.contains_key(*last) {
            self.drop(old, value);
        } else {
            node.insert((*last).to_owned(), value.clone());
            self.moved.push((old.to_owned(), path.join("."), short(value)));
        }
    }
}

/// Move the schema 2 keys of `data` to schema 3.
pub fn map_v3(data: &mut Obj) -> Moves {
    let mut m = Moves::default();
    if data.get("mode").and_then(Value::as_str) == Some("team") {
        data.insert("mode".into(), Value::from("multi"));
        m.moved.push(("mode".into(), "mode".into(), "multi".into()));
    }
    if let Some(v) = data.shift_remove("models") {
        m.drop("models", &v);
    }
    let team = match data.shift_remove("team") {
        Some(Value::Object(t)) => t,
        Some(Value::Null) | None => Map::new(),
        Some(other) => {
            m.drop("team", &other);
            Map::new()
        }
    };
    let mut leftover = Map::new();
    let mut rest_of = |group: &str, key: &str, v: &Value| {
        let node = leftover.entry(group.to_owned()).or_insert_with(|| Value::Object(Map::new()));
        if let Some(n) = node.as_object_mut() {
            n.insert(key.to_owned(), v.clone());
        }
    };
    let mut plain: Vec<(String, Value)> = Vec::new();
    for (key, value) in &team {
        let old = format!("team.{key}");
        match (key.as_str(), value.as_object()) {
            ("roles", Some(roles)) => {
                for (role, spec) in roles {
                    let Some(spec) = spec.as_object() else {
                        rest_of("roles", role, spec);
                        continue;
                    };
                    let mut spec = spec.clone();
                    for sub in ROLE_DROP {
                        if let Some(v) = spec.shift_remove(sub) {
                            m.drop(&format!("{old}.{role}.{sub}"), &v);
                        }
                    }
                    if let Some(v) = spec.shift_remove("writes") {
                        let at = ["write_set_templates", &role.to_lowercase()];
                        m.put(data, &at, &v, &format!("{old}.{role}.writes"));
                    }
                    if !spec.is_empty() {
                        rest_of("roles", role, &Value::Object(spec));
                    }
                }
            }
            (k, _) if TEAM_DROP.contains(&k) => m.drop(&old, value),
            ("stale", Some(stale)) => {
                for (sub, v) in stale {
                    let hours = v.as_f64().filter(|h| sub == "accepted_hours" && *h > 0.0);
                    match hours.and_then(|h| qlib::num::round_int(h * 60.0)) {
                        Some(n) => m.put(data, &["tasks", "lease_minutes"], &Value::from(n), &format!("{old}.{sub}")),
                        None => m.drop(&format!("{old}.{sub}"), v),
                    }
                }
            }
            ("report", Some(report)) => {
                for (sub, v) in report {
                    if sub == "max_waiting_items" {
                        m.put(data, &["report", sub], v, &format!("{old}.{sub}"));
                    } else if REPORT_DROP.contains(&sub.as_str()) {
                        m.drop(&format!("{old}.{sub}"), v);
                    } else {
                        rest_of("report", sub, v);
                    }
                }
            }
            ("docs", Some(docs)) => {
                for (sub, v) in docs {
                    if sub == "publish_windows" {
                        m.drop(&format!("{old}.{sub}"), v);
                    } else {
                        rest_of("docs", sub, v);
                    }
                }
            }
            ("steplog", Some(steplog)) => {
                for (sub, v) in steplog {
                    m.put(data, &["steplog", sub], v, &format!("{old}.{sub}"));
                }
            }
            (k, _) if TEAM_UP.contains(&k) => m.put(data, &[k], value, &old),
            _ => plain.push((key.clone(), value.clone())),
        }
    }
    leftover.extend(plain);
    if !leftover.is_empty() {
        let mut names: Vec<&String> = leftover.keys().collect();
        names.sort();
        m.unknown.extend(names.iter().map(|k| format!("team.{k}")));
        data.insert("team".into(), Value::Object(leftover));
    }
    m.unknown.extend(data.keys().filter(|k| !KNOWN_TOP.contains(&k.as_str()) && *k != "team").cloned());
    data.insert("schema".into(), Value::from(SCHEMA));
    m
}
