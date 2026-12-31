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
fn test_vietnamese_thousands_with_a_unit() {
    let vi = |number: &str| VI_GOOD.replace("98,5 %", number);
    // the point separates thousands: right in Vietnamese
    for good in ["1.200 triệu", "12.500 tỷ", "999.999 đồng", "1.200.000 đồng", "1.250,5 kg", "3,5 triệu", "1.200 ms"] {
        assert!(!has(&vi(good), "R05"), "{good}");
    }
    // no such reading: English decimals or thousands
    for bad in ["1,200.5 triệu", "1,200 triệu", "3.5 triệu", "3.50 %", "0.125 giây", "1234.567 kg", "1200.500 kg", "1.2000 kg"] {
        assert!(has(&vi(bad), "R05"), "{bad}");
    }
    // both styles in one text: the English one is reported
    let mixed = run(&vi("3,5 % của 1.200 triệu và 3.5 %"), &[]).1;
    assert!(mixed.contains("'3.5 %'") && !mixed.contains("'1.200 triệu'"), "{mixed}");
    // the rule is for Vietnamese only
    let ja = JA_GOOD.replace("全 1,200 件", "全 1,200.5 kg、3.5 % の");
    assert!(!has(&ja, "R05"));
    let en = "# Test report\n\n## Summary\nThe run used 1,200.5 kg, 3.5 % more than 1.200 kg.\n";
    assert!(!has(en, "R05"));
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
fn test_long_heading() {
    for (good, long, short) in [
        (VI_GOOD, "Chi phí nước uống có thể giảm khoảng 20 triệu đồng một tháng", "Chi phí: có thể giảm khoảng 20 triệu/tháng"),
        (JA_GOOD, "倉庫の在庫差異は新しい手順の導入後に大幅に減少したことが確認できた", "在庫差異：4.4%に減少"),
    ] {
        assert!(has(&format!("{good}\n## {long}\n"), "R11"), "{long}");
        assert!(!has(&format!("{good}\n## {short}\n"), "R11"), "{short}");
    }
    // a section number is not counted
    assert!(!has(&format!("{VI_GOOD}\n## 9. Một hai ba bốn năm sáu bảy tám chín mười\n"), "R11"));
    let title = format!("# {}\n\n## Tóm tắt\n\nĐạt.\n", ["từ"; 14].join(" "));
    assert!(!has(&title, "R11"), "the title of the file is not a section");
    let section = format!("Bản nháp.\n\n## {}\n\nĐạt.\n", ["từ"; 14].join(" "));
    assert!(has(&section, "R11"), "a first heading of level 2 is a section");
    let link = format!("{JA_GOOD}\n## [在庫差異：4.4%に減少](https://example.com/a/long/address/of/a/page)\n");
    assert!(!has(&link, "R11"), "the address of a link is not read");
}

#[test]
fn test_brief_opens_with_the_finding() {
    let brief = |first: &str| {
        let text = format!("# Đề nghị lắp máy lọc nước\n\n{first}## Chi phí: thấp hơn nước bình\n\nTiền nước giảm.\n");
        run(&text, &["--lang", "vi", "--type", "brief"]).1
    };
    assert!(!brief("Đề nghị duyệt 65 triệu đồng để lắp máy lọc nước trong tháng 1.\n\n").contains("R02"));
    assert!(brief("").contains("R02"));
    assert!(brief("Ngày 5/1/2027\n\n").contains("R02"), "a date is no finding");
}

#[test]
fn test_enumeration_in_a_sentence() {
    for bad in [
        "Còn ba việc: (1) đặt phòng, (2) in tài liệu, (3) gọi khách.",
        "Còn ba việc: a) đặt phòng, b) in tài liệu, c) gọi khách.",
        "Kho A lệch 12 mã; kho B lệch 7 mã; kho C không lệch.",
        "Cần 1) thuê kho, 2) thêm tài xế, 3) duyệt ngân sách.",
        "Còn đ) thuê kho, e) thêm xe, g) duyệt tiền.",
        "Cần (i) thuê kho, (ii) thêm xe và (iii) duyệt tiền.",
        "Khảo sát có 80 người trả lời, trong đó 52 người đồng ý, 17 người lo về nước và 11 người không có ý kiến.",
        "Of 80 people asked, 52 agreed, 17 worried about the water and 11 had no view.",
    ] {
        assert!(has(&format!("{VI_GOOD}\n{bad}\n"), "R12"), "{bad}");
    }
    for bad in [
        "残りは①予約、②印刷、③連絡です。",
        "必要なものは1）倉庫、2）運転手、3）予算です。",
        "80人のうち、賛成は52人、水質が心配は17人、未回答は11人でした。",
    ] {
        assert!(has(&format!("{JA_GOOD}\n{bad}\n"), "R12"), "{bad}");
    }
    assert!(!has(&format!("{JA_GOOD}\n図1の①、②、③は同じ部品です。\n"), "R12"));
    for ok in [
        "- Kho A: lệch 12 mã; đã đếm lại; đã sửa.",
        "| a; b; c; d |",
        "Kho A lệch 12 mã; kho B không lệch.",
        "Mẫu thử của phòng (A) và phòng (B) đều đạt.",
        "Còn hai việc: (1) đặt phòng, (2) in tài liệu.",
        "Sections 3(a), 3(b) and 4(c) of the lease stay in force.",
        "Theo điểm a) khoản 1, điểm b) khoản 2 và điểm c) khoản 3 thì được miễn.",
        "This was seen before (Smith 2019; Tran 2020; Lee 2021).",
        "A&nbsp;1, B&nbsp;2 and C&nbsp;3 are the same.",
        "Điện dùng giảm từ 5.480 xuống 3.120 kWh, tức 43%, sau 6 tháng.",
        "The trial ran from 5 October 2026 to 27 November 2026 with 14 of 40 agents, two sites and one tool.",
    ] {
        assert!(!has(&format!("{VI_GOOD}\n{ok}\n"), "R12"), "{ok}");
    }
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
