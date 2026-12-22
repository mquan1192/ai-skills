//! `test_b1_retrieval.py`: trigram table, glossary bridge, stop words, rrf / classic ranking.

use crate::support::{Fixture, is_refusal, paths, put, results};
use qkb::core::{defaults, load_config};
use qkb::retrieval::{self, Analysis, analyse};
use qlib::obj;
use qlib::pyjson::{self, Value};
use std::collections::BTreeSet;

const GLOSSARY: &str = "# Terms

| English | Japanese | Vietnamese | Note |
|---|---|---|---|
| Order ID | 注文ID | mã đơn | Unique per order. |
| Rollback (order cancel) | 取消 | hủy đơn* | `code` |
| Batch method | 一括バッチ法（日次法／月次法） | phương pháp theo lô | |
| sale | 販売 | bán | |

| Japanese | English | Vietnamese |
|---|---|---|
| 返金処理 | refund process | hoàn tiền |

| Name | Owner |
|---|---|
| not a language table | nobody |
";

const CORPUS: [(&str, &str); 4] = [
    (
        "kb/order.md",
        "# Order\n## Order ID length\nThe order ID has at most 12 characters; maximum length is fixed.\n\
         ## Order cancel\nBefore a refund is paid the service will rollback the stock (order cancel).\n",
    ),
    ("kb/sale.md", "# Sale summary\nSale filter of the monthly summary.\n"),
    ("kb/vi.md", "# Ghi chú\nCó bản ghi cần hỏi.\n"),
    ("kb/glossary.md", GLOSSARY),
];

/// The configuration of the corpus with some keys replaced.
fn config(changes: Value) -> Value {
    let mut cfg = obj! {"knowledge_paths" => vec!["kb"], "source_paths" => vec!["src"],
    "glossary_paths" => vec!["kb/glossary.md"], "common_glossary" => false};
    cfg.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
    cfg
}

fn corpus() -> Fixture {
    Fixture::files(&CORPUS, &config(obj! {}))
}

fn reopen(f: Fixture, changes: Value) -> Fixture {
    f.configure(&config(changes));
    f.reopen()
}

fn analysis(f: &Fixture, question: &str) -> Analysis {
    analyse(&f.store, question).unwrap()
}

fn texts(a: &Analysis) -> Vec<&str> {
    a.groups.iter().map(|g| g.text.as_str()).collect()
}

fn kept_entries(f: &Fixture) -> usize {
    let cached = pyjson::loads(&f.store.getmeta("qkb_glossary").unwrap().unwrap()).unwrap();
    cached["entries"].as_array().unwrap().len()
}

// ---- glossary parsing

#[test]
fn glossary_tables_and_cells() {
    let entries = retrieval::parse_glossary(GLOSSARY, &defaults()["glossary_columns"]);
    assert_eq!(entries.len(), 5); // table without two language columns ignored
    let folded: Vec<BTreeSet<&str>> = entries.iter().map(|e| e.iter().map(|v| v.folded.as_str()).collect()).collect();
    assert!(folded.contains(&BTreeSet::from(["order id", "注文id", "ma don"])));
    // Parentheses and the "*" marker.
    assert!(folded[1].is_superset(&BTreeSet::from(["rollback", "order cancel", "取消", "huy don"])));
    // Split after the parentheses.
    assert!(folded[2].is_superset(&BTreeSet::from(["一括バッチ法", "日次法", "月次法"])), "{:?}", folded[2]);
    assert!(folded[4].contains("refund process")); // JA | EN | VI column order read from the header
}

#[test]
fn parsed_glossary_kept_in_index_and_refreshed() {
    let mut f = corpus();
    assert_eq!(kept_entries(&f), 5);
    f.store.glossary.take();
    assert_eq!(retrieval::glossary(&f.store).unwrap().len(), 5); // read from the index
    let more = format!("{GLOSSARY}\n| English | Vietnamese |\n|---|---|\n| warehouse | kho |\n");
    f.write("kb/glossary.md", &more);
    f.store.glossary.take();
    assert_eq!(retrieval::glossary(&f.store).unwrap().len(), 6); // file changed: parsed again
    f.update();
    assert_eq!(kept_entries(&f), 6);
}

#[test]
fn term_inside_joined_token_not_matched() {
    let f = corpus();
    assert!(analysis(&f, "sale-filter-2").expanded.is_empty());
    assert!(!analysis(&f, "sale filter").expanded.is_empty());
}

#[test]
fn no_glossary_configured_means_no_expansion() {
    let f = reopen(corpus(), obj! {"glossary_paths" => Vec::<Value>::new()});
    assert!(analysis(&f, "mã đơn").expanded.is_empty());
}

#[test]
fn vietnamese_query_bridged_to_english() {
    let f = corpus();
    let a = analysis(&f, "mã đơn dài tối đa bao nhiêu");
    let group = a.groups.iter().find(|g| g.text == "mã đơn").unwrap();
    assert!(group.alternatives.iter().any(|a| a == "order id"));
    assert!(!texts(&a).contains(&"bao")); // multi-word stop phrase removed
    let hits = f.search5("mã đơn");
    // The glossary page holds the words as written and ranks first; the English page is found too.
    assert_eq!(paths(&hits)[0], "kb/glossary.md");
    assert!(paths(&hits).iter().take(3).any(|p| *p == "kb/order.md"));
}

