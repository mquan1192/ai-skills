//! Port of plugins/q-kb/engine/scripts/semantic.py @f867ab05ce1b (RS-09).
//!
//! Inferred relationships reviewed by a person. Never calls a model or the network.

use crate::core::{KErr, REL_TYPES, Res, Row, Store, json_text, now, object, owned, read_text, s, safe_path, span, val};
use crate::ident;
use crate::rx::slashes;
use qlib::pyjson::{self, Map, Value};
use qlib::text::{py_float, splitlines, strip};
use qlib::{num, obj};
use rusqlite::params;
use std::collections::BTreeSet;

/// The proposer's own confidence, five fixed steps (rubric: skills/index/references/trust.md). Optional: proposals written
/// before 3.1.0 have none. It only orders the review list; it never approves or rejects anything.
pub const CONFIDENCE: [(f64, &str); 5] =
    [(0.95, "stated"), (0.85, "explicit"), (0.75, "combined"), (0.65, "indirect"), (0.55, "weak")];

/// Action of the row in `reviews` that holds the confidence of a proposal.
const SCORE: &str = "PROPOSED";

fn label(score: f64) -> Option<&'static str> {
    CONFIDENCE.iter().find(|c| c.0 == score).map(|c| c.1)
}

/// Confidence given when the proposal was imported; `None` for a proposal without one. The stored payload and its ID do not
/// hold it: an older engine still reads the proposal, and the same relation with another score keeps its review decision.
fn score_of(store: &Store, id: &str) -> Res<Option<f64>> {
    let sql = "SELECT rationale FROM reviews WHERE proposal_id=? AND action=? ORDER BY id LIMIT 1";
    let row = store.row(sql, params![id, SCORE])?;
    let score = row.and_then(|r| py_float(s(&r, "rationale").split_once('=')?.1));
    Ok(score.filter(|v| label(*v).is_some()))
}

fn invalid(errors: Vec<String>) -> Value {
    obj! {"state" => "INVALID", "errors" => errors}
}

/// `validate(...)["state"] == "VALID"`.
pub fn valid(validation: &Value) -> bool {
    validation.get("state").and_then(Value::as_str) == Some("VALID")
}

pub fn validate(store: &Store, data: &Value) -> Res<Value> {
    const FIELDS: [&str; 5] = ["source", "target", "relation", "rationale", "evidence"];
    let one = |text: String| Ok(invalid(vec![text]));
    let Some(data) = data.as_object() else { return one("Proposal must be an object".into()) };
    if !FIELDS.iter().all(|k| data.contains_key(*k)) || data.keys().any(|k| k != "confidence" && !FIELDS.contains(&k.as_str())) {
        return one("Fields must be exactly source,target,relation,rationale,evidence (confidence is optional)".into());
    }
    if data.get("confidence").is_some_and(|c| !c.is_f64() || c.as_f64().and_then(label).is_none()) {
        let steps: Vec<String> = CONFIDENCE.iter().map(|c| format!("{:.2}", c.0)).collect();
        return one(format!("confidence must be one of {}", steps.join(", ")));
    }
    if FIELDS.iter().take(4).any(|k| strip(s(data, k)).is_empty()) {
        return one("Identifiers, relation and rationale must be nonempty strings".into());
    }
    let mut errors: Vec<String> = Vec::new();
    let relation = s(data, "relation");
    if !REL_TYPES.contains(&relation) || relation == "CONTAINS" {
        errors.push("Unsupported semantic relation (CONTAINS is structural only)".into());
    }
    let mut endpoints = Vec::new();
    for key in ["source", "target"] {
        match store.node_row(s(data, key))?.filter(|n| s(n, "status") == "CONFIRMED") {
            None => errors.push(format!("Endpoint must be an existing confirmed node: {key}")),
            Some(node) => {
                if store.source_status(s(&node, "path"), s(&node, "hash")) != "CURRENT" {
                    errors.push(format!("Endpoint source is stale or missing: {key}"));
                }
                endpoints.push(owned(&node, "path"));
            }
        }
    }
    if s(data, "source") == s(data, "target") {
        errors.push("Semantic self-relationships are not accepted".into());
    }
    let evidence = data.get("evidence").and_then(Value::as_array).filter(|e| (1..=16).contains(&e.len()));
    let Some(evidence) = evidence else {
        errors.push("Provide 1..16 exact evidence spans".into());
        return Ok(invalid(errors));
    };
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    for item in evidence {
        match check_evidence(store, item)? {
            Ok(path) => {
                covered.insert(path);
            }
            Err(problem) => errors.push(problem.to_owned()),
        }
    }
    if endpoints.iter().any(|p| !covered.contains(p.as_str())) {
        errors.push("Evidence must cover the source files of both endpoints".into());
    }
    let state = if errors.is_empty() { "VALID" } else { "INVALID" };
    let note = "Matching evidence does not establish semantic truth; human review is required";
    Ok(obj! {"state" => state, "errors" => errors, "note" => note})
}

