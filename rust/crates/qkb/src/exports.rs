//! Port of plugins/q-kb/engine/scripts/exports.py @f0a2f4d4159b.
//!
//! Bounded local exports and an offline graph browser in one HTML file.

use crate::core::{Res, Row, Store, line_no, now, owned, relative, s, safe_path};
use crate::engine::{self, Walk};
use qlib::pyjson::{self, Opts, Value};
use qlib::text::slice;
use qlib::{config, fs, i18n, kbcfg, obj, xml};
use rusqlite::params;
use std::collections::HashSet;
use std::path::Path;

/// `{{key}}` = a text of the page's language, `__TEXTS__` = all of them, `__DATA__` = the graph.
const VIEWER: &str = include_str!("data/viewer.html");
const THEME: &str = include_str!("data/page/theme.html");
const BASE: &str = include_str!("data/page/base.css");
const SWITCH: &str = include_str!("data/page/switch.html");
const TEXTS: [(&str, &str); 3] = [
    ("vi", include_str!("data/viewer/vi.json")),
    ("en", include_str!("data/viewer/en.json")),
    ("ja", include_str!("data/viewer/ja.json")),
];

/// `path.as_uri()` of an absolute path.
fn file_uri(path: &Path) -> String {
    let path = fs::as_posix(path);
    let (lead, rest) = match path.split_at_checked(2) {
        Some((drive, rest)) if drive.ends_with(':') => (format!("file:///{drive}"), rest),
        _ if path.starts_with("//") => ("file:".to_owned(), path.as_str()),
        _ => ("file://".to_owned(), path.as_str()),
    };
    let quoted = rest.bytes().map(|b| match b {
        b if b.is_ascii_alphanumeric() || b"/_.-~".contains(&b) => char::from(b).to_string(),
        b => format!("%{b:02X}"),
    });
    lead + &quoted.collect::<String>()
}

fn mermaid(nodes: &[Row], edges: &[Row]) -> String {
    let mut out = "flowchart LR\n".to_owned();
    for n in nodes {
        // Metacharacters are encoded, so that a label can hold no Mermaid directive.
        let safe = |c: char| c.is_alphanumeric() || " ./_-".contains(c);
        let code = |c: char| if safe(c) { c.to_string() } else { format!("#{};", u32::from(c)) };
        let label: String = slice(s(n, "label"), 0, Some(100)).chars().map(code).collect();
        out.push_str(&format!("  n{}[\"{label}\"]\n", s(n, "id")));
    }
    for e in edges {
        let what = format!("{} / {} / {}", s(e, "relation"), s(e, "origin"), s(e, "state"));
        out.push_str(&format!("  n{} -->|{what}| n{}\n", s(e, "source"), s(e, "target")));
    }
    out
}

fn graphml(nodes: &[Row], edges: &[Row]) -> String {
    let data = |item: &Row, keys: &[&str]| -> String {
        let one = |key: &&str| match s(item, key) {
            "" => format!("<data key=\"{key}\" />"),
            text => format!("<data key=\"{key}\">{}</data>", xml::esc(text)),
        };
        keys.iter().map(one).collect()
    };
    let id = |item: &Row, key: &str| xml::esc_attr(s(item, key));
    let mut out = "<?xml version='1.0' encoding='utf-8'?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">".to_owned();
    let keys = [("label", "node"), ("type", "node"), ("relation", "edge"), ("origin", "edge"), ("state", "edge"), ("path", "all")];
    for (key, scope) in keys {
        out.push_str(&format!("<key id=\"{key}\" for=\"{scope}\" attr.name=\"{key}\" attr.type=\"string\" />"));
    }
    out.push_str("<graph id=\"QKB\" edgedefault=\"directed\"");
    if nodes.is_empty() && edges.is_empty() {
        return out + " /></graphml>";
    }
    out.push('>');
    for n in nodes {
        out.push_str(&format!("<node id=\"{}\">{}</node>", id(n, "id"), data(n, &["label", "type", "path"])));
    }
    for e in edges {
        let (from, to) = (id(e, "source"), id(e, "target"));
        let data = data(e, &["relation", "origin", "state", "path"]);
        out.push_str(&format!("<edge id=\"{}\" source=\"{from}\" target=\"{to}\">{data}</edge>", id(e, "id")));
    }
    out + "</graph></graphml>"
}

/// JSON for a `<script type="application/json">`: no character that could end the element or start a tag.
fn embedded(data: &Value) -> String {
    let mut out = pyjson::dumps(data, Opts::utf8());
    for c in ['<', '>', '&', '\u{2028}', '\u{2029}'] {
        out = out.replace(c, &format!("\\u{:04x}", u32::from(c)));
    }
    out
}

