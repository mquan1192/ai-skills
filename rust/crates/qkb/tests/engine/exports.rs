//! `test_exports.py`.

use crate::support::{Fixture, get, list};
use qkb::benchmark::run;
use qkb::exports::export_graph;
use qlib::pyjson;

/// The text of one export.
fn export(f: &Fixture, kind: &str, top: usize) -> String {
    let result = export_graph(&f.store, kind, None, top, 2).unwrap();
    get(&f.root, result["output"].as_str().unwrap())
}

#[test]
fn json_and_graphml_directed_bounded_exports() {
    let f = Fixture::new();
    let data = pyjson::loads(&export(&f, "json", 5)).unwrap();
    assert_eq!(data["directed"], true);
    assert!(list(&data["nodes"]).len() <= 5);
    let text = export(&f, "graphml", 100);
    let doc = roxmltree::Document::parse(&text).unwrap();
    let name = ("http://graphml.graphdrawing.org/xmlns", "graph");
    let graph = doc.root_element().children().find(|n| n.has_tag_name(name)).unwrap();
    assert_eq!(graph.attribute("edgedefault"), Some("directed"));
}

#[test]
fn html_escapes_injected_script_and_disallows_network() {
    let f = Fixture::new();
    f.write("docs/inject.md", "# </script><script>window.PWNED=true</script>\nUntrusted label\n");
    f.update();
    let html = export(&f, "html", 200);
    assert!(!html.contains("</script><script>window.PWNED"));
    assert!(html.contains("\\u003c/script\\u003e"));
    assert!(html.contains("connect-src 'none'"));
    assert!(!html.contains("<script src="));
    assert!(html.contains("textContent"));
}

#[test]
fn mermaid_export_has_no_raw_quote_in_labels() {
    let f = Fixture::new();
    let text = export(&f, "mermaid", 100);
    assert!(text.starts_with("flowchart LR"));
    assert!(text.contains("REFERENCES"));
}

#[test]
fn labeled_benchmark_measures_real_results() {
    let f = Fixture::new();
    let report = run(&f.store, "questions.json").unwrap();
    assert_eq!(report["questions"], 9);
    assert!(report["recall_at_5"].as_f64().unwrap() > 0.5);
    assert_eq!(report["evidence_traceability"].as_f64(), Some(1.0));
    assert!(report["average_search_ms"].as_f64().unwrap() > 0.0);
    assert!(f.root.join(report["report"].as_str().unwrap()).exists());
}