/// The path that one exact quotation covers, or what is wrong with it.
fn check_evidence<'a>(store: &Store, item: &'a Value) -> Res<Result<&'a str, &'static str>> {
    const FIELDS: [&str; 6] = ["path", "section_id", "start", "end", "quote", "hash"];
    let Some(ev) = item.as_object().filter(|e| e.len() == FIELDS.len() && FIELDS.iter().all(|k| e.contains_key(*k))) else {
        return Ok(Err("Evidence fields must be exactly path,section_id,start,end,quote,hash"));
    };
    let text = |key: &str| ev.get(key).and_then(Value::as_str);
    let (Some(path), Some(quote), Some(hash)) = (text("path"), text("quote").filter(|q| !q.is_empty()), text("hash")) else {
        return Ok(Err("Evidence strings are invalid"));
    };
    let line = |key: &str| ev.get(key).and_then(Value::as_i64).filter(|n| *n >= 1);
    let (Some(start), Some(end)) = (line("start"), line("end").filter(|e| line("start").is_none_or(|s| s <= *e))) else {
        return Ok(Err("Evidence line range is invalid"));
    };
    if !ev.get("section_id").is_some_and(|v| v.is_null() || v.is_string()) {
        return Ok(Err("section_id must be a string or null"));
    }
    let Ok((content, current, _)) = store.scope.read(path) else {
        return Ok(Err("Evidence file unavailable or outside permitted scope"));
    };
    if current != hash {
        return Ok(Err("Evidence hash does not match current source"));
    }
    let indexed = store.row("SELECT hash FROM files WHERE path=?", params![path])?;
    if indexed.is_none_or(|r| s(&r, "hash") != hash) {
        return Ok(Err("Evidence is not indexed at its current hash; update first"));
    }
    let lines = splitlines(&content, false);
    if end > crate::core::line_no(lines.len()) || span(&lines, start, end, "\n") != quote {
        return Ok(Err("Evidence quote does not exactly match the specified source span"));
    }
    if store.scope.category(path) == Some("markdown") {
        let sql = "SELECT min(start) AS first, max(\"end\") AS last FROM sections WHERE section_id=? AND path=?";
        let row = store.row(sql, params![text("section_id"), path])?.unwrap_or_default();
        let number = |key: &str| row.get(key).and_then(Value::as_i64);
        if number("first").is_none_or(|n| n > start) || number("last").is_none_or(|n| n < end) {
            return Ok(Err("Evidence section and line range do not match"));
        }
    }
    Ok(Ok(path))
}

fn payload(row: &Row) -> Value {
    Value::Object(object(s(row, "payload")))
}

fn add_review(store: &Store, id: &str, action: &str, reviewer: &str, rationale: &str) -> Res<()> {
    let sql = "INSERT INTO reviews(proposal_id,at,action,reviewer,rationale) VALUES (?,?,?,?,?)";
    store.run(sql, params![id, now(), action, reviewer, rationale]).map(|_| ())
}

