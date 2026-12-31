//! `q write length-check`: length of a passage, time of a script, and what a voice cannot say.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, json, rules_after_summary as rules};

fn run(text: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let path = tmp.write("text.md", text);
    let mut argv = vec!["length-check", path.as_str()];
    argv.extend_from_slice(args);
    let (out, _, code) = common::run(&argv);
    (code, out)
}

fn words(n: usize) -> String {
    vec!["word"; n].join(" ") + "."
}

#[test]
fn test_count_only() {
    let (code, out) = run("Kho A và kho B đã kiểm xong.", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("length_check: 8 words"), "{out}");
    assert!(out.contains("(lang vi)"), "{out}");
}

#[test]
fn test_target_within_a_tenth() {
    for (n, code, rule) in [(60, 0, ""), (66, 0, ""), (54, 0, ""), (67, 1, "N01"), (53, 0, "N02")] {
        let (got, out) = run(&words(n), &["--lang", "en", "--target", "60"]);
        assert_eq!(got, code, "{n}: {out}");
        assert_eq!(rules(&out).into_iter().collect::<Vec<_>>().join(","), rule, "{n}: {out}");
    }
}

#[test]
fn test_japanese_counts_characters_with_punctuation() {
    let v = json(&run("在庫の棚卸が、完了しました。", &["--json"]).1);
    assert_eq!(v["size"].as_i64(), Some(14));
    assert_eq!(v["unit"].as_str(), Some("characters"));
}

