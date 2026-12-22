//! `test_graph.py`.

use crate::support::{Fixture, list};
use qkb::core::KErr;
use qkb::engine;

#[test]
fn reference_direction_and_exact_anchor() {
    let f = Fixture::new();
    let sql = "SELECT e.* FROM edges e JOIN nodes n ON n.id=e.target WHERE e.path='docs/auth.md' \
               AND e.relation='REFERENCES' AND e.state='CURRENT' AND n.label='Events'";
    let row = &f.rows(sql)[0];
    let label = |end: &str| {
        let sql = format!("SELECT * FROM nodes WHERE id='{}'", row[end].as_str().unwrap());
        f.rows(&sql)[0]["label"].clone()
    };
    assert_eq!(label("source"), "Audit workflow");
    assert_eq!(label("target"), "Events");
    assert_eq!(row["origin"], "EXTRACTED");
}

#[test]
fn directed_path_and_reverse_option() {
    let f = Fixture::new();
    let id = |label: &str| {
        let row = &f.rows(&format!("SELECT * FROM nodes WHERE label='{label}'"))[0];
        row["id"].as_str().unwrap().to_owned()
    };
    let (a, b) = (id("Audit workflow"), id("Events"));
    assert_eq!(f.path(&a, &b)["found"], true);
    assert_eq!(f.path(&b, &a)["found"], false);
    let reverse = engine::find_path(&f.store, &b, &a, 2, "both").unwrap();
    assert_eq!(reverse["steps"][0]["traversed_reverse"], true);
}

#[test]
fn ast_import_and_incoming_impact() {
    let f = Fixture::new();
    let result = f.path("src/users.py", "src/audit.py");
    assert_eq!(result["found"], true);
    assert_eq!(result["steps"][0]["relation"], "IMPORTS");
    let impact = f.walk("src/audit.py", 2, "in", true, None);
    assert!(list(&impact["nodes"]).iter().any(|n| n["path"] == "src/users.py"));
    assert_eq!(f.edges().iter().filter(|e| e["relation"] == "IMPORTS").count(), 1);
}

#[test]
fn unresolved_external_import_not_fabricated_as_project_file() {
    let f = Fixture::new();
    f.write("src/external.py", "import json\nimport missing_local\n");
    f.update();
    assert!(f.rows("SELECT * FROM edges WHERE path='src/external.py' AND relation='IMPORTS'").is_empty());
    let status = engine::status(&f.store, false).unwrap();
    assert!(status["unresolved_import_sites"].as_i64().unwrap() >= 2);
    f.write("src/missing_local.py", "def available():\n    pass\n");
    f.update();
    assert_eq!(f.path("src/external.py", "src/missing_local.py")["found"], true);
}

#[test]
fn repo_relative_backtick_code_reference() {
    let f = Fixture::new();
    let edges = f.rows("SELECT * FROM edges WHERE path='docs/auth.md' AND relation='REFERENCES'");
    let target = &f.rows("SELECT id FROM nodes WHERE path='src/users.py' AND type='CODE_FILE'")[0]["id"];
    assert!(edges.iter().any(|e| &e["target"] == target));
}

#[test]
fn relative_link_with_spaces_and_unicode() {
    let f = Fixture::new();
    f.write("docs/日本 語.md", "# 認証\nDetails\n");
    f.write("docs/link.md", "# Link\n[local](<日本 語.md>)\n");
    f.update();
    assert_eq!(f.path("docs/link.md", "docs/日本 語.md")["found"], true);
}

#[test]
fn non_python_has_no_fabricated_calls() {
    let f = Fixture::new();
    assert!(f.rows("SELECT * FROM edges WHERE path='src/client.ts' AND relation='CALLS'").is_empty());
    assert_eq!(f.rows("SELECT * FROM nodes WHERE path='src/client.ts'")[0]["type"], "CODE_FILE");
}

#[test]
fn reference_is_not_dependency_impact() {
    let f = Fixture::new();
    assert!(list(&f.walk("docs/audit.md", 2, "in", true, None)["edges"]).is_empty());
}

#[test]
fn supersedes_direction() {
    let f = Fixture::new();
    let path = f.path("docs/decision.md", "docs/legacy.md");
    assert_eq!(path["found"], true);
    assert_eq!(path["steps"][0]["relation"], "SUPERSEDES");
}

#[test]
fn broken_link_report_and_recovery() {
    let f = Fixture::new();
    f.write("docs/broken.md", "# Broken\n[bad](missing.md)\n");
    f.update();
    assert_eq!(engine::verify(&f.store, false, 30).unwrap()["ok"], false);
    let edges = f.edges();
    let edge = edges.iter().find(|e| e["path"] == "docs/broken.md" && e["relation"] == "REFERENCES").unwrap();
    assert_eq!(edge["state"], "BROKEN");
    assert!(edge["start"].is_null());
    f.write("docs/missing.md", "# Found\nHere\n");
    f.update();
    assert_eq!(f.path("docs/broken.md", "docs/missing.md")["found"], true);
}

#[test]
fn ambiguous_labels_require_id() {
    let f = Fixture::new();
    let e = engine::resolve_node(&f.store, "Authentication", true).unwrap_err();
    assert!(matches!(e, KErr::Lookup(l) if l.kind == "AMBIGUOUS"));
}

#[test]
fn stale_target_edge_not_traversed() {
    let f = Fixture::new();
    f.write("docs/audit.md", "# Different\nChanged\n");
    assert_eq!(f.path("Audit workflow", "Events")["found"], false);
}
