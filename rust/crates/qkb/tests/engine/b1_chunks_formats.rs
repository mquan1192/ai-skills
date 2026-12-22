//! `test_b1_chunks_formats.py`: structure chunking, context and text formats.

use crate::support::{Fixture, cfg, files, json, list, put, q, q_json, results};
use qkb::chunking::{Chunk, split_span};
use qkb::context;
use qkb::core::{Row, Section, markdown_sections};
use qkb::textformats::text_sections;
use qlib::obj;
use qlib::pyjson::Value;
use qlib::text::splitlines;
use std::collections::BTreeSet;

const HEADER: &str = "| Code | Meaning |\n|---|---|\n";

fn table(rows: usize) -> Vec<String> {
    let head = ["| Code | Meaning |\n".to_owned(), "|---|---|\n".to_owned()];
    head.into_iter().chain((0..rows).map(|i| format!("| C{i:02} | value {i} |\n"))).collect()
}

fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

/// Every line once, in order.
fn covers(chunks: &[Chunk], start: usize, end: usize) {
    let lines: Vec<usize> = chunks.iter().flat_map(|c| c.start..c.stop).collect();
    assert_eq!(lines, (start..end).collect::<Vec<_>>());
}

fn headings(sections: &[Section]) -> Vec<&str> {
    sections.iter().map(|s| s.heading.as_str()).collect()
}

#[test]
fn small_blocks_never_cut() {
    let table = table(4);
    let mut lines = vec!["intro\n", "intro\n", "intro\n", "\n"];
    lines.extend(refs(&table));
    lines.extend(["\n", "```\n", "code 1\n", "code 2\n", "```\n", "tail\n"]);
    let chunks = split_span(&lines, 0, lines.len(), 8);
    covers(&chunks, 0, lines.len());
    assert!(chunks.iter().all(|c| c.stop - c.start <= 8), "{chunks:?}");
    let holders = |from: usize, to: usize| chunks.iter().filter(|c| c.start < to && from < c.stop).count();
    assert_eq!(holders(4, 10), 1); // table kept whole
    assert_eq!(holders(11, 15), 1); // fence kept whole
}

#[test]
fn long_table_cut_at_rows_with_header() {
    let table = table(30);
    let lines = refs(&table);
    let chunks = split_span(&lines, 0, lines.len(), 10);
    covers(&chunks, 0, lines.len());
    assert_eq!(chunks[0].prefix, "");
    assert!(chunks.len() > 1);
    for c in &chunks[1..] {
        assert_eq!(c.prefix, HEADER);
        assert!(lines[c.start].starts_with("| C")); // cut at a row border
    }
}

#[test]
fn long_code_cut_at_blank_lines() {
    let lines = [&["```\n"][..], &["a\n"; 5], &["\n"], &["b\n"; 5], &["```\n"]].concat();
    let chunks = split_span(&lines, 0, lines.len(), 8);
    covers(&chunks, 0, lines.len());
    assert_eq!(chunks[0].stop, 7); // after the blank line
}

#[test]
fn degenerate_sizes_and_determinism() {
    let table = table(5);
    let lines = [refs(&table), vec!["x\n"; 3]].concat();
    for size in [1, 2] {
        let chunks = split_span(&lines, 0, lines.len(), size);
        covers(&chunks, 0, lines.len());
        assert_eq!(chunks, split_span(&lines, 0, lines.len(), size));
    }
    assert_eq!(split_span(&lines, 3, 3, 5), []);
}

#[test]
fn markdown_sections_keep_ids_and_lines() {
    let text = format!("# Codes\n{}## After\ntext\n", table(30).concat());
    let (_, by_lines) = markdown_sections("doc.md", &text, 10, false);
    let (_, by_structure) = markdown_sections("doc.md", &text, 10, true);
    let ids = |list: &[Section]| list.iter().map(|s| s.section_id.clone()).collect::<BTreeSet<_>>();
    assert_eq!(ids(&by_lines), ids(&by_structure)); // stable IDs
    let lines = splitlines(&text, true);
    for s in &by_structure {
        assert!(s.content.ends_with(&lines[s.start - 1..s.end].concat())); // original lines, header only prepended
    }
    let cut: Vec<&Section> = by_structure.iter().filter(|s| s.heading == "Codes" && s.order > 0).collect();
    assert!(!cut.is_empty() && cut.iter().all(|s| s.content.starts_with("| Code | Meaning |")));
}

#[test]
fn compact_merges_chunks_of_one_section() {
    let hit = |id: &str, section: &str, start: i64, end: i64, score: i64| {
        obj! {"id" => id, "section_id" => section, "path" => "p.md", "start" => start, "end" => end, "score" => score}
    };
    let found = [
        hit("a1", "A", 10, 20, 9),
        hit("b", "B", 1, 5, 8),
        hit("a2", "A", 21, 30, 7),
        obj! {"id" => "sym", "type" => "CODE_SYMBOL", "path" => "x.py", "score" => 6},
    ];
    let out = context::compact(found.iter().map(|v| v.as_object().unwrap().clone()).collect::<Vec<Row>>());
    assert_eq!(out.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["a1", "b", "sym"]);
    assert_eq!((&out[0]["start"], &out[0]["end"], &out[0]["merged"]), (&10.into(), &30.into(), &2.into()));
    assert!(!out[1].contains_key("merged"));
}

