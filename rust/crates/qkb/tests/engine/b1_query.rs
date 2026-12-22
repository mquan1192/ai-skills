//! `test_b1_query.py`: query routing.

use crate::support::{Fixture, q_json, results};
use qkb::core::{Row, defaults};
use qkb::engine::Search;
use qkb::router;
use qlib::obj;

fn route(f: &Fixture, question: &str) -> Row {
    router::query(&f.store, question, Search { top: 5, project: None, semantic: None }, 2).unwrap()
}

#[test]
fn every_route_has_a_reason() {
    let f = Fixture::new();
    for (question, expected) in [
        ("src/users.py", "exact"),
        ("UserService.delete_user", "exact"),
        ("REQ-USER-01", "exact"),
        ("audit_events", "exact"),
        ("what depends on src/users.py", "related"),
        ("src/audit.py phụ thuộc gì", "related"),
        ("impact of changing src/audit.py", "impact"),
        ("nếu sửa src/audit.py thì ảnh hưởng gì", "impact"),
        ("src/users.py -> src/audit.py", "path"),
        ("path from src/users.py to src/audit.py", "path"),
        ("how does the audit workflow work", "explore"),
        ("xóa người dùng hoạt động thế nào", "explore"),
        ("監査ログの仕組み", "explore"),
        ("audit history deletion", "text"),
    ] {
        let result = route(&f, question);
        assert_eq!(result["route"], expected, "{question}: {}", result["reason"]);
        assert!(!result["reason"].as_str().unwrap().is_empty());
    }
}

#[test]
fn route_results_match_the_commands() {
    let f = Fixture::new();
    let path = route(&f, "src/users.py -> src/audit.py");
    assert_eq!(path["found"], true);
    assert_eq!(path["arguments"], obj! {"source" => "src/users.py", "target" => "src/audit.py"});
    let impact = route(&f, "impact of changing src/audit.py");
    assert!(impact["nodes"].as_array().unwrap().iter().any(|n| n["path"] == "src/users.py"));
    let explore = route(&f, "how does the audit workflow work");
    assert!(explore.contains_key("nodes"));
    assert!(!results(&explore).is_empty());
}

#[test]
fn keyword_without_known_node_falls_back() {
    let result = route(&Fixture::new(), "what depends on NoSuchThing");
    assert_eq!(result["route"], "text");
    assert!(result.contains_key("results"));
}

#[test]
fn routes_come_from_configuration() {
    let mut f = Fixture::new();
    let mut routes = defaults()["query_routes"].clone();
    routes["impact"] = obj! {"en" => vec!["blast radius"]};
    f.store.cfg.insert("query_routes".into(), routes);
    assert_eq!(route(&f, "blast radius src/audit.py")["route"], "impact");
    // The default impact keyword is no longer configured, so the same question is not routed to impact.
    assert_ne!(route(&f, "impact of changing src/audit.py")["route"], "impact");
}

#[test]
fn cli_query_and_old_commands() {
    let f = Fixture::new();
    let (code, data) = q_json(&f.root, &["query", "how does the audit workflow work", "--top", "3"]);
    assert_eq!(code, 0, "{data}");
    assert_eq!(data["route"], "explore");
    assert!(data["results"].as_array().unwrap().len() <= 3);
    let (code, data) = q_json(&f.root, &["query", "Audit workflow", "--project", "nope"]);
    assert_eq!(code, 0, "{data}");
    assert!(data["results"].as_array().unwrap().is_empty());
    assert_eq!(q_json(&f.root, &["query", " "]).0, 2);
}
