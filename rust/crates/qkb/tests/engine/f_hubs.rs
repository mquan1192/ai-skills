//! `test_f_hubs.py`: hub pages and orphan pages, README / INDEX and glossary rules, `--project`, read only.

use crate::support::{Fixture, q_json, strings};
use qkb::reports::hub_report;
use qlib::obj;
use qlib::pyjson::Value;

const PAGES: [(&str, &str); 9] = [
    ("kb/p/INDEX.md", "# Index\n\n- [core](core.md)\n- [listed](listed.md)\n- [glossary](glossary.md)\n"),
    ("kb/p/core.md", "# Core\n\nSee [a](a.md) and itself [core](core.md).\n"),
    ("kb/p/a.md", "# A\n\n[core](core.md) twice [core](core.md#core), [glossary](glossary.md)\n"),
    ("kb/p/b.md", "# B\n\n[core](core.md), [glossary](glossary.md), [other](../q/other.md)\n"),
    ("kb/p/listed.md", "# Listed\n\nOnly the INDEX links here.\n"),
    ("kb/p/glossary.md", "# Glossary\n\nterms\n"),
    ("kb/q/other.md", "# Other\n\nLinked from project p only.\n"),
    ("kb/q/alone.md", "# Alone\n"),
    ("kb/q/README.md", "# Q\n"),
];

fn pages() -> Fixture {
    let none = Vec::<Value>::new();
    Fixture::files(
        &PAGES,
        &obj! {"knowledge_paths" => vec!["kb"], "source_paths" => none, "project_roots" => vec!["kb"]},
    )
}

fn report(f: &Fixture) -> Value {
    hub_report(&f.store, 30, None).unwrap()
}

fn hub_paths(report: &Value) -> Vec<&str> {
    report["hubs"].as_array().unwrap().iter().map(|h| h["path"].as_str().unwrap()).collect()
}

#[test]
fn hubs_count_distinct_pages_without_listing_pages() {
    let result = report(&pages());
    // a, b; not INDEX, not itself
    assert_eq!(result["hubs"][0], obj! {"path" => "kb/p/core.md", "inbound" => 2, "outbound" => 1});
    let hubs = hub_paths(&result);
    assert!(!hubs.contains(&"kb/p/glossary.md"));
    assert!(!hubs.contains(&"kb/p/INDEX.md"));
    assert!(!hubs.contains(&"kb/p/listed.md")); // linked from INDEX only
}

#[test]
fn orphans() {
    let result = report(&pages());
    assert_eq!(strings(&result["orphans"]), ["kb/p/b.md", "kb/q/alone.md"]);
    assert_eq!(result["orphan_count"], 2);
}

#[test]
fn project_limits_the_report_not_the_links() {
    let result = hub_report(&pages().store, 30, Some("q")).unwrap();
    assert_eq!(result["project"], "q");
    assert_eq!(result["pages"], 3);
    assert_eq!(strings(&result["orphans"]), ["kb/q/alone.md"]); // other.md is linked from project p
    assert_eq!(hub_paths(&result), ["kb/q/other.md"]);
}

#[test]
fn top_cuts_lists_not_counts() {
    let result = hub_report(&pages().store, 1, None).unwrap();
    assert_eq!(hub_paths(&result).len(), 1);
    assert_eq!(strings(&result["orphans"]).len(), 1);
    assert_eq!(result["orphan_count"], 2);
    assert!(result["hub_count"].as_u64().unwrap() > 1);
}

#[test]
fn cli() {
    let (code, data) = q_json(&pages().root, &["hubs", "--project", "p"]);
    assert_eq!(code, 0, "{data}");
    assert_eq!(strings(&data["orphans"]), ["kb/p/b.md"]);
}
