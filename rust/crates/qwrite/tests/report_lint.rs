//! Ported from `plugins/q-write/tests/test_report.py` (class Checker), through `q write report-lint`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, json, rules_after_summary as rules};

const VI_GOOD: &str = "# Báo cáo kết quả kiểm thử hiệu năng

## 0. Tóm tắt
Hệ thống đạt 98,5 % yêu cầu trên 1.200 ca kiểm thử ngày 14/12/2026. Đề nghị duyệt phát hành.

## 1. Mục đích và phạm vi
Kiểm thử chấp nhận người dùng (UAT) cho bản 3.0.

## 2. Kết quả
Bảng 1 cho thấy kết quả theo nhóm ca.

Bảng 1. Kết quả theo nhóm ca
| Nhóm | Đạt |
|---|---|
| A | 600 |

Nhận xét: nhóm A đạt toàn bộ.

## 3. Kết luận và định hướng
Kết luận: đạt yêu cầu phát hành.
";

const JA_GOOD: &str = "# 負荷試験結果（報告）

## 要旨
負荷試験は 2026年12月14日 に完了し、全 1,200 件が合格しました。リリースの承認をお願いします。

## 1. 目的と範囲
本試験の目的は、新バージョンの性能を確認することです。

## 2. 結果
結果は表1のとおりです。

表1\u{3000}試験結果
| 項目 | 結果 |
|---|---|
| A | 合格 |
";

fn run(text: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let path = tmp.write("report.md", text);
    let mut argv = vec!["report-lint", path.as_str()];
    argv.extend_from_slice(args);
    let (out, _, code) = common::run(&argv);
    (code, out)
}

fn has(text: &str, rule: &str) -> bool {
    rules(&run(text, &[]).1).contains(rule)
}

#[test]
fn test_good_reports_pass() {
    for (text, lang) in [(VI_GOOD, "vi"), (JA_GOOD, "ja")] {
        let (code, out) = run(text, &[]);
        assert_eq!(code, 0, "{out}");
        assert!(out.starts_with(&format!("report_lint: 0 FAIL, 0 CHECK (lang {lang}")), "{out}");
    }
}

#[test]
fn test_placeholder() {
    for ph in ["TODO", "TBD", "XXX", "???", "○○", "〇〇", "[...]"] {
        let (code, out) = run(&format!("{VI_GOOD}\n{ph}\n"), &[]);
        assert_eq!(code, 1, "{ph}");
        assert!(rules(&out).contains("R01"), "{ph}");
    }
}

#[test]
fn test_change_without_comparison() {
    let text = format!("{VI_GOOD}\nTỷ lệ lỗi giảm -3 % sau bản vá.\n");
    assert!(has(&text, "R10"));
    assert_eq!(run(&text, &[]).0, 0, "R10 is a CHECK");
    for ok in
        ["Tỷ lệ lỗi -3 % so với tháng 11.\n", "| Nhóm | +12 % |\n", "- 3 ca còn lỗi.\n", "Ngày 2026-12-14 chạy lại.\n"]
    {
        assert!(!has(&format!("{VI_GOOD}\n{ok}"), "R10"), "{ok}");
    }
    assert!(has(&format!("{JA_GOOD}\n不良率は +2% でした。\n"), "R10"));
    assert!(!has(&format!("{JA_GOOD}\n不良率は前月比 +2% でした。\n"), "R10"));
}

#[test]
fn test_placeholder_in_code_is_ignored() {
    let (code, out) = run(&format!("{VI_GOOD}\n```\nTODO\n```\n`TODO`\n"), &[]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_conclusion_first() {
    let text = VI_GOOD.replace(
        "## 0. Tóm tắt\nHệ thống đạt 98,5 % yêu cầu trên 1.200 ca kiểm thử ngày 14/12/2026. \
         Đề nghị duyệt phát hành.\n\n",
        "",
    );
    assert!(has(&text, "R02"));
}

#[test]
fn test_minutes_decisions_before_discussion() {
    let good = "# Biên bản\n\n## Thông tin cuộc họp\nx\n\n## Kết luận và quyết định\nx\n\n## Nội dung trao đổi\nx\n";
    let bad = "# Biên bản\n\n## Thông tin cuộc họp\nx\n\n## Nội dung trao đổi\nx\n\n## Kết luận và quyết định\nx\n";
    assert!(!rules(&run(good, &["--type", "minutes"]).1).contains("R02"));
    assert!(rules(&run(bad, &["--type", "minutes"]).1).contains("R02"));
}

#[test]
fn test_numbering_gap() {
    assert!(has(&VI_GOOD.replace("## 3. Kết luận", "## 4. Kết luận"), "R03"));
    assert!(has("# T\n\n## Tóm tắt\n\n## I. A\n\n## II. B\n\n## IV. C\n", "R03"));
}

#[test]
fn test_mixed_dates() {
    let (_, out) = run(&VI_GOOD.replace("ngày 14/12/2026", "ngày 14/12/2026 (2026-12-14)"), &[]);
    assert!(rules(&out).contains("R04"), "{out}");
}

#[test]
fn test_vietnamese_number_format() {
    assert!(has(&VI_GOOD.replace("1.200 ca", "1,200 ca"), "R05"));
    assert!(has(&VI_GOOD.replace("98,5 %", "98.5 %"), "R05"));
    assert!(!has(&VI_GOOD.replace("bản 3.0", "bản v2.4.0"), "R05"));
}

#[test]
fn test_japanese_style_mix() {
    let text = JA_GOOD.replace(
        "本試験の目的は、新バージョンの性能を確認することです。",
        "本試験の目的は性能の確認である。対象は新バージョンである。",
    );
    assert!(has(&text, "R06"));
}

#[test]
fn test_long_sentence() {
    assert!(has(&format!("{VI_GOOD}\n{}.\n", ["từ"; 46].join(" ")), "R07"));
    assert!(has(&format!("{JA_GOOD}\n{}。\n", "あ".repeat(81)), "R07"));
}

#[test]
fn test_table_without_caption() {
    assert!(has(&VI_GOOD.replace("Bảng 1. Kết quả theo nhóm ca\n", ""), "R08"));
}

#[test]
fn test_abbreviation_without_full_form() {
    assert!(has(&VI_GOOD.replace("Kiểm thử chấp nhận người dùng (UAT)", "UAT"), "R09"));
}

#[test]
fn test_json_and_unreadable() {
    let data = json(&run(VI_GOOD, &["--json"]).1);
    assert_eq!((data["lang"].as_str(), data["fail"].as_i64()), (Some("vi"), Some(0)));
    let tmp = Tmp::new();
    assert_eq!(common::run(&["report-lint", &tmp.path("no-such-file.md")]).2, 2);
}