/// The language of the page: `language` of the project, else the main language of the KB content, else Vietnamese.
fn page_language(store: &Store) -> String {
    let common = || config::load(&store.root, None, &Row::new(), &[], config::COMMON_FILE).values;
    let cfg = kbcfg::load(&store.root).unwrap_or_else(common);
    let known = |v: Option<&Value>| v.and_then(Value::as_str).filter(|l| !matches!(*l, "auto" | "mixed")).map(str::to_owned);
    let content = store.cfg.get("languages").and_then(|l| l.get("kb_content"));
    config::resolve_language(known(cfg.get("language")).or_else(|| known(content)).as_deref(), None)
}

/// An offline page: a template with the texts of the project's language and its data. `__THEME__`, `__BASE__` and
/// `__SWITCH__` are the parts that every page has.
pub fn page(store: &Store, template: &str, tables: &[(&str, &str)], data: &Value) -> Res<String> {
    let order = i18n::order(&page_language(store));
    let table = order.iter().find_map(|code| tables.iter().find(|(c, _)| c == code));
    let (lang, texts) = table.copied().unwrap_or(("vi", "{}"));
    let texts = pyjson::loads(texts)?;
    let mut html = template.replace("{{lang}}", lang);
    for (mark, part) in [("__THEME__", THEME), ("__BASE__", BASE), ("__SWITCH__", SWITCH)] {
        html = html.replace(mark, part.trim_end());
    }
    for (key, text) in texts.as_object().into_iter().flatten() {
        html = html.replace(&format!("{{{{{key}}}}}"), &xml::esc_attr(text.as_str().unwrap_or("")));
    }
    // The data comes last: a mark inside it is not looked at again.
    Ok(html.replace("__TEXTS__", &embedded(&texts)).replace("__DATA__", &embedded(data)))
}

fn take_rows(data: &mut Row, key: &str) -> Vec<Row> {
    let rows = data.get_mut(key).map(Value::take);
    let rows = rows.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    rows.into_iter().filter_map(|v| v.as_object().cloned()).collect()
}

/// `kind`: json, graphml, mermaid or html.
pub fn export_graph(store: &Store, kind: &str, node: Option<&str>, top: usize, depth: usize) -> Res<Value> {
    let mut data = if let Some(node) = node.filter(|n| !n.is_empty()) {
        engine::traverse(store, node, &Walk { depth, direction: "both", impact: false, top, project: None })?
    } else {
        let nodes = store.rows("SELECT * FROM nodes ORDER BY path,type,label LIMIT ?", params![line_no(top)])?;
        let selected: HashSet<String> = nodes.iter().map(|n| owned(n, "id")).collect();
        let mut edges = engine::graph_edges(store)?;
        edges.retain(|e| selected.contains(s(e, "source")) && selected.contains(s(e, "target")));
        edges.truncate(top * 3);
        let mut data = Row::new();
        data.insert("nodes".into(), Value::from(nodes.iter().map(|n| engine::present_node(store, n)).collect::<Vec<_>>()));
        data.insert("edges".into(), Value::from(edges));
        data
    };
    let (mut nodes, edges) = (take_rows(&mut data, "nodes"), take_rows(&mut data, "edges"));
    for n in &mut nodes {
        if s(n, "source_status") == "CURRENT" {
            let uri = file_uri(&safe_path(&store.root, s(n, "path"))?);
            n.insert("source_uri".into(), Value::from(uri));
        }
    }
    let counts = (nodes.len(), edges.len());
    let (suffix, content) = match kind {
        "mermaid" => ("mmd", mermaid(&nodes, &edges)),
        "graphml" => ("graphml", graphml(&nodes, &edges)),
        _ => {
            data.insert("nodes".into(), Value::from(nodes));
            data.insert("edges".into(), Value::from(edges));
            data.insert("directed".into(), Value::Bool(true));
            data.insert("at".into(), Value::from(now()));
            data.insert("bounded".into(), Value::Bool(true));
            let data = Value::Object(data);
            if kind == "json" {
                ("json", pyjson::dumps(&data, Opts::utf8().indent(2)))
            } else {
                ("html", page(store, VIEWER, &TEXTS, &data)?)
            }
        }
    };
    let out = safe_path(&store.root, &format!(".qkb/exports/graph.{suffix}"))?;
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder)?;
    }
    fs::write_text_native(&out, &content)?; // Python wrote this file in text mode
    let note = "Sensitive derived data; bounded snapshot, not a full-graph completeness claim";
    Ok(obj! {"output" => relative(&out, &store.root), "nodes" => counts.0, "edges" => counts.1, "note" => note})
}