#[test]
fn accents_keep_words_apart() {
    let f = corpus();
    // "bản" (copy) must not match the glossary row "bán" (sale) through accent folding.
    assert!(analysis(&f, "bản ghi").expanded.is_empty());
    // Typed without accents, the folded form is the only one available and may match.
    assert!(!analysis(&f, "ban").expanded.is_empty());
}

#[test]
fn stop_words_from_configuration() {
    let f = corpus();
    assert_eq!(texts(&analysis(&f, "how does the order cancel work")), ["order cancel"]);
    let f = reopen(f, obj! {"stopwords" => obj! {"en" => vec!["cancel"]}});
    assert_eq!(texts(&analysis(&f, "how cancel")), ["how"]);
    assert_eq!(texts(&analysis(&f, "cancel")), ["cancel"]); // nothing left -> words kept
}

#[test]
fn written_term_ranks_before_translation() {
    assert_eq!(results(&corpus().search5("Order cancel"))[0]["heading"], "Order cancel");
}

#[test]
fn common_glossary_switch() {
    let f = reopen(corpus(), obj! {"glossary_paths" => Vec::<Value>::new(), "common_glossary" => true});
    let a = analysis(&f, "hóa đơn mới");
    assert!(a.groups.iter().any(|g| g.alternatives.iter().any(|a| a == "invoice")));
    // Names from QKB_FORBIDDEN_NAMES; nothing to check when it is not set.
    let text = qlib::text::casefold(include_str!("../../src/data/glossary-common.md"));
    let names = std::env::var("QKB_FORBIDDEN_NAMES").unwrap_or_default();
    for name in names.split(',').map(|n| qlib::text::casefold(n.trim())).filter(|n| !n.is_empty()) {
        assert!(!text.contains(&name));
    }
}

// ---- trigram table

#[test]
fn trigram_table_follows_updates() {
    let f = corpus();
    assert!(f.store.trigram.get());
    assert_eq!(f.store.count("search_tri").unwrap(), f.store.count("sections").unwrap());
    f.write("kb/sale.md", "# Kho\nHàng tồn của kho.\n");
    f.update();
    let rows = f.rows("SELECT content FROM search_tri");
    let held = |text: &str| rows.iter().any(|r| r["content"].as_str().unwrap().contains(text));
    assert!(held("hang ton cua kho")); // folded text
    assert!(!held("sale filter"));
    assert_eq!(paths(&f.search5("kho"))[0], "kb/sale.md");
}

#[test]
fn index_without_trigram_gets_it_on_update() {
    let f = corpus();
    f.store.db.execute_batch("DROP TABLE search_tri").unwrap();
    let f = reopen(f, obj! {});
    assert!(!f.store.trigram.get());
    assert!(!results(&f.search5("rollback")).is_empty()); // substring fallback
    f.update();
    assert!(f.store.trigram.get());
}

#[test]
fn trigram_off_by_configuration() {
    let f = reopen(corpus(), obj! {"trigram_enabled" => false});
    assert!(!f.store.trigram.get());
    let result = f.search5("rollback");
    assert_eq!(result["trigram"], false);
    assert!(!results(&result).is_empty());
}

// ---- ranking flag

#[test]
fn classic_ranking_kept_behind_flag() {
    let f = corpus();
    let new = f.search5("Order cancel");
    assert_eq!(new["ranking_mode"], "rrf");
    for key in ["results", "candidates", "fts5", "match_mode", "ranking", "warning", "query_terms", "expanded"] {
        assert!(new.contains_key(key), "{key}");
    }
    let f = reopen(f, obj! {"ranking" => "classic"});
    let old = f.search5("Order cancel");
    assert_eq!(old["ranking_mode"], "classic");
    // The first heading of `engine.search_classic`.
    assert_eq!(results(&old)[0]["heading"], "Order cancel");
    assert!(old["ranking"].as_str().unwrap().starts_with("exact path/symbol > heading"));
}

#[test]
fn invalid_phase_b_configuration() {
    let f = corpus();
    for bad in [
        obj! {"ranking" => "bm25"},
        obj! {"chunk_mode" => "pages"},
        obj! {"trigram_enabled" => 1},
        obj! {"glossary_paths" => vec!["../outside.md"]},
        obj! {"stopwords" => obj! {"en" => "the"}},
        obj! {"query_routes" => obj! {"teleport" => obj! {"en" => vec!["x"]}}},
        obj! {"text_formats" => vec![".pdf"]},
        obj! {"glossary_columns" => obj! {"en" => vec![""]}},
        obj! {"common_glossary" => "yes"},
    ] {
        f.configure(&config(bad.clone()));
        assert!(load_config(&f.root, true).is_err_and(|e| is_refusal(&e)), "{bad}");
    }
    f.configure(&config(obj! {}));
    load_config(&f.root, true).unwrap();
}

// ---- the 2.0.0 fixture questions still work with the defaults

#[test]
fn defaults_are_rrf_with_trigram() {
    assert_eq!(defaults()["ranking"], "rrf");
    let result = Fixture::new().search5("監査ログ");
    assert_eq!(paths(&result)[0], "docs/auth.md");
    assert_eq!(result["trigram"], true);
}

#[test]
fn one_and_two_character_cjk_terms() {
    let f = Fixture::new();
    put(&f.root, "docs/short.md", "# 表\n表の一覧。\n");
    f.update();
    assert_eq!(paths(&f.search5("表"))[0], "docs/short.md");
}
