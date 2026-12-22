//! `test_f_gist.py`: one quoted sentence per search result, chosen at search time; index schema and rows unchanged.

use crate::support::{Fixture, paths, q, q_json, results};
use qkb::core::{SCHEMA, fold};
use qkb::engine::{self, Search};
use qkb::gist;
use qlib::pyjson::{self, Opts, Value};
use qlib::text::{len, slice};

/// One group per word.
fn gist_of(text: &str, words: &[&str]) -> Option<String> {
    gist::sentence(text, &words.iter().map(|w| vec![fold(w)]).collect::<Vec<_>>())
}

#[track_caller]
fn check(text: &str, words: &[&str], expected: &str) {
    assert_eq!(gist_of(text, words).as_deref(), Some(expected), "{text}");
}

#[test]
fn picks_the_sentence_with_most_query_words() {
    let text = "# Title\nFirst sentence here. The shutter opens after the stage stops. Last one.";
    check(text, &["shutter", "stage"], "The shutter opens after the stage stops.");
    check(text, &["nothing"], "First sentence here.");
}

#[test]
fn skips_history_headings_code_and_rulers() {
    let text = "---\ntitle: shutter\n---\n# Shutter\n\n\
        > Last update: 2026-12-10 (shutter moved). Before: 2026-12-01\n- Source: `docs/shutter.md`\n\
        - 442d747dd2 (2026-12-10, REQ-1) vs ee9cbf04b4: shutter unchanged\n- 2026-11-02: shutter added\n\
        ```\nshutter()\n```\n| --- | --- |\n- **Rule**: see [the stage](stage.md) first.\n";
    check(text, &["shutter"], "Rule: see the stage first.");
}

#[test]
fn history_sentence_inside_a_line_and_table_header() {
    let text = "> Confidential. Source: `docs/rules/` (2026-10-30), shutter.\n\n\
                | Topic | Shutter rule |\n|---|---|\n| Gate | Closed first |\n";
    check(text, &["shutter"], "Confidential.");
    check(text, &["gate"], "Gate · Closed first");
}

#[test]
fn vietnamese_and_japanese() {
    let text = "Cập nhật: 10/12/2026\nXóa người dùng phải ghi lịch sử.";
    check(text, &["lịch sử"], "Xóa người dùng phải ghi lịch sử.");
    let text = "更新日: 2026-12-10\n最初の文です。監査ログを保存します。";
    check(text, &["監査ログ"], "監査ログを保存します。");
}

#[test]
fn history_only_and_empty() {
    check("## History\n- 2026-11-02: page added\n- 2026-11-03: page moved\n", &[], "2026-11-02: page added");
    assert_eq!(gist_of("# Only a heading\n", &[]), None);
}

#[test]
fn prose_that_starts_like_a_history_line_is_kept() {
    for text in [
        "Before you run the retry command: stop the worker.",
        "Sources of delay: the stage and the camera.",
        "Nguồn điện dự phòng: bật trước khi chạy.",
        "Updated settings need a restart: do it at night.",
        "History of a patient record: kept for five years.",
        "Revision rules apply here: ask the owner.",
    ] {
        check(&format!("Last update: 2026-12-01.\n\n{text}\n"), &["worker"], text);
    }
    for line in [
        "Last updated on 2026-12-01: worker moved",
        "Before: 2026-12-01 worker",
        "Nguồn: `docs/worker.md`",
        "Nguồn chính: docs/worker.md",
        "Sources (2026-10-30): worker",
        "Code refs: src/worker.py",
        "Before 8e7f3a0545 (b436d51f67): worker",
        "Update 15/12/2026 (REQ-1): worker",
        "Cập nhật lần cuối: worker",
        "更新日：2026-12-01 worker",
        "改訂履歴: worker",
    ] {
        check(&format!("{line}\nPlain text.\n"), &["worker"], "Plain text.");
    }
}

#[test]
fn history_only_section_follows_the_question() {
    let text = "## History\n- 2026-11-02: page added\n- 2026-11-03: worker limit raised\n";
    check(text, &["worker"], "2026-11-03: worker limit raised");
    check(text, &["nothing"], "2026-11-02: page added");
}

