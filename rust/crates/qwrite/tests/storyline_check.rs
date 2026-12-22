//! Ported from `plugins/q-write/tests/test_present.py` (class Checker), through `q write storyline-check`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, json, rules_after_summary as rules};

const GOOD: &str = "# Release plan 3.0
Lang: en
Minutes: 2

## 1. Release plan 3.0
Role: title

## 2. The release moves one week because review starts late
- Review starts on 20 December, two days late
- Two of five test cases still fail
Source: plan_v2.md section 3
Notes: The release moves by one week. Review starts two days later than planned, and two test cases still fail.

## 3. We ask for approval of the new date
Role: closing
Notes: We ask you to approve the new release date today.
";

fn run(text: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let path = tmp.write("story.md", text);
    let mut argv = vec!["storyline-check", path.as_str()];
    argv.extend_from_slice(args);
    let (out, _, code) = common::run(&argv);
    (code, out)
}

fn has(out: &str, rule: &str) -> bool {
    rules(out).contains(rule)
}

#[test]
fn test_good_file_passes() {
    let (code, out) = run(GOOD, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("storyline_check: 3 slide(s), 0 FAIL, 0 CHECK"), "{out}");
}

#[test]
fn test_no_slide() {
    let (code, out) = run("# Title\nsome text\n", &[]);
    assert_eq!(code, 1);
    assert!(has(&out, "S01"), "{out}");
}

#[test]
fn test_empty_headline() {
    let (code, out) = run(&GOOD.replace("## 3. We ask for approval of the new date", "## 3."), &[]);
    assert_eq!(code, 1);
    assert!(has(&out, "S02"), "{out}");
}

#[test]
fn test_topic_label_per_language() {
    for label in ["Overview", "Tổng quan", "概要", "Results"] {
        let (code, out) = run(&GOOD.replace("The release moves one week because review starts late", label), &[]);
        assert!(has(&out, "S03"), "{label}");
        assert_eq!(code, 0, "{label}"); // a CHECK, not a FAIL
    }
}

#[test]
fn test_label_allowed_with_role() {
    let text =
        GOOD.replace("## 3. We ask for approval of the new date\nRole: closing", "## 3. Appendix\nRole: appendix");
    let (_, out) = run(&text, &[]);
    assert!(!has(&out, "S03"), "{out}");
}

#[test]
fn test_long_headline() {
    let long_head = ["word"; 16].join(" ") + " 3";
    let (_, out) = run(&GOOD.replace("The release moves one week because review starts late", &long_head), &[]);
    assert!(has(&out, "S04"), "{out}");
    let ja = format!("# 計画\nLang: ja\n\n## 1. {}\nSource: a.md\nNotes: 説明します。\n", "あ".repeat(41));
    assert!(has(&run(&ja, &[]).1, "S04"));
}

#[test]
fn test_missing_notes() {
    let text = GOOD.replace("Notes: We ask you to approve the new release date today.\n", "");
    let (code, out) = run(&text, &[]);
    assert_eq!(code, 1);
    assert!(has(&out, "S05"), "{out}");
    assert_eq!(run(&text, &["--no-notes"]).0, 0);
}

#[test]
fn test_too_many_bullets() {
    let bullets: String = (0..7).map(|i| format!("- point {i}\n")).collect();
    let (_, out) = run(&GOOD.replace("- Review starts on 20 December, two days late\n", &bullets), &[]);
    assert!(has(&out, "S06"), "{out}");
}

#[test]
fn test_change_without_comparison() {
    let bad = GOOD.replace(
        "- Review starts on 20 December, two days late\n",
        "- Review starts on 20 December, two days late\n- Defects +12%\n",
    );
    let (code, out) = run(&bad, &[]);
    assert!(has(&out, "S14"), "{out}");
    assert_eq!(code, 0, "S14 is a CHECK");
    let good = bad.replace("- Defects +12%", "- Defects +12% vs November");
    assert!(!has(&run(&good, &[]).1, "S14"));
}

#[test]
fn test_placeholder() {
    for ph in ["TODO", "TBD", "???", "○○", "[...]"] {
        let (code, out) = run(&GOOD.replace("two days late", &format!("two days late {ph}")), &[]);
        assert_eq!(code, 1, "{ph}");
        assert!(has(&out, "S07"), "{ph}");
    }
}

#[test]
fn test_time_slot() {
    let (_, out) = run(GOOD, &["--minutes", "0.1"]);
    assert!(has(&out, "S08"), "{out}");
    assert!(!has(&run(GOOD, &[]).1, "S08"));
}

#[test]
fn test_method_label() {
    let (_, out) = run(&GOOD.replace("- Two of five", "- Complication: two of five"), &[]);
    assert!(has(&out, "S09"), "{out}");
}

#[test]
fn test_numbering() {
    let (_, out) = run(&GOOD.replace("## 3. We ask", "## 4. We ask"), &[]);
    assert!(has(&out, "S10"), "{out}");
}

#[test]
fn test_duplicate_headline() {
    let text =
        GOOD.replace("We ask for approval of the new date", "The release moves one week because review starts late");
    let (_, out) = run(&text, &[]);
    assert!(has(&out, "S11"), "{out}");
}

#[test]
fn test_number_without_source() {
    let (_, out) = run(&GOOD.replace("Source: plan_v2.md section 3\n", ""), &[]);
    assert!(has(&out, "S12"), "{out}");
}

#[test]
fn test_vietnamese_detected_and_json() {
    let vi = "# Kế hoạch\n\n## 1. Bản phát hành lùi một tuần vì việc soát bắt đầu muộn\n\
              Notes: Bản phát hành lùi một tuần do việc soát bắt đầu muộn hơn kế hoạch.\n";
    let (code, out) = run(vi, &["--json"]);
    let data = json(&out);
    assert_eq!((code, data["lang"].as_str(), data["fail"].as_i64()), (0, Some("vi"), Some(0)));
}

#[test]
fn test_unreadable_file() {
    let tmp = Tmp::new();
    assert_eq!(common::run(&["storyline-check", &tmp.path("no-such-file.md")]).2, 2);
}