/// Mark proposals whose evidence or endpoints changed; how many.
pub fn refresh(store: &Store) -> Res<usize> {
    let mut count = 0;
    store.hash_cache.borrow_mut().clear();
    for row in store.rows("SELECT * FROM proposals WHERE validation='VALID'", [])? {
        if !valid(&validate(store, &payload(&row))?) {
            let id = s(&row, "id");
            store.run("UPDATE proposals SET validation='STALE',updated_at=? WHERE id=?", params![now(), id])?;
            add_review(store, id, "INVALIDATED", "engine", "Source evidence or endpoint changed")?;
            count += 1;
        }
    }
    Ok(count)
}

pub fn import_proposals(store: &Store, file: &str) -> Res<Value> {
    let normalized = slashes(file);
    if !normalized.starts_with(".qkb/proposals/") || !(normalized.ends_with(".json") || normalized.ends_with(".jsonl")) {
        return Err(KErr::q("Proposal input must be a .json/.jsonl file inside .qkb/proposals/"));
    }
    let text = read_text(&safe_path(&store.root, &normalized)?)?;
    let data = if normalized.ends_with(".jsonl") {
        let lines = splitlines(&text, false).into_iter().filter(|l| !strip(l).is_empty());
        lines.map(|l| Ok(pyjson::loads(l)?)).collect::<Res<Vec<Value>>>()?
    } else {
        match pyjson::loads(&text)? {
            Value::Array(a) => a,
            one => vec![one],
        }
    };
    if data.is_empty() || data.len() > 1000 {
        return Err(KErr::q("Import requires 1..1000 proposals"));
    }
    let mut prepared: Vec<(String, Value, Option<f64>)> = Vec::new();
    for proposal in data {
        let result = validate(store, &proposal)?;
        if !valid(&result) {
            let errors = result.get("errors").map_or_else(Vec::new, crate::core::texts);
            return Err(KErr::q(format!("Proposal rejected: {}", errors.join("; "))));
        }
        let mut plain = proposal.as_object().cloned().unwrap_or_default();
        let score = plain.shift_remove("confidence").and_then(|v| v.as_f64());
        let plain = Value::Object(plain);
        prepared.push((ident!("proposal", plain.clone()), plain, score));
    }
    let (mut ids, mut existing) = (Vec::new(), Vec::new());
    store.tx(|| {
        for (id, proposal, score) in prepared {
            if store.row("SELECT 1 AS found FROM proposals WHERE id=?", params![id])?.is_some() {
                existing.push(id.clone());
            } else if let Some(score) = score {
                add_review(store, &id, SCORE, "proposer", &format!("confidence={score:.2}"))?;
            }
            let none = None::<String>;
            store.run(
                "INSERT OR IGNORE INTO proposals VALUES (?,?,?,?,?,?,?,?)",
                params![id, json_text(&proposal), "PENDING", "VALID", none, none, now(), now()],
            )?;
            ids.push(id);
        }
        Ok(())
    })?;
    Ok(obj! {"ids" => ids, "existing" => existing, "decision" => "PENDING (existing decisions preserved)",
             "note" => "No edge is added to the approved graph"})
}

/// A review aid for explicit contradictions, not a theorem prover.
fn conflicts(store: &Store, data: &Value) -> Res<Vec<Value>> {
    const DEPENDENCIES: [&str; 4] = ["DEPENDS_ON", "REQUIRES", "IMPLEMENTS", "USES"];
    let mut candidates = store.rows("SELECT source,target,relation,id FROM edges WHERE state='CURRENT'", [])?;
    for row in store.rows("SELECT * FROM proposals WHERE decision='APPROVED' AND validation='VALID'", [])? {
        let p = payload(&row);
        if valid(&validate(store, &p)?)
            && let Value::Object(mut p) = p
        {
            p.insert("id".into(), val(&row, "id"));
            candidates.push(p);
        }
    }
    let empty = Map::new();
    let data = data.as_object().unwrap_or(&empty);
    let (source, target, relation) = (s(data, "source"), s(data, "target"), s(data, "relation"));
    let mut found = Vec::new();
    for other in candidates {
        let (from, to, kind) = (s(&other, "source"), s(&other, "target"), s(&other, "relation"));
        if (from, to) != (source, target) && (from, to) != (target, source) {
            continue;
        }
        let overlaps = |a: &str, b: &str| a == "CONFLICTS_WITH" && DEPENDENCIES.contains(&b);
        if overlaps(relation, kind) || overlaps(kind, relation) {
            let reason = "Conflict relation overlaps a dependency; review meaning";
            found.push(obj! {"id" => val(&other, "id"), "reason" => reason});
        }
        if relation == "SUPERSEDES" && kind == "SUPERSEDES" && source == to {
            found.push(obj! {"id" => val(&other, "id"), "reason" => "Reciprocal supersession"});
        }
    }
    Ok(found)
}