#[test]
fn leading_rule_is_not_frontmatter() {
    let worker = &["worker"][..];
    check("---\nThe worker stops first.\n", worker, "The worker stops first.");
    check("---\n\nThe worker stops first.\n\n---\n\nMore text.\n", worker, "The worker stops first.");
    check("---\nNote: the worker stops first.\nMore text.\n", worker, "Note: the worker stops first.");
    check("---\ntitle: worker\ntags:\n  - worker\n---\nPlain text.\n", worker, "Plain text.");
}

#[test]
fn table_row_and_width() {
    check("| Delete | Audit required |\n", &["audit"], "Delete · Audit required");
    assert_eq!(len(&gist_of(&"word ".repeat(100), &[]).unwrap()), gist::WIDTH);
}

// ---- in search results

#[test]
fn every_result_has_a_gist_quoted_from_its_section() {
    let f = Fixture::new();
    for query in ["Audit workflow", "audit_events database", "UserService", "Xóa người dùng"] {
        let found = f.search5(query);
        assert!(!results(&found).is_empty());
        for r in results(&found) {
            let gist = r.get("gist").unwrap_or_else(|| panic!("{query}: {r}"));
            let Some(gist) = gist.as_str().filter(|g| !g.is_empty() && !g.contains('·')) else { continue };
            if r["section_id"].is_null() {
                continue;
            }
            let row =
                f.store.row("SELECT content FROM sections WHERE id=?", [r["id"].as_str().unwrap()]).unwrap().unwrap();
            let text =
                row["content"].as_str().unwrap().replace('`', "").replace("](audit.md#events)", "").replace('[', "");
            let start = slice(gist.trim_end_matches('…'), 0, Some(40)).split('(').next().unwrap();
            assert!(text.contains(start), "{start}\n{text}");
        }
    }
    let found = f.search5("Deleting requires audit event");
    assert_eq!(results(&found)[0]["gist"], "Deleting a user requires an audit event.");
}

#[test]
fn classic_explore_and_query_too() {
    let mut f = Fixture::new();
    let given = |gist: &Value| gist.as_str().is_some_and(|g| !g.is_empty());
    f.store.cfg.insert("ranking".into(), "classic".into());
    assert!(given(&results(&f.search5("Audit workflow"))[0]["gist"]));
    f.store.cfg.insert("ranking".into(), "rrf".into());
    let explored =
        engine::explore(&f.store, "Audit workflow", Search { top: 5, project: None, semantic: None }, 2).unwrap();
    assert!(given(&results(&explored)[0]["gist"]));
    let (code, data) = q_json(&f.root, &["query", "Audit workflow"]);
    assert_eq!(code, 0, "{data}");
    assert!(given(&data["results"][0]["gist"]));
}

#[test]
fn stale_source_gives_no_gist() {
    let f = Fixture::new();
    f.write("docs/auth.md", "# Authentication\nChanged.\n");
    let found = f.search5("Authentication UserService");
    assert!(paths(&found).contains(&"docs/auth.md"));
    let section = |r: &&Value| r["path"] == "docs/auth.md" && r["section_id"].is_string();
    let stale: Vec<&Value> = results(&found).iter().filter(section).collect();
    assert!(!stale.is_empty());
    assert!(stale.iter().all(|r| r.get("gist") == Some(&Value::Null)), "{stale:?}");
}

#[test]
fn text_output_under_each_hit_within_40_lines() {
    let f = Fixture::new();
    let text = |extra: &[&str]| {
        let (code, stdout, stderr) =
            q(&f.root, &[&["search", "audit", "--top", "5", "--format", "text"], extra].concat());
        assert_eq!(code, 0, "{stdout}{stderr}");
        stdout
    };
    let full = text(&[]);
    let lines: Vec<&str> = full.lines().collect();
    assert!(lines[2].starts_with("   > "), "{full}");
    assert!(lines.len() <= 40);
    assert!(!text(&["--max-chars", "400"]).contains("   > "));
}

#[test]
fn nothing_is_stored() {
    let f = Fixture::new();
    let state = || (f.rows("SELECT name, sql FROM sqlite_master ORDER BY name"), f.number("SELECT total_changes()"));
    let before = state();
    f.search5("Audit workflow");
    assert_eq!(state(), before);
    assert_eq!(SCHEMA, "2");
    let schema: Vec<Value> = before.0.into_iter().map(Value::Object).collect();
    assert!(!pyjson::dumps(&Value::Array(schema), Opts::utf8()).contains("gist"));
}
