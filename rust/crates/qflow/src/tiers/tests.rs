//! tests/test_tiers.py: the 20 sample tasks, rule order, bad input named by field, the model table, the command line.

use super::*;
use crate::testkit::{Temp, json, run_in, wf};
use qlib::obj;

const CASES: &str = include_str!("cases.json");
const TABLE: &str = include_str!("../data/agents/models.json");

fn go(inputs: Value, label: Value, cfg: Value) -> Pick {
    pick(Some(&inputs), Some(&label), Some(&cfg)).unwrap()
}

#[test]
fn all_20_sample_tasks_are_right() {
    let cases = json(CASES)["cases"].as_array().unwrap().clone();
    assert_eq!(cases.len(), 20);
    let mut rules: Vec<i64> = cases.iter().map(|c| c["expect"]["rule"].as_i64().unwrap()).collect();
    rules.sort_unstable();
    rules.dedup();
    assert_eq!(rules, [1, 2, 3, 4, 5, 6], "every rule covered");
    for c in &cases {
        let (p, want) = (go(c["tier_inputs"].clone(), c["label"].clone(), c["cfg"].clone()), &c["expect"]);
        assert_eq!((p.tier.into(), p.effort.into()), (want["tier"].clone(), want["effort"].clone()), "{}", c["id"]);
        assert!(p.reason.starts_with(&format!("rule {}:", want["rule"])), "{}: {}", c["id"], p.reason);
    }
}

#[test]
fn the_first_matching_rule_wins() {
    let p = go(obj! {"failed_rounds" => 2, "design_open" => true, "reversible" => false}, Value::Null, Value::Null);
    assert_eq!((p.tier, p.effort), ("fable", "high"));
    let p = go(obj! {"design_open" => true, "reversible" => false}, Value::Null, Value::Null);
    assert!(p.reason.starts_with("rule 2:"));
    let p = go(obj! {"reversible" => false, "spec_complete" => true, "auto_check" => true}, "scan".into(), Value::Null);
    assert_eq!((p.tier, p.effort), ("opus", "high"));
}

#[test]
fn fable_comes_from_failed_rounds_only() {
    let mut seen: Vec<&str> = Vec::new();
    for n in 0..32u32 {
        let on = |bit: u32| n & (1 << bit) != 0;
        let inputs = obj! {"spec_complete" => on(0), "auto_check" => on(1), "reversible" => on(2),
        "design_open" => on(3), "failed_rounds" => u32::from(on(4))};
        for label in [Value::Null, "scan".into(), "build".into()] {
            seen.push(go(inputs.clone(), label, Value::Null).tier);
        }
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, ["haiku", "opus", "sonnet"]);
}

#[test]
fn a_missing_reversible_is_not_rule_3() {
    let both = obj! {"spec_complete" => true, "auto_check" => true};
    assert_eq!(go(both.clone(), Value::Null, Value::Null).tier, "sonnet");
    let mut null = both;
    null["reversible"] = Value::Null;
    assert_eq!(go(null, Value::Null, Value::Null).tier, "sonnet");
}

