//! `test_search.py`.

use crate::support::{Fixture, Tmp, error, paths, q, q_json, results};
use qkb::engine;
use qlib::obj;
use qlib::pyjson::{self, Value};
use qlib::text::{len, splitlines};

#[test]
fn heading_and_exact_keyword() {
    let f = Fixture::new();
    let result = f.search5("Audit workflow");
    assert_eq!(results(&result)[0]["heading"], "Audit workflow");
    assert_eq!(results(&result)[0]["source_status"], "CURRENT");
}

#[test]
fn multiple_terms() {
    assert_eq!(paths(&Fixture::new().search5("UserService audit_events"))[0], "docs/api.md");
}

#[test]
fn multi_term_search_avoids_irrelevant_single_word_hits() {
    let f = Fixture::new();
    let result = f.search5("Authentication UserService");
    assert_eq!(paths(&result)[0], "docs/auth.md");
    assert!(!paths(&result).contains(&"docs/second/auth.md"));
    let fallback = f.search5("UserService UnknownBusinessTerm");
    assert!(!results(&fallback).is_empty());
    assert_eq!(fallback["match_mode"], "partial_terms");
}

#[test]
fn cjk_substring_and_vietnamese_without_accents() {
    let f = Fixture::new();
    assert_eq!(paths(&f.search5("監査ログ"))[0], "docs/auth.md");
    assert_eq!(paths(&f.search5("xoa nguoi dung"))[0], "docs/auth.md");
}

#[test]
fn exact_path_and_python_symbol() {
    let f = Fixture::new();
    assert_eq!(paths(&f.search5("docs/audit.md"))[0], "docs/audit.md");
    let found = f.search5("UserService.delete_user");
    assert_eq!(results(&found)[0]["type"], "CODE_SYMBOL");
    assert_eq!(results(&found)[0]["start"], 4);
    assert_eq!(results(&f.search5("src/client.ts"))[0]["type"], "CODE_FILE");
}

#[test]
fn read_returns_exact_original_lines() {
    let f = Fixture::new();
    let found = f.search5("Audit workflow");
    let read = engine::read_section(&f.store, results(&found)[0]["id"].as_str().unwrap()).unwrap();
    let section = &read["sections"][0];
    let (text, _, _) = f.store.scope.read(section["path"].as_str().unwrap()).unwrap();
    let line = |key: &str| usize::try_from(section[key].as_u64().unwrap()).unwrap();
    assert_eq!(section["content"], splitlines(&text, true)[line("start") - 1..line("end")].concat());
}

#[test]
fn stale_source_withholds_old_lines_and_text() {
    let f = Fixture::new();
    let found = f.search5("Audit workflow");
    f.write("docs/auth.md", "# New document\nChanged source\n");
    let again = f.search5("Audit workflow");
    let stale = &results(&again)[0];
    assert_eq!(stale["source_status"], "STALE");
    assert!(stale["start"].is_null());
    assert!(stale["snippet"].is_null());
    error(engine::read_section(&f.store, results(&found)[0]["id"].as_str().unwrap()));
}

#[test]
fn budget_keeps_json_valid_and_cjk_token_bound() {
    let f = Fixture::new();
    for (chars, tokens) in [(1000, None), (5000, Some(1200)), (200, None)] {
        let found = Value::Object(f.search_with("audit", 100, None));
        let rendered = qkb::cli::fitted(found, chars, tokens, true).unwrap() + "\n";
        let (chars_word, tokens_word) = (chars.to_string(), tokens.unwrap_or(1_000_000).to_string());
        let budget = ["--max-chars", &chars_word, "--max-tokens", &tokens_word];
        let (code, printed, _) =
            q(&f.root, &[&["search", "audit", "--top", "100", "--format", "json"][..], &budget].concat());
        assert_eq!(code, 0);
        for text in [rendered, printed] {
            assert!(len(&text) <= chars, "{chars}: {text}");
            assert!(tokens.is_none_or(|t| text.len() <= t), "{tokens:?}: {text}");
            assert_eq!(pyjson::loads(&text).unwrap()["_output"]["truncated"], true);
        }
    }
}

#[test]
fn no_fts5_fallback() {
    let f = Fixture::of(crate::support::DOCUMENTS, &obj! {"fts_enabled" => false});
    assert!(!f.store.fts);
    assert_eq!(paths(&f.search5("監査ログ"))[0], "docs/auth.md");
    assert!(f.search5("audit")["warning"].as_str().unwrap().contains("slower"));
}

/// An SQLite without the module cannot be made here; tables with the names FTS5 needs make both `CREATE VIRTUAL TABLE`
/// statements fail in the same way.
#[test]
fn sqlite_build_without_fts5_module() {
    let tmp = Tmp::project(crate::support::DOCUMENTS, &obj! {});
    crate::support::put(&tmp.0, qkb::core::INDEX, "");
    let db = qkb::core::connect(&tmp.0.join(qkb::core::INDEX)).unwrap();
    db.execute_batch("CREATE TABLE search_fts_data(x); CREATE TABLE search_tri_data(x);").unwrap();
    drop(db);
    let f = Fixture::open(tmp);
    assert!(!f.store.fts);
    f.update();
    assert!(!f.store.trigram.get());
    assert!(!results(&f.search5("authentication")).is_empty());
    assert_eq!(q_json(&f.root, &["search", "authentication"]).1["fts5"], false);
}

#[test]
fn query_metacharacters_are_data() {
    let f = Fixture::new();
    for query in ["\" OR 1=1; --", "\"*{}[]", "認証", "audit%_", ""] {
        f.search5(query);
    }
    assert_eq!(f.number("SELECT count(*) FROM files"), 11);
}
