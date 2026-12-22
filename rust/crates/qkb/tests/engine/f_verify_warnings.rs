//! `test_f_verify_warnings.py`: the structure warnings of `verify` - a page not named in the README / INDEX of its folder,
//! duplicate IDs, an undeclared ID prefix, frontmatter by page type. Warnings never change `ok` or the exit code.

use crate::support::{Fixture, Tmp, is_refusal, put, q};
use qkb::core::{Row, load_config, s};
use qkb::{engine, kbchecks};
use qlib::obj;
use qlib::pyjson::loads;

const PAGES: &str = r##"{
    "kb/README.md": "# KB\n\n- [guide](guide.md)\n- [notes](notes.md)\n",
    "kb/guide.md": "---\ntype: topic\nowner: Team\n---\n# Guide\n\n- **OP-001** · Status: open\n",
    "kb/notes.md": "# Notes\n\n- **OP-001** · Status: closed\n- **ZZ-7** undeclared prefix\n| TK-REQ-12 | row |\n",
    "kb/stray.md": "---\ntype: topic\nowner: Team\nupdated: 2026-12-15\n---\n# Stray page\n\n```\n- QQ-1 inside a fence\n```\n",
    "kb/sub/INDEX.md": "# Sub\n\n- a.md\n",
    "kb/sub/a.md": "# A\n",
    "kb/sub/b.md": "# B\n",
    "kb/plain/c.md": "# C, folder without README\n"
}"##;

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": [], "issue_id_patterns": ["OP-\\d+"],
                         "page_frontmatter": {"topic": ["owner", "updated"]}}"#;

fn project() -> Fixture {
    Fixture::of(PAGES, &loads(CONFIG).unwrap())
}

fn verify(f: &Fixture, top: usize) -> Row {
    engine::verify(&f.store, false, top).unwrap()
}

/// The warnings of one check: `(path or id or prefix, detail)`, sorted.
fn of(f: &Fixture, check: &str, key: &str) -> Vec<(String, String)> {
    let all = verify(f, 30);
    let all = all["warnings"].as_array().unwrap().iter().map(|w| w.as_object().unwrap());
    let found = all.filter(|w| s(w, "check") == check);
    let mut out: Vec<_> = found.map(|w| (s(w, key).to_owned(), s(w, "detail").to_owned())).collect();
    out.sort();
    out
}

fn first(items: &[(String, String)]) -> Vec<&str> {
    items.iter().map(|i| i.0.as_str()).collect()
}

#[test]
fn unlisted_pages() {
    let found = of(&project(), "unlisted", "path");
    assert_eq!(first(&found), ["kb/stray.md", "kb/sub/b.md"]);
    assert!(found[1].1.contains("INDEX.md"));
}

#[test]
fn duplicate_id() {
    let found = of(&project(), "duplicate_id", "id");
    assert_eq!(first(&found), ["OP-001"]);
    assert!(found[0].1.contains("2 files"));
}

#[test]
fn undeclared_prefix() {
    // QQ-1 is inside a code fence; OP is declared.
    assert_eq!(first(&of(&project(), "undeclared_id_prefix", "prefix")), ["TK-REQ", "ZZ"]);
}

#[test]
fn frontmatter_by_type() {
    let expected = [("kb/guide.md".to_owned(), "type topic lacks: updated".to_owned())];
    assert_eq!(of(&project(), "frontmatter", "path"), expected);
}

#[test]
fn counts_and_ok_unchanged() {
    let f = project();
    let result = verify(&f, 30);
    assert_eq!(result["warning_count"], result["warnings"].as_array().unwrap().len());
    let checks = obj! {"unlisted" => 2, "duplicate_id" => 1, "undeclared_id_prefix" => 2, "frontmatter" => 1};
    assert_eq!(result["warning_checks"], checks);
    assert_eq!(result["ok"], true, "warnings must not make verify fail");
    let short = verify(&f, 1);
    assert_eq!(short["warning_count"], 6);
    assert_eq!(short["warnings"].as_array().unwrap().len(), 1);
}

#[test]
fn cli_exit_code_zero_with_warnings() {
    let f = project();
    let (code, stdout, stderr) = q(&f.root, &["verify", "--format", "json"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_eq!(loads(&stdout).unwrap()["warning_count"], 6);
}

#[test]
fn no_rules_no_frontmatter_warning() {
    let f = project();
    let mut cfg = f.store.cfg.clone();
    cfg.insert("page_frontmatter".into(), obj! {});
    let f = f.reopen_with(&cfg);
    let checks = kbchecks::structure_warnings(&f.store, 30).unwrap();
    assert_eq!(checks["warning_count"], 5);
    assert!(checks["warning_checks"].get("frontmatter").is_none());
}

#[test]
fn bad_config_refused() {
    let t = Tmp::new();
    put(&t.0, ".qkb/config.json", r#"{"page_frontmatter": {"topic": "owner"}}"#);
    assert!(load_config(&t.0, true).as_ref().is_err_and(is_refusal));
    put(&t.0, ".qkb/config.json", r#"{"page_frontmatter": {"topic": ["owner"]}}"#);
    assert!(load_config(&t.0, true).is_ok());
}
