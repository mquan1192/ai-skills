//! `test_markdown.py`.

use crate::support::{Fixture, id_of};
use qkb::core::{Section, markdown_sections};
use qkb::engine::read_section;
use qlib::pyjson::{self, Value};
use qlib::text::splitlines;

fn sections(text: &str, chunk_lines: usize) -> Vec<Section> {
    markdown_sections("docs/test.md", text, chunk_lines, false).1
}

#[test]
fn nested_headings_and_fence_exclusion() {
    let f = Fixture::new();
    let rows = f.rows("SELECT * FROM sections WHERE path='docs/auth.md' ORDER BY start");
    let headings: Vec<&str> = rows.iter().map(|r| r["heading"].as_str().unwrap()).collect();
    assert_eq!(headings, ["(preamble)", "Authentication", "Audit workflow", "Constraints"]);
    let hierarchy = pyjson::loads(rows[3]["hierarchy"].as_str().unwrap()).unwrap();
    assert_eq!(hierarchy, Value::from(vec!["Authentication", "Audit workflow", "Constraints"]));
    assert!(rows[2]["content"].as_str().unwrap().contains("## Also not a heading"));
}

#[test]
fn all_original_lines_covered_without_loss() {
    let f = Fixture::new();
    let files = f.rows("SELECT * FROM files WHERE category='markdown'");
    assert!(!files.is_empty());
    for row in files {
        let path = row["path"].as_str().unwrap();
        let (text, _, _) = f.store.scope.read(path).unwrap();
        let lines = splitlines(&text, true);
        let sections = f.rows(&format!("SELECT * FROM sections WHERE path='{path}' ORDER BY start"));
        let whole: String = sections.iter().map(|s| s["content"].as_str().unwrap()).collect();
        assert_eq!(whole, text);
        for s in &sections {
            let line = |key: &str| usize::try_from(s[key].as_i64().unwrap()).unwrap();
            assert_eq!(s["content"], lines[line("start") - 1..line("end")].concat());
        }
    }
}

#[test]
fn tables_vietnamese_japanese_and_bom() {
    let f = Fixture::new();
    let rows = f.rows("SELECT content FROM sections WHERE path='docs/auth.md' ORDER BY start");
    let contents: String = rows.iter().map(|r| r["content"].as_str().unwrap()).collect();
    assert!(contents.contains("| Delete | Audit required |"));
    assert!(contents.contains("Xóa người dùng"));
    assert!(contents.contains("監査ログ"));
    assert!(!contents.contains('\u{feff}'));
    assert!(std::fs::read(f.root.join("docs/auth.md")).unwrap().starts_with(b"\xef\xbb\xbf"));
}

#[test]
fn same_filename_distinct_ids() {
    let f = Fixture::new();
    let rows = f.rows("SELECT id,path FROM sections WHERE heading='Authentication'");
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0]["id"], rows[1]["id"]);
}

#[test]
fn chunk_order_stable_and_line_spans() {
    let text = format!("# Topic\n{}", "line\n".repeat(12));
    let parts = sections(&text, 4);
    assert_eq!(parts.iter().map(|p| p.order).collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert_eq!(parts.iter().map(|p| p.start).collect::<Vec<_>>(), [1, 5, 9, 13]);
    assert_eq!(parts.iter().map(|p| p.content.as_str()).collect::<String>(), text);
    let changed = sections(&format!("intro\n{text}"), 4);
    assert_eq!(parts[0].id, changed[1].id);
}

#[test]
fn long_fence_and_heading_levels() {
    let text = "# One\n````md\n## Hidden\n```\n### Still hidden\n````\n###### Six\n";
    let parts = sections(text, 100);
    assert_eq!(parts.iter().map(|p| p.heading.as_str()).collect::<Vec<_>>(), ["One", "Six"]);
}

#[test]
fn duplicate_headings_have_distinct_anchors() {
    let parts = sections("# Same\na\n# Same\nb\n", 100);
    assert_eq!(parts.iter().map(|p| p.anchor.as_str()).collect::<Vec<_>>(), ["same", "same-1"]);
    assert_ne!(parts[0].section_id, parts[1].section_id);
}

#[test]
fn empty_document_is_preserved() {
    let f = Fixture::new();
    f.write("docs/empty.md", "");
    f.update();
    assert!(!f.rows("SELECT path FROM files WHERE path='docs/empty.md'").is_empty());
    let result = &read_section(&f.store, &id_of(&["doc", "docs/empty.md"])).unwrap()["sections"][0];
    assert_eq!(result["content"], "");
    assert!(result.as_object().unwrap()["start"].is_null());
}

#[test]
fn invalid_optional_entity_metadata_does_not_execute_or_crash() {
    let f = Fixture::new();
    let text = "---\nqkb_entities: [{\"type\":[],\"name\":\"invalid\"}]\n---\n# Safe\nOriginal content.\n";
    f.write("docs/metadata.md", text);
    f.update();
    assert!(f.rows("SELECT * FROM nodes WHERE label='invalid'").is_empty());
}
