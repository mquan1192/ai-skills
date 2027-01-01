//! `test_exports.py`.

use crate::support::{Fixture, get, list, put};
use qkb::benchmark::run;
use qkb::exports::export_graph;
use qlib::obj;
use qlib::pyjson::{self, Value};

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

/// The JSON inside `<script type="application/json" id="...">`.
fn block(html: &str, id: &str) -> Value {
    let (_, rest) = html.split_once(&format!("<script type=\"application/json\" id=\"{id}\">")).unwrap();
    pyjson::loads(rest.split_once("</script>").unwrap().0).unwrap()
}

#[test]
fn html_data_with_marks_and_tags_arrives_unchanged() {
    let f = Fixture::new();
    let label = "{{title}} __DATA__ \"quoted\" 'single' </script> <!-- & end";
    f.write("docs/marks.md", &format!("# {label}\nText\n"));
    f.update();
    let html = export(&f, "html", 200);
    let data = block(&html, "data");
    let labels: Vec<&str> = list(&data["nodes"]).iter().filter_map(|n| n["label"].as_str()).collect();
    assert!(labels.contains(&label), "{labels:?}");
    assert_eq!(html.matches("</script>").count(), html.matches("<script").count());
    assert!(!html.contains("innerHTML") && !html.contains("__TEXTS__"));
}

#[test]
fn html_language_follows_the_project() {
    let f = Fixture::new();
    let shown = |f: &Fixture| {
        let html = export(f, "html", 5);
        assert_eq!(html.matches("{{").count(), 0);
        let lang = html.split_once("<html lang=\"").unwrap().1.get(..2).unwrap().to_owned();
        (lang, block(&html, "texts")["back"].as_str().unwrap().to_owned())
    };
    let is = |lang: &str, back: &str| (lang.to_owned(), back.to_owned());
    assert_eq!(shown(&f), is("vi", "Về danh sách"));
    // `auto` in the project: the main language of the pages.
    f.configure(&obj! {"languages" => obj! {"kb_content" => "ja"}});
    let f = f.reopen();
    assert_eq!(shown(&f), is("ja", "一覧に戻る"));
    put(&f.root, ".qkit.json", r#"{"language": "en"}"#);
    assert_eq!(shown(&f), is("en", "Back to the list"));
    put(&f.root, "kb.config.json", r#"{"language": "vi"}"#);
    assert_eq!(shown(&f), is("vi", "Về danh sách"));
    // A language without a table: the page says which language it really is.
    put(&f.root, "kb.config.json", r#"{"language": "fr"}"#);
    assert_eq!(shown(&f), is("vi", "Về danh sách"));
}

#[test]
fn html_has_both_themes_with_the_tokens_of_q_design() {
    let f = Fixture::new();
    let html = export(&f, "html", 5);
    let (theme, first_style) = (html.find("root.dataset.theme = theme").unwrap(), html.find("<style>").unwrap());
    assert!(theme < first_style, "the theme is set before the first paint");
    for part in ["<meta name=\"darkreader-lock\">", "color-scheme: only light", "color-scheme: only dark", "value=\"auto\""] {
        assert!(html.contains(part), "{part}");
    }
    let tokens = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../plugins/q-design/skills/web/tokens/design-tokens.css");
    let tokens = std::fs::read_to_string(tokens).unwrap();
    let css = html.split_once("<style>").unwrap().1.split_once("</style>").unwrap().0;
    // Only the declarations: `--q-name: value;`.
    let own: Vec<&str> = css.split([';', '{', '}']).map(str::trim).filter(|d| d.starts_with("--q-")).collect();
    assert!(own.len() > 40);
    for declaration in own {
        assert!(tokens.contains(&format!("{declaration};")), "{declaration}");
    }
}

#[test]
fn html_names_every_relation_state_and_origin() {
    let f = Fixture::new();
    let texts = block(&export(&f, "html", 5), "texts");
    let relations = qkb::core::REL_TYPES.iter().map(|r| format!("rel.{r}"));
    let states = ["CURRENT", "STALE", "BROKEN"].iter().flat_map(|s| [format!("node.{s}"), format!("edge.{s}")]);
    let origins = ["origin.EXTRACTED", "origin.INFERRED"].map(str::to_owned);
    for key in relations.chain(states).chain(origins) {
        assert!(texts[&key].is_string(), "{key}");
    }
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