#[test]
fn search_returns_distinct_sections() {
    let f = Fixture::new();
    f.write("docs/long.md", &format!("# Long\n{}", "audit line\n".repeat(250)));
    f.update();
    let hits = f.search_with("audit line", 5, None);
    let keys: Vec<(String, Option<&Value>)> =
        results(&hits).iter().map(|h| (json(&h["path"]), h.get("section_id").filter(|v| !v.is_null()))).collect();
    assert!(!keys.is_empty());
    for (i, key) in keys.iter().enumerate() {
        assert!(!keys[..i].contains(key), "{key:?}");
    }
}

#[test]
fn expand_neighbours() {
    let f = Fixture::new();
    let hits = f.search_with("Audit workflow", 5, None);
    let id = results(&hits)[0]["id"].as_str().unwrap();
    let data = context::expand(&f.store, id, 1).unwrap();
    let chunks = list(&data["chunks"]);
    assert!(chunks.iter().any(|c| c["requested"] == true));
    assert!(chunks.len() >= 2);
    for chunk in chunks {
        for key in ["id", "section_id", "path", "heading", "start", "end", "hash", "source_status", "content"] {
            assert!(chunk.get(key).is_some(), "{key}");
        }
    }
    assert!(chunks.iter().map(|c| c["start"].as_i64().unwrap()).is_sorted());
    f.write("docs/auth.md", "# Changed\n");
    let stale = context::expand(&f.store, id, 0).unwrap();
    assert_eq!(stale["chunks"][0].get("content"), Some(&Value::Null)); // STALE -> no content
}

#[test]
fn cli_read_expand() {
    let f = Fixture::new();
    let hits = f.search_with("Audit workflow", 5, None);
    let (code, data) = q_json(&f.root, &["read", results(&hits)[0]["id"].as_str().unwrap(), "--expand"]);
    assert_eq!(code, 0, "{data}");
    assert!(data.get("chunks").is_some());
    let (code, _, _) = q(&f.root, &["read", "nope", "--expand", "2", "--format", "json"]);
    assert_eq!(code, 4); // unknown ID
}

#[test]
fn json_top_level_keys() {
    let text = "{\n  \"alpha\": {\"x\": \"a, b\"},\n  \"beta\": [1,\n    2],\n  \"gamma \\\"q\\\"\": \"}\"\n}\n";
    let (meta, sections) = text_sections("cfg/app.json", text, 50);
    assert_eq!(meta["format"], "json");
    assert_eq!(headings(&sections), ["(preamble)", "alpha", "beta", "gamma \"q\""]);
    assert_eq!(sections.iter().map(|s| s.start).collect::<Vec<_>>(), [1, 2, 3, 5]);
    let lines: Vec<usize> = sections.iter().flat_map(|s| s.start..=s.end).collect();
    assert_eq!(lines, (1..=splitlines(text, false).len()).collect::<Vec<_>>());
}

#[test]
fn invalid_json_falls_back() {
    let (meta, sections) = text_sections("bad.json", "{ not json\n", 50);
    assert_eq!(meta["parse_status"], "TEXT_FALLBACK");
    assert_eq!(sections.len(), 1);
}

#[test]
fn yaml_toml_txt() {
    let (_, y) = text_sections("a.yaml", "# comment\nname: x\nlist:\n  - a\n  - b\nother: 1\n", 50);
    assert_eq!(headings(&y), ["(preamble)", "name", "list", "other"]);
    let (_, t) = text_sections("a.toml", "title = \"x\"\n[server]\nport = 1\n[[items]]\nn = 2\n", 50);
    assert_eq!(headings(&t), ["(preamble)", "server", "items"]);
    let (_, x) = text_sections("notes.txt", &"line\n".repeat(120), 50);
    assert_eq!(headings(&x), ["notes.txt"; 3]);
}

#[test]
fn indexed_only_when_configured() {
    let corpus = files(&[("kb/a.md", "# A\nalpha\n"), ("kb/settings.yaml", "timeout: 30\nretry_count: 3\n")]);
    let f = Fixture::of(&corpus, &obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"]});
    let indexed = f.rows("SELECT path FROM files");
    assert_eq!(indexed.iter().map(|r| r["path"].as_str().unwrap()).collect::<Vec<_>>(), ["kb/a.md"]);
    let more = obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"], "text_formats" => vec![".yaml"]};
    put(&f.root, ".qkb/config.json", json(&Value::Object(cfg(&more))));
    let f = f.reopen();
    f.update();
    let hits = f.search_with("retry_count", 5, None);
    let hit = &results(&hits)[0];
    assert_eq!((&hit["path"], &hit["heading"]), (&"kb/settings.yaml".into(), &"retry_count".into()));
    assert_eq!(f.number("SELECT count(*) AS n FROM refs WHERE path='kb/settings.yaml'"), 0);
}
