//! `test_semantic.py`.

use crate::support::{Fixture, is_refusal, json, list};
use qkb::core::{Res, Row};
use qkb::semantic::{self, Review};
use qlib::pyjson::Value;

fn state(f: &Fixture, proposal: &Value) -> Value {
    semantic::validate(&f.store, proposal).unwrap()["state"].clone()
}

fn review(f: &Fixture, id: &str, approve: bool, rationale: &str, human: bool, ack: bool) -> Res<Value> {
    let r = Review { approve, reviewer: "Reviewer", rationale, human_approved: human, ack_conflicts: ack };
    semantic::review(&f.store, id, &r)
}

/// The edge of an approved proposal.
fn edge(f: &Fixture, id: &str) -> Option<Row> {
    f.edges().into_iter().find(|e| e["id"] == id)
}

#[test]
fn valid_evidence_and_unapproved_exclusion() {
    let f = Fixture::new();
    let data = f.proposal("REQUIRES", false);
    assert_eq!(state(&f, &data), "VALID");
    let id = f.import(&data);
    assert!(edge(&f, &id).is_none());
}

#[test]
fn missing_incorrect_quote_and_wrong_section() {
    let f = Fixture::new();
    let good = f.proposal("REQUIRES", false);
    let mut data = good.clone();
    data["evidence"] = Value::Array(Vec::new());
    assert_eq!(state(&f, &data), "INVALID", "missing");
    for (key, value) in [
        ("quote", Value::from("Fabricated evidence")),
        ("section_id", "bad-section".into()),
        ("hash", "0".repeat(64).into()),
        ("end", 99999.into()),
    ] {
        let mut data = good.clone();
        data["evidence"][0][key] = value;
        assert_eq!(state(&f, &data), "INVALID", "{key}");
    }
}

#[test]
fn approval_requires_explicit_human_assertion() {
    let f = Fixture::new();
    let data = f.proposal("REQUIRES", false);
    let id = f.import(&data);
    assert!(is_refusal(&review(&f, &id, true, "Valid", false, false).unwrap_err()));
    review(&f, &id, true, "Reviewed exact evidence and direction", true, false).unwrap();
    let edge = edge(&f, &id).unwrap();
    assert_eq!(edge["origin"], "INFERRED");
    assert_eq!(edge["state"], "CURRENT");
    let (source, target) = (data["source"].as_str().unwrap(), data["target"].as_str().unwrap());
    assert_eq!(f.path(source, target)["found"], true);
    let impact = f.walk(target, 2, "in", true, None);
    assert!(list(&impact["nodes"]).iter().any(|n| n["id"] == source));
}

#[test]
fn reject_preserved_on_duplicate_import() {
    let f = Fixture::new();
    let data = f.proposal("REQUIRES", false);
    let id = f.import(&data);
    review(&f, &id, false, "Insufficient semantic support", false, false).unwrap();
    assert_eq!(f.import(&data), id);
    assert_eq!(f.rows(&format!("SELECT decision FROM proposals WHERE id='{id}'"))[0]["decision"], "REJECTED");
    assert!(edge(&f, &id).is_none());
    let Value::Object(keys) = data else { panic!("a proposal is an object") };
    let reordered = Value::Object(keys.into_iter().rev().collect());
    assert_eq!(f.import(&reordered), id);
}

#[test]
fn approved_relation_stales_on_change_and_keeps_history() {
    let f = Fixture::new();
    let id = f.import(&f.proposal("REQUIRES", false));
    review(&f, &id, true, "Reviewed", true, false).unwrap();
    let old = f.store.scope.read("docs/auth.md").unwrap().0;
    f.write("docs/auth.md", &format!("New preamble\n{old}"));
    // Before the update the graph must also refuse to present stale evidence.
    let edge = edge(&f, &id).unwrap();
    assert_eq!(edge["state"], "STALE");
    assert!(edge["start"].is_null());
    assert!(edge["evidence"].is_null());
    f.update();
    assert_eq!(f.rows(&format!("SELECT validation FROM proposals WHERE id='{id}'"))[0]["validation"], "STALE");
    assert!(!f.rows("SELECT * FROM reviews WHERE action='INVALIDATED'").is_empty());
}

#[test]
fn contradictory_relationship_requires_acknowledgment() {
    let f = Fixture::new();
    let first = f.import(&f.proposal("REQUIRES", false));
    review(&f, &first, true, "Reviewed", true, false).unwrap();
    let second = f.import(&f.proposal("CONFLICTS_WITH", false));
    assert!(is_refusal(&review(&f, &second, true, "Reviewed", true, false).unwrap_err()));
    let result = review(&f, &second, true, "Human resolved contextual distinction", true, true).unwrap();
    assert!(!list(&result["conflicts"]).is_empty());
}

#[test]
fn evidence_must_cover_both_endpoint_sources() {
    let f = Fixture::new();
    let mut data = f.proposal("REQUIRES", false);
    data["evidence"].as_array_mut().unwrap().truncate(1);
    assert_eq!(state(&f, &data), "INVALID");
}

#[test]
fn candidate_endpoint_and_unknown_relation_refused() {
    let f = Fixture::new();
    let mut data = f.proposal("REQUIRES", false);
    data["source"] = f.rows("SELECT id FROM nodes WHERE type='MODULE'")[0]["id"].clone();
    assert_eq!(state(&f, &data), "INVALID");
    let mut data = f.proposal("REQUIRES", false);
    data["relation"] = "MAGIC_CAUSES".into();
    assert_eq!(state(&f, &data), "INVALID");
}

#[test]
fn invalid_import_is_atomic() {
    let f = Fixture::new();
    let data = f.proposal("REQUIRES", false);
    let mut bad = data.clone();
    bad["evidence"][0]["quote"] = "incorrect".into();
    f.write(".qkb/proposals/input.json", &json(&Value::Array(vec![data, bad])));
    assert!(is_refusal(&semantic::import_proposals(&f.store, ".qkb/proposals/input.json").unwrap_err()));
    assert_eq!(f.number("SELECT count(*) FROM proposals"), 0);
}