#[test]
fn default_tier_from_the_config() {
    let of = |cfg: Value| go(obj! {}, Value::Null, cfg).tier;
    assert_eq!(of(json(r#"{"tiers": {"default": "Sonnet"}}"#)), "sonnet");
    assert_eq!(of(json(r#"{"tiers": "SAMPLE"}"#)), "opus");
    assert_eq!(pick(None, None, None).unwrap().tier, "opus");
}

#[test]
fn bad_input_names_the_field() {
    let cases = [
        (r#"{"spec_complete": "yes"}"#, "null", "spec_complete must be true or false, got 'yes'"),
        (r#"{"failed_rounds": -1}"#, "null", "failed_rounds must be a whole number 0 or more, got -1"),
        (r#"{"failed_rounds": 1.5}"#, "null", "failed_rounds"),
        (r#"{"failed_rounds": true}"#, "null", "failed_rounds"),
        (r#"{"SAMPLE_field": 1}"#, "null", "SAMPLE_field is not a field"),
        ("[]", "null", "tier_inputs must be an object, got list"),
        ("{}", "7", "label must be text, got 7"),
    ];
    for (inputs, label, want) in cases {
        let e = pick(Some(&json(inputs)), Some(&json(label)), None).unwrap_err();
        assert!(e.contains(want), "{e}");
    }
}

#[test]
fn only_a_full_check_has_a_tier() {
    assert_eq!(check_tier("full"), Some(("opus", "high")));
    assert_eq!((check_tier("light"), check_tier("none")), (None, None));
}

#[test]
fn shipped_table_resolves_every_sample_task() {
    let table = check_table(&json(TABLE)).unwrap();
    assert_eq!(table.models.iter().map(|m| m.alias).collect::<Vec<_>>(), TIERS);
    assert!(table.models.iter().all(|m| m.id.starts_with("claude-")));
    assert!(!TABLE.contains('\r'));
    for c in json(CASES)["cases"].as_array().unwrap() {
        let p = go(c["tier_inputs"].clone(), c["label"].clone(), c["cfg"].clone());
        let (model, effort) = resolve(p.tier, p.effort, &table).unwrap();
        let row = table.row(p.tier).unwrap();
        assert!(model == row.id && row.efforts.contains(&effort));
        assert_eq!(table.alias_of(&model), p.tier);
    }
}

#[test]
fn resolve_lowers_the_effort() {
    let table = check_table(&json(
        r#"{"checked_at": "2026-12-01", "models": [
            {"alias": "fable", "id": "SAMPLE-f", "efforts": ["high", "max"]},
            {"alias": "opus", "id": "SAMPLE-o", "efforts": ["low", "medium", "high"]},
            {"alias": "sonnet", "id": "SAMPLE-s", "efforts": ["medium"]},
            {"alias": "haiku", "id": "SAMPLE-h", "efforts": ["low"]}]}"#,
    ))
    .unwrap();
    let of = |tier, effort| resolve(tier, effort, &table).unwrap();
    assert_eq!(of("opus", "max"), ("SAMPLE-o".into(), "high"));
    assert_eq!(of("sonnet", "low"), ("SAMPLE-s".into(), "medium"), "none lower: the lowest listed");
    assert_eq!(of("fable", "xhigh"), ("SAMPLE-f".into(), "high"));
    assert!(resolve("opus", "SAMPLE", &table).is_err());
}

#[test]
fn bad_tables_are_refused() {
    let bad = |change: fn(&mut Value)| {
        let mut t = json(TABLE);
        change(&mut t);
        check_table(&t).unwrap_err()
    };
    let has = |e: String, word: &str| assert!(e.contains(word), "{e}");
    has(bad(|t| t["checked_at"] = "last week".into()), "checked_at");
    has(bad(|t| t["models"] = Value::Array(vec![])), "models");
    has(
        bad(|t| {
            let first = t["models"][0].clone();
            t["models"].as_array_mut().unwrap().push(first);
        }),
        "alias fable is listed twice",
    );
    has(bad(|t| t["models"].as_array_mut().unwrap().truncate(3)), "no row for haiku");
    has(bad(|t| t["models"][0]["efforts"] = vec!["SAMPLE"].into()), "efforts");
    has(bad(|t| t["models"][0]["id"] = "".into()), "id must be a model ID");
    has(check_table(&json("[]")).unwrap_err(), "must be a JSON object");
}

#[test]
fn a_task_file_gives_one_line() {
    let top = Temp::new("tiers");
    let (task, table) = (top.0.join("TASK.json"), top.0.join("models.json"));
    wf(&table, TABLE);
    let run = |t: &str| {
        wf(&task, t);
        run_in(&["task", "tier", "--task", &task.to_string_lossy(), "--table", &table.to_string_lossy()], None)
    };
    let r = run(r#"{"id": "T", "label": "scan", "tier_inputs": {"spec_complete": true, "auto_check": true}}"#);
    r.ok().has("tier haiku - effort low - model claude-haiku-");
    let r = run(r#"{"tier_inputs": {"failed_rounds": "two"}}"#);
    assert_eq!(r.exit, 1);
    r.has("tier: REFUSED - tier_inputs.failed_rounds");
}
