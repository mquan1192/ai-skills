//! Ported from `plugins/q-write/tests/test_translate.py` (class Checker), through `q write translate-check`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, json, rules};

const SRC: &str = "# 設定手順

`install.ps1` を実行します。詳細は [手順書](https://example.com/a) を参照してください。

| 項目 | 値 |
|---|---|
| A | 1 |

- 保存
- 終了

```
run --all
```
";
const GOOD: &str = "# Các bước cài đặt

Chạy `install.ps1`. Chi tiết xem [hướng dẫn](https://example.com/a).

| Mục | Giá trị |
|---|---|
| A | 1 |

- Lưu
- Kết thúc

```
run --all
```
";

fn run(source: &str, target: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let (a, b) = (tmp.write("src.md", source), tmp.write("tgt.md", target));
    let mut argv = vec!["translate-check", a.as_str(), b.as_str()];
    argv.extend_from_slice(args);
    let (out, _, code) = common::run(&argv);
    (code, out)
}

fn has(out: &str, rule: &str) -> bool {
    rules(out).contains(rule)
}

#[test]
fn test_good_translation_passes() {
    let (code, out) = run(SRC, GOOD, &["--to", "vi"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("translate_check: OK"), "{out}");
    assert!(rules(&out).is_empty(), "{out}");
}

#[test]
fn test_t01_headings() {
    let (code, out) = run(SRC, &GOOD.replace("# Các bước", "## Các bước"), &["--to", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "T01"), "{out}");
}

#[test]
fn test_t02_code_translated() {
    let (code, out) = run(SRC, &GOOD.replace("run --all", "chạy --all"), &["--to", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "T02"), "{out}");
}

#[test]
fn test_t03_table_row_lost() {
    let (code, out) = run(SRC, &GOOD.replace("| A | 1 |\n", ""), &["--to", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "T03"), "{out}");
}

#[test]
fn test_t04_link_changed() {
    let (code, out) = run(SRC, &GOOD.replace("https://example.com/a", "https://example.com/b"), &["--to", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "T04"), "{out}");
}

#[test]
fn test_t05_inline_code_translated() {
    let (code, out) = run(SRC, &GOOD.replace("`install.ps1`", "`cai-dat.ps1`"), &["--to", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "T05"), "{out}");
}

#[test]
fn test_t06_list_item_lost() {
    let (code, out) = run(SRC, &GOOD.replace("- Kết thúc\n", ""), &["--to", "vi"]);
    assert_eq!(code, 0, "list items are a CHECK, not a FAIL");
    assert!(has(&out, "T06"), "{out}");
}

#[test]
fn test_t07_source_text_left() {
    let (code, out) = run(SRC, &GOOD.replace("- Lưu", "- 保存"), &["--to", "vi"]);
    assert_eq!(code, 0);
    assert!(has(&out, "T07"), "{out}");
}

#[test]
fn test_t07_vietnamese_left_in_japanese() {
    let (_, out) = run(GOOD, &SRC.replace("- 保存", "- Lưu"), &["--to", "ja", "--from", "vi"]);
    assert!(has(&out, "T07"), "{out}");
}

#[test]
fn test_t07_not_in_code() {
    let source = "# 手順\n\n実行します。\n\n```\n保存\n```\n";
    let target = "# Các bước\n\nChạy.\n\n```\n保存\n```\n";
    let (_, out) = run(source, target, &["--to", "vi"]);
    assert!(!has(&out, "T07"), "{out}");
}

#[test]
fn test_t08_open_term() {
    let (_, out) = run(SRC, &GOOD.replace("- Kết thúc", "- [?? 終了 — cần xác nhận]"), &["--to", "vi"]);
    assert!(has(&out, "T08"), "{out}");
}

#[test]
fn test_t09_half_width_in_japanese() {
    let (_, out) = run(GOOD, &SRC.replace("実行します。", "実行します."), &["--to", "ja"]);
    assert!(has(&out, "T09"), "{out}");
}

#[test]
fn test_t10_short_target() {
    let long_src = format!("{SRC}\n{}\n", "本文です。".repeat(200));
    let (_, out) = run(&long_src, GOOD, &["--to", "vi"]);
    assert!(has(&out, "T10"), "{out}");
}

#[test]
fn test_json_output() {
    let (_, out) = run(SRC, &GOOD.replace("run --all", "x"), &["--to", "vi", "--json"]);
    let data = json(&out);
    assert_eq!(data["fail"], 1);
    assert_eq!(data["findings"][0]["rule"], "T02");
}

// ---- 4.3.0: lost paragraphs, emptied cells, Word files ----

const JA_PARA: &str = "注文の処理は担当者が確認し、翌日までに結果を記録します。";
const VI_PARA: &str = "Người phụ trách kiểm tra việc xử lý đơn hàng và ghi kết quả trước ngày hôm sau.";
const EN_PARA: &str = "The person in charge checks the order and records the result by the next day.";

/// A heading, then `n` paragraphs.
fn section(head: &str, para: &str, n: usize) -> String {
    format!("## {head}\n\n{}", format!("{para}\n\n").repeat(n))
}

#[test]
fn t11_missing_paragraphs() {
    for (para, out, to) in [(JA_PARA, VI_PARA, "vi"), (VI_PARA, JA_PARA, "ja"), (VI_PARA, EN_PARA, "en"), (EN_PARA, JA_PARA, "ja")] {
        let source = section("A", para, 20) + &section("B", para, 5);
        // half: look at it
        let (code, text) = run(&source, &(section("A", out, 10) + &section("B", out, 5)), &["--to", to]);
        assert!(code == 0 && text.contains("CHECK T11 line 1: section \"A\": paragraphs: source 20, target 10"), "{text}");
        // most of a section, or all of it
        for left in [3, 0] {
            let (code, text) = run(&source, &(section("A", out, left) + &section("B", out, 5)), &["--to", to]);
            assert!(code == 1 && text.contains("FAIL T11 line 1"), "{text}");
        }
        // the same number, one more, one joined
        for target in [
            section("A", out, 20) + &section("B", out, 5),
            section("A", out, 21) + &section("B", out, 5),
            section("A", out, 18) + &format!("{out} {out}\n\n") + &section("B", out, 5),
            section("A", out, 20) + &section("B", &format!("{out} {out}"), 2) + out,
        ] {
            let (_, text) = run(&source, &target, &["--to", to]);
            assert!(!has(&text, "T11"), "{text}");
        }
    }
    // a paragraph that became a list, and text without empty lines, are no loss
    let (_, text) = run("注意：電源を切り、線を抜き、箱を開けます。\n", "Chú ý:\n- Tắt nguồn\n- Rút dây\n- Mở hộp\n", &["--to", "vi"]);
    assert!(!has(&text, "T11"), "{text}");
    let (_, text) = run("お世話になっております。\n資料をお送りします。\n", "Chào anh,\n\nEm gửi anh tài liệu.\n", &["--to", "vi"]);
    assert!(!has(&text, "T11"), "{text}");
    // other headings: the whole file is compared
    let (_, text) = run(&section("A", JA_PARA, 12), &format!("{VI_PARA}\n"), &["--to", "vi"]);
    assert!(has(&text, "T01") && text.contains("FAIL T11: section \"(whole file)\""), "{text}");
}

#[test]
fn t11_one_lost_paragraph() {
    let en = ["The order arrives in the morning.", "The clerk checks every box twice.", "Broken goods go back at once.", "The manager signs the list."];
    let vi = ["Đơn hàng đến vào buổi sáng.", "Nhân viên kiểm từng thùng hai lần.", "Hàng hỏng được trả lại ngay.", "Quản lý ký vào danh sách."];
    let (source, to_vi) = (en.join("\n\n"), ["--to", "vi"]);
    let without = |t: &[&str], gone: usize| {
        t.iter().enumerate().filter(|(i, _)| *i != gone).map(|(_, p)| *p).collect::<Vec<_>>().join("\n\n")
    };
    for gone in 0..4 {
        let (code, text) = run(&source, &without(&vi, gone), &to_vi);
        assert!(code == 0 && text.contains("CHECK T11") && text.contains("paragraphs: source 4, target 3"), "{text}");
    }
    let (_, text) = run(&section("A", VI_PARA, 4), &section("A", JA_PARA, 3), &["--to", "ja"]);
    assert!(text.contains("CHECK T11"), "{text}");
    // joined, split, a short line joined to the next paragraph, a paragraph that became a list
    let joined = format!("{}\n\n{} {}\n\n{}", vi[0], vi[1], vi[2], vi[3]);
    let list = format!("{}\n\n- {}\n- {}\n\n{}", vi[0], vi[1], vi[2], vi[3]);
    let (greeting, answer) = (format!("Dear Anna,\n\n{source}"), format!("Chị Anna, {}", vi.join("\n\n")));
    for (s, t) in [(&source, &joined), (&joined, &source), (&source, &list), (&greeting, &answer), (&source, &vi.join("\n\n"))] {
        let (_, text) = run(s, t, &to_vi);
        assert!(!has(&text, "T11"), "{t}: {text}");
    }
}

/// Three texts of six paragraphs in vi, ja and en: `[text][language][paragraph]`.
fn texts() -> Vec<[Vec<&'static str>; 3]> {
    let all: Vec<Vec<&str>> = include_str!("data/paragraphs.txt")
        .split("# ")
        .skip(1)
        .map(|part| part.split_once('\n').unwrap().1.trim().split("\n\n").collect())
        .collect();
    assert!(all.len() == 9 && all.iter().all(|p| p.len() == 6));
    all.chunks(3).map(|c| [c[0].clone(), c[1].clone(), c[2].clone()]).collect()
}

/// Every run of `n` paragraphs of the texts, from one language to another.
fn windows(from: usize, to: usize, n: usize) -> Vec<(Vec<&'static str>, Vec<&'static str>)> {
    let cut = |t: &[Vec<&'static str>; 3], at: usize| (t[from][at..at + n].to_vec(), t[to][at..at + n].to_vec());
    texts().iter().flat_map(|t| (0..=6 - n).map(|at| cut(t, at)).collect::<Vec<_>>()).collect()
}

#[test]
fn t11_each_direction_notices_a_lost_paragraph_and_no_merge() {
    const LANGS: [&str; 3] = ["vi", "ja", "en"];
    for (from, to) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
        for (n, percent) in [(2, 65), (3, 55), (6, 50)] {
            let (mut lost, mut noticed) = (0, 0);
            for (source, good) in windows(from, to, n) {
                let alarm = |target: &[String]| {
                    let (code, out) = run(&source.join("\n\n"), &target.join("\n\n"), &["--to", LANGS[to]]);
                    assert_eq!(code, 0, "{out}");
                    has(&out, "T11")
                };
                let good: Vec<String> = good.into_iter().map(str::to_owned).collect();
                assert!(!alarm(&good));
                for i in 0..n {
                    let mut target = good.clone();
                    let gone = target.remove(i);
                    lost += 1;
                    noticed += usize::from(alarm(&target));
                    // the same paragraph, joined to the one before it
                    if i > 0 {
                        target[i - 1] += &format!(" {gone}");
                        assert!(!alarm(&target), "{target:?}");
                    }
                }
            }
            assert!(noticed * 100 >= lost * percent, "{} > {}, {n} paragraphs: {noticed} of {lost}", LANGS[from], LANGS[to]);
        }
    }
}

#[test]
fn t11_a_section_with_short_paragraphs() {
    let [vi, ja, en] = &texts()[2];
    let shut = ["Trân trọng.", "よろしくお願いします。", "Kind regards."];
    for (from, to, lang) in [(0, 1, "ja"), (0, 2, "en"), (1, 0, "vi"), (1, 2, "en"), (2, 0, "vi"), (2, 1, "ja")] {
        let all = [vi, ja, en];
        let text = |l: usize, skip: usize| {
            let kept = all[l].iter().enumerate().filter(|(i, _)| *i != skip).map(|(_, p)| *p);
            kept.chain([shut[l]]).collect::<Vec<_>>().join("\n\n")
        };
        let source = text(from, 9);
        // the longest paragraph is gone; the short last line stands alone, or on the line before it
        let (_, out) = run(&source, &text(to, 4), &["--to", lang]);
        assert!(has(&out, "T11"), "{out}");
        let joined = text(to, 9).replace(&format!("\n\n{}", shut[to]), &format!(" {}", shut[to]));
        let (_, out) = run(&source, &joined, &["--to", lang]);
        assert!(!has(&out, "T11"), "{out}");
    }
}

#[test]
fn t12_emptied_cells() {
    let source = "| 項目 | 値 | 備考 |\n|---|---|---|\n| 数量 | 10 | - |\n| 重さ | ○ |  |\n";
    let good = "| Mục | Giá trị | Ghi chú |\n|---|---|---|\n| Số lượng | 10 |  |\n| Cân nặng | ○ |  |\n";
    let (_, text) = run(source, good, &["--to", "vi"]);
    assert!(rules(&text).is_empty(), "{text}");
    let (code, text) = run(source, &good.replace("| 10 |", "|  |").replace('○', ""), &["--to", "vi"]);
    assert_eq!(code, 0);
    assert!(text.contains("CHECK T12 line 1: table 1: empty in the target, filled in the source: row 2 column 2, row 3 column 2"), "{text}");
}

#[test]
fn word_files_are_compared() {
    let d = Tmp::new();
    // Word in Japanese names the style of a heading "1", another program "Heading1"
    let paras = |n: usize, head: (&'static str, &'static str), p: &'static str| {
        let mut all = vec![head];
        all.extend(std::iter::repeat_n(("", p), n));
        all
    };
    let src = common::docx(&d, "src.docx", &paras(6, ("1", "倉庫の規定"), JA_PARA), &[&["項目", "値"], &["待ち時間", "48時間"]]);
    let good = common::docx(&d, "good.docx", &paras(6, ("Heading1", "Quy định kho"), VI_PARA), &[&["Mục", "Giá trị"], &["Thời gian chờ", "48 giờ"]]);
    let bad = common::docx(&d, "bad.docx", &paras(1, ("Heading1", "Quy định kho"), VI_PARA), &[&["Mục", "Giá trị"], &["Thời gian chờ", ""]]);
    let (out, err, code) = common::run(&["translate-check", &src, &good, "--to", "vi"]);
    assert!(code == 0 && err.is_empty() && rules(&out).is_empty() && out.contains("Word file"), "{out}{err}");
    let (out, _, code) = common::run(&["translate-check", &src, &bad, "--to", "vi"]);
    assert!(code == 1 && has(&out, "T11") && has(&out, "T12"), "{out}");
    // a Word source and a Markdown target
    let md = d.write("good.md", format!("# Quy định kho\n\n{}| Mục | `Giá trị` |\n|---|---|\n| Thời gian chờ | 48 giờ |\n", format!("{VI_PARA}\n\n").repeat(6)));
    let (out, _, code) = common::run(&["translate-check", &src, &md, "--to", "vi"]);
    assert!(code == 0 && rules(&out).is_empty(), "{out}");
}
