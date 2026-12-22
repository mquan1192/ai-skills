//! `test_f_exit_codes.py`: exit code 3 = several nodes have the name, 4 = no node has it, both with candidates; 2 stays
//! for errors.

use crate::support::{Fixture, q_json};
use qkb::core::KErr;
use qkb::engine;
use qlib::pyjson::Value;

fn labels(data: &Value) -> Vec<&str> {
    data["candidates"].as_array().unwrap().iter().map(|c| c["label"].as_str().unwrap()).collect()
}

fn no_candidates(data: &Value) -> bool {
    data["candidates"].as_array().unwrap().is_empty()
}

#[test]
fn ambiguous_label_and_file_name() {
    let f = Fixture::new();
    let mut id = String::new();
    for args in [
        &["related", "Authentication"][..],
        &["impact", "auth.md"],
        &["path", "auth.md", "src/audit.py"],
        &["path", "src/audit.py", "auth.md"],
    ] {
        let (code, data) = q_json(&f.root, args);
        assert_eq!(code, 3, "{args:?}: {data}");
        assert_eq!(data["code"], "AMBIGUOUS");
        assert_eq!(data["ok"], false);
        let candidates = data["candidates"].as_array().unwrap();
        for path in ["docs/auth.md", "docs/second/auth.md"] {
            assert!(candidates.iter().any(|c| c["path"] == path), "{data}");
        }
        assert_eq!(data["candidate_count"], candidates.len());
        id = candidates[0]["id"].as_str().unwrap().to_owned();
    }
    let (code, again) = q_json(&f.root, &["related", &id]); // a candidate ID works as it is
    assert_eq!(code, 0, "{again}");
}

#[test]
fn not_found_with_near_names() {
    let f = Fixture::new();
    for (args, near) in [
        (&["related", "UserServce"][..], Some("UserService")),
        (&["impact", "audit_log.md"], None),
        (&["read", "Constraints"], Some("Constraints")),
        (&["read", "docs/audit.md"], Some("AuditLogging")),
        (&["read", "Constraints", "--expand", "1"], Some("Constraints")),
    ] {
        let (code, data) = q_json(&f.root, args);
        assert_eq!(code, 4, "{args:?}: {data}");
        assert_eq!(data["code"], "NOT_FOUND");
        assert_eq!(data["name"], args[1]);
        assert!(near.is_none_or(|n| labels(&data).contains(&n)), "{data}");
    }
    let (code, data) = q_json(&f.root, &["related", "zzqqxxyy"]);
    assert_eq!(code, 4);
    assert!(no_candidates(&data));
}

#[test]
fn like_wildcards_are_literal() {
    let f = Fixture::new();
    assert!(no_candidates(&q_json(&f.root, &["related", "%%%%"]).1));
    assert!(no_candidates(&q_json(&f.root, &["related", "____"]).1));
}

#[test]
fn other_codes_unchanged() {
    let f = Fixture::new();
    let code = |args: &[&str]| q_json(&f.root, args).0;
    assert_eq!(code(&["related", "docs/auth.md"]), 0);
    let (found, data) = q_json(&f.root, &["search", "zzqqxxyy"]);
    assert_eq!(found, 0);
    assert_eq!(data["results"], Value::Array(vec![]));
    assert_eq!(code(&["path", "src/audit.py", "docs/legacy.md"]), 0); // both known, no path: found = false
    assert_eq!(code(&["related", "docs/auth.md", "--depth", "9"]), 2);
    let section = f.rows("SELECT id FROM sections WHERE path='docs/audit.md'")[0]["id"].as_str().unwrap().to_owned();
    f.write("docs/audit.md", "# AuditLogging\nChanged.\n");
    assert_eq!(code(&["read", &section]), 2); // STALE is an error, not "not found"
}

#[test]
fn small_budget_keeps_the_code() {
    let (code, data) = q_json(&Fixture::new().root, &["related", "Authentication", "--max-chars", "200"]);
    assert_eq!(code, 3, "{data}");
    assert_eq!(data["code"], "AMBIGUOUS");
}

#[test]
fn lookup_error_and_cheap_router_probe() {
    let f = Fixture::new();
    assert!(matches!(engine::resolve_node(&f.store, "Authentication", true), Err(KErr::Lookup(_))));
    let Err(KErr::Lookup(caught)) = engine::resolve_node(&f.store, "UserServce", false) else { panic!("found") };
    assert!(caught.candidates.is_empty());
}