/// A decision and who made it.
pub struct Review<'a> {
    pub approve: bool,
    pub reviewer: &'a str,
    pub rationale: &'a str,
    pub human_approved: bool,
    pub ack_conflicts: bool,
}

pub fn review(store: &Store, id: &str, r: &Review<'_>) -> Res<Value> {
    let row = store.row("SELECT * FROM proposals WHERE id=?", params![id])?.ok_or_else(|| KErr::q("Unknown proposal ID"))?;
    if strip(r.reviewer).is_empty() || strip(r.rationale).is_empty() {
        return Err(KErr::q("Reviewer and review rationale are required"));
    }
    let data = payload(&row);
    let current = valid(&validate(store, &data)?);
    let warnings = conflicts(store, &data)?;
    if r.approve {
        if !r.human_approved {
            return Err(KErr::q("Approval requires --human-approved after actual explicit human review"));
        }
        if !current {
            return Err(KErr::q("Stale/invalid evidence cannot be approved; retrieve current evidence and propose again"));
        }
        if !warnings.is_empty() && !r.ack_conflicts {
            return Err(KErr::q(
                "Potential contradictory relationships; review semantic show, then use --ack-conflicts only after human resolution",
            ));
        }
    }
    let decision = if r.approve { "APPROVED" } else { "REJECTED" };
    store.tx(|| {
        store.run(
            "UPDATE proposals SET decision=?,validation=?,reviewer=?,rationale=?,updated_at=? WHERE id=?",
            params![decision, if current { "VALID" } else { "STALE" }, r.reviewer, r.rationale, now(), id],
        )?;
        add_review(store, id, decision, r.reviewer, r.rationale)
    })?;
    Ok(obj! {"id" => id, "decision" => decision, "origin" => "INFERRED", "conflicts" => warnings})
}

pub fn show(store: &Store, id: Option<&str>) -> Res<Value> {
    let rows = match id {
        Some(id) => store.rows("SELECT * FROM proposals WHERE id=?", params![id])?,
        None => store.rows("SELECT * FROM proposals ORDER BY created_at DESC", [])?,
    };
    let mut results: Vec<(f64, Value)> = Vec::new();
    for row in rows {
        let mut data = payload(&row);
        let validation = validate(store, &data)?;
        let conflicts = conflicts(store, &data)?;
        // Never show outdated coordinates or quotes as current evidence.
        if !valid(&validation)
            && let Some(evidence) = data.get_mut("evidence").and_then(Value::as_array_mut)
        {
            for e in evidence {
                let field = |key: &str| e.get(key).cloned().unwrap_or(Value::Null);
                *e = obj! {"path" => field("path"), "hash" => field("hash"), "start" => Value::Null, "end" => Value::Null,
                           "quote" => Value::Null, "source_status" => "STALE"};
            }
        }
        let score = score_of(store, s(&row, "id"))?;
        let entry = obj! {"id" => val(&row, "id"), "decision" => val(&row, "decision"),
            "confidence" => score.map(|v| num::round_n(v, 2)), "confidence_label" => score.and_then(label),
            "stored_validation" => val(&row, "validation"), "current_validation" => validation, "proposal" => data,
            "conflicts" => conflicts};
        results.push((score.unwrap_or(0.0), entry));
    }
    // Highest confidence first; proposals without a score keep their order (newest first) after the scored ones.
    results.sort_by(|a, b| b.0.total_cmp(&a.0));
    let proposals: Vec<Value> = results.into_iter().map(|r| r.1).collect();
    let note = "CLI records an asserted human decision; it does not authenticate reviewer identity";
    Ok(obj! {"proposals" => proposals, "note" => note})
}