#[test]
fn test_time_of_a_script() {
    // 130 words a minute in English
    let (code, out) = run(&words(130), &["--lang", "en", "--seconds", "60"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("about 60 s spoken"), "{out}");
    assert_eq!(run(&words(150), &["--lang", "en", "--minutes", "1"]).0, 1);
    let (code, out) = run(&words(80), &["--lang", "en", "--minutes", "1"]);
    assert_eq!(code, 0, "{out}");
    assert!(rules(&out).contains("N02"), "{out}");
}

#[test]
fn test_numbers_are_timed_as_spoken() {
    let v = json(&run("Kho có 4.820 mã.", &["--lang", "vi", "--spoken", "--json"]).1);
    assert_eq!(v["size"].as_i64(), Some(4));
    // nine syllables at 150 a minute
    assert_eq!(v["seconds_spoken"].as_f64(), Some(4.0));
}

#[test]
fn test_headings_directions_and_notes_are_not_counted() {
    let text = "# Lời nói\n\n**Mở đầu (30 giây)**\n\n> Xin chào anh chị. [dừng]\n\n---\n\nGhi chú cho người viết: kiểm lại số.\n";
    let (_, out) = run(text, &["--lang", "vi", "--spoken"]);
    assert!(out.starts_with("length_check: 4 words"), "{out}");
    assert!(rules(&out).is_empty(), "{out}");
    let (_, out) = run("---\n\nXin chào anh chị.\n\n---\n\nghi chú", &["--lang", "vi", "--spoken"]);
    assert!(out.starts_with("length_check: 4 words"), "{out}");
}

#[test]
fn test_forms_that_cannot_be_said() {
    for bad in ["Xong 34/52 việc.", "Nhờ anh/chị gọi giúp.", "Kho B (hàng nhỏ) bị lệch.", "Thời gian 9 → 6 giờ."] {
        let (code, out) = run(bad, &["--lang", "vi", "--spoken"]);
        assert_eq!(code, 0, "a hint, not a failure: {out}");
        assert!(rules(&out).contains("N03"), "{bad}: {out}");
        assert!(!rules(&run(bad, &["--lang", "vi"]).1).contains("N03"), "a passage may hold it: {bad}");
    }
    for good in ["Xong 34 trên 52 việc.", "Xem ở https://example.com/a/b nhé."] {
        assert!(!rules(&run(good, &["--lang", "vi", "--spoken"]).1).contains("N03"), "{good}");
    }
}

#[test]
fn test_lists_long_sentences_and_many_numbers() {
    let (_, out) = run("- Kho A xong\n- Kho B xong\n", &["--lang", "vi", "--spoken"]);
    assert!(rules(&out).contains("N04"), "{out}");
    assert!(rules(&run(&words(26), &["--lang", "en", "--spoken"]).1).contains("N05"));
    assert!(!rules(&run(&words(25), &["--lang", "en", "--spoken"]).1).contains("N05"));
    let dense = "It fell from 9.2 to 6.8 hours, and from 9.4 to 8.7 elsewhere.";
    assert!(rules(&run(dense, &["--lang", "en", "--spoken"]).1).contains("N06"));
    let dated = "The trial ran from 5 October 2026 to 27 November 2026 with 14 of 40 agents.";
    assert!(rules(&run(dated, &["--lang", "en", "--spoken"]).1).contains("N06"));
    let fine = "The trial ran from 5 October 2026 to 27 November 2026 with 14 agents.";
    assert!(!rules(&run(fine, &["--lang", "en", "--spoken"]).1).contains("N06"));
}

#[test]
fn test_long_findings_are_cut() {
    let text = "Xong 1/2 việc. ".repeat(9);
    let (_, out) = run(&text, &["--lang", "vi", "--spoken"]);
    assert_eq!(out.lines().filter(|l| l.starts_with("CHECK N03")).count(), 6, "{out}");
    assert!(out.contains("and 4 more"), "{out}");
}

#[test]
fn test_bad_use() {
    assert_eq!(run("a b c", &["--target", "0"]).0, 2);
    assert_eq!(run("a b c", &["--seconds", "x"]).0, 2);
    assert_eq!(run("a b c", &["--seconds", "30", "--minutes", "1"]).0, 2);
    assert_eq!(common::run(&["length-check", "no-such-file.md"]).2, 2);
    let (code, out) = run("# Only a heading\n", &["--target", "60"]);
    assert_eq!(code, 1, "{out}");
    assert!(rules(&out).contains("N00"), "{out}");
}

const LINE: &str = "Hôm nay kho A đã kiểm xong và mọi số liệu đều khớp với sổ của bộ phận.";

#[test]
fn test_front_matter_and_rules_do_not_hide_the_text() {
    for head in ["---\ntitle: Bao cao\nauthor: An\n---\n\n", "Báo cáo kho\n---\n\n", "Báo cáo kho\n===\n"] {
        let (_, out) = run(&format!("{head}{LINE}"), &[]);
        assert!(out.starts_with("length_check: 18 words"), "{head}: {out}");
    }
    let two = "Para one is here.\n\n---\n\nPara two is here too and long.";
    assert!(run(two, &[]).1.starts_with("length_check: 11 words"), "a rule in a passage ends nothing");
    let (_, out) = run(two, &["--spoken"]);
    assert!(out.starts_with("length_check: 4 words"), "{out}");
    assert!(out.contains("not counted: 7 words after the line ---"), "{out}");
    assert_eq!(json(&run(two, &["--spoken", "--json"]).1)["notes_not_counted"].as_i64(), Some(7));
}

#[test]
fn test_a_name_in_another_language_does_not_decide() {
    for (text, lang) in [
        ("Hôm qua đoàn khách của 株式会社サンプル製作所 đã đến thăm nhà máy và xem dây chuyền mới trong hai giờ.", "vi"),
        ("Team dùng Docker để build image rồi push lên registry.", "vi"),
        ("本日は晴れです。", "ja"),
        ("GitHub ActionsでRust 1.100のbuildをcacheする", "ja"),
        ("The visit was led by Nguyễn Thị Ánh Tuyết and Đặng Văn Hiệu of the Hải Phòng plant in 2026.", "en"),
    ] {
        let (_, out) = run(text, &[]);
        assert!(out.contains(&format!("(lang {lang})")), "{text}: {out}");
    }
}

#[test]
fn test_what_a_voice_meets() {
    let spoken = |text: &str| run(text, &["--spoken"]).1;
    // a time of the day is one thing to remember
    assert!(!rules(&spoken("会議は10時30分から11時45分までです。")).contains("N06"));
    assert!(!rules(&spoken("Cuộc họp từ 9:30 đến 11:45 ở phòng 3.")).contains("N06"));
    for bad in ["会議は10時～11時です。", "担当は山田／佐藤です。", "It takes 5–7 days.", "The plan for 2025-2026 is ready."] {
        assert!(rules(&spoken(bad)).contains("N03"), "{bad}");
    }
    assert!(!rules(&spoken("Call 03-1234-5678 today.")).contains("N03"));
    assert!(rules(&spoken("・倉庫の確認が終わりました\n・在庫も確認しました")).contains("N04"));
    // lines wrapped by hand are one sentence
    let long = words(26).replacen("word word word ", "word word\nword ", 1);
    assert!(rules(&spoken(&long)).contains("N05"));
}

#[test]
fn test_bold_sentences_and_link_texts_count() {
    let (_, out) = run("**Kính thưa giám đốc, tôi xin đề nghị duyệt 65 triệu đồng.**\n\nXin cảm ơn.", &["--spoken"]);
    assert!(out.starts_with("length_check: 15 words"), "{out}");
    let (_, out) = run("Xem [bảng số liệu](https://a.example/c) ở trang hai. [dừng]", &["--spoken"]);
    assert!(out.starts_with("length_check: 7 words"), "{out}");
}
