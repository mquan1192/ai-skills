//! `test_f_confidence.py`: optional five-step confidence of semantic proposals; proposals without one stay readable.

use crate::support::{Fixture, error};
use qkb::core::{json_text, now};
use qkb::semantic::{self, CONFIDENCE, Review};
use qkb::{engine, ident};
use qlib::obj;
use qlib::pyjson::{Value, f64_value};
use rusqlite::params;

fn scored(f: &Fixture, value: Value, relation: &str) -> Value {
    let mut p = f.proposal(relation, false);
    p.as_object_mut().unwrap().insert("confidence".into(), value);
    p
}

fn proposals(f: &Fixture, id: Option<&str>) -> Vec<Value> {
    semantic::show(&f.store, id).unwrap()["proposals"].as_array().unwrap().clone()
}

fn in_graph(f: &Fixture, id: &str) -> bool {
    engine::graph_edges(&f.store).unwrap().iter().any(|e| e["id"] == id)
}

fn decision<'a>(approve: bool, rationale: &'a str, human_approved: bool) -> Review<'a> {
    Review { approve, reviewer: "Reviewer", rationale, human_approved, ack_conflicts: false }
}

#[test]
fn only_the_five_steps() {
    let f = Fixture::new();
    let mut steps: Vec<f64> = CONFIDENCE.iter().map(|c| c.0).collect();
    steps.sort_by(f64::total_cmp);
    assert_eq!(steps, [0.55, 0.65, 0.75, 0.85, 0.95]);
    for value in steps {
        let result = semantic::validate(&f.store, &scored(&f, f64_value(value), "REQUIRES")).unwrap();
        assert_eq!(result["state"], "VALID", "{value}");
    }
    for value in [
        f64_value(0.9),
        1.into(),
        f64_value(1.0),
        0.into(),
        true.into(),
        Value::Null,
        "0.95".into(),
        vec![0.95].into(),
        obj! {},
        f64_value(-0.95),
    ] {
        let result = semantic::validate(&f.store, &scored(&f, value.clone(), "REQUIRES")).unwrap();
        assert_eq!(result["state"], "INVALID", "{value}");
        assert!(result["errors"][0].as_str().unwrap().contains("confidence"), "{result}");
    }
    let mut other = f.proposal("REQUIRES", false);
    other.as_object_mut().unwrap().insert("other".into(), 1.into());
    assert_eq!(semantic::validate(&f.store, &other).unwrap()["state"], "INVALID");
}

#[test]
fn old_proposal_without_score_is_read_and_approved() {
    let f = Fixture::new();
    let data = f.proposal("REQUIRES", false);
    let id = ident!("proposal", data.clone()); // the row exactly as 3.0.1 wrote it
    let none = None::<String>;
    let values = params![id, json_text(&data), "PENDING", "VALID", none, none, now(), now()];
    f.store.run("INSERT INTO proposals VALUES (?,?,?,?,?,?,?,?)", values).unwrap();
    let shown = &proposals(&f, Some(&id))[0];
    assert_eq!(shown.get("confidence"), Some(&Value::Null));
    assert_eq!(shown.get("confidence_label"), Some(&Value::Null));
    assert_eq!(shown["current_validation"]["state"], "VALID");
    assert_eq!(semantic::refresh(&f.store).unwrap(), 0);
    semantic::review(&f.store, &id, &decision(true, "Reviewed", true)).unwrap();
    assert!(in_graph(&f, &id));
    assert_eq!(f.import(&data), id); // same ID as before 3.1.0
}

#[test]
fn list_order_highest_first_unscored_last() {
    let f = Fixture::new();
    f.import(&f.proposal("USES", false));
    f.import(&scored(&f, f64_value(0.55), "REQUIRES"));
    f.import(&scored(&f, f64_value(0.95), "IMPLEMENTS"));
    let rows = proposals(&f, None);
    let shown: Vec<(Option<f64>, Option<&str>)> =
        rows.iter().map(|r| (r["confidence"].as_f64(), r["confidence_label"].as_str())).collect();
    assert_eq!(shown, [(Some(0.95), Some("stated")), (Some(0.55), Some("weak")), (None, None)]);
}

#[test]
fn score_never_approves_and_never_reopens_a_rejection() {
    let f = Fixture::new();
    let id = f.import(&scored(&f, f64_value(0.95), "REQUIRES"));
    assert!(!in_graph(&f, &id));
    error(semantic::review(&f.store, &id, &decision(true, "Valid", false)));
    semantic::review(&f.store, &id, &decision(false, "Not supported", false)).unwrap();
    assert_eq!(f.import(&scored(&f, f64_value(0.85), "REQUIRES")), id);
    let rows = proposals(&f, None);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["decision"], "REJECTED");
    assert_eq!(rows[0]["confidence"], 0.95);
    let again = semantic::import_proposals(&f.store, ".qkb/proposals/input.json").unwrap();
    assert_eq!(again["existing"], Value::from(vec![id]));
}
