//! Ported from `plugins/q-write/tests/test_lint_text.py`, through `q write lint-text`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, Value, json};
use qlib::text::{nfc, nfd};

/// Codes of one text, as the Python `codes()`; `flags` stand for `plain=True` / `steps=True`.
fn codes_with(text: &str, lang: &str, flags: &[&str]) -> Vec<String> {
    let d = Tmp::new();
    let p = d.write("a.md", text);
    let mut argv = vec!["lint-text", &p, "--lang", lang, "--json"];
    argv.extend_from_slice(flags);
    let (stdout, err, _) = common::run(&argv);
    assert_eq!(err, "");
    let data = json(&stdout);
    let found = data[p.as_str()].as_array().unwrap();
    found.iter().map(|f| f["code"].as_str().unwrap().to_owned()).collect()
}

fn codes(text: &str, lang: &str) -> Vec<String> {
    codes_with(text, lang, &[])
}

fn plain(text: &str, lang: &str) -> Vec<String> {
    codes_with(text, lang, &["--plain"])
}

fn steps(text: &str, lang: &str) -> Vec<String> {
    codes_with(text, lang, &["--steps"])
}

fn has(codes: &[String], code: &str) -> bool {
    codes.iter().any(|c| c == code)
}

fn words(n: usize) -> String {
    vec!["word"; n].join(" ") + "."
}

#[test]
fn test_clean_vietnamese_text() {
    let text = "Nhóm kiểm thử chạy 48 ca, 2 ca lỗi.\nQuý khách vui lòng đăng nhập lại.\n";
    assert_eq!(codes(text, "vi"), Vec::<String>::new());
}

#[test]
fn test_nfd_is_error() {
    assert!(has(&codes(&nfd("Tiếng Việt"), "vi"), "NFC001"));
}

#[test]
fn test_tone_mark_mixing() {
    assert!(has(&codes("Hòa mạng xong, thuỷ điện chưa.", "vi"), "TONE001"));
    assert!(!has(&codes("Hòa mạng xong, thủy điện chưa, khỏe.", "vi"), "TONE001"));
    assert!(!has(&codes("Hoà mạng xong, thuỷ điện chưa, khoẻ.", "vi"), "TONE001"));
}

#[test]
fn test_qu_is_not_new_style() {
    // "quý", "quỳ": u belongs to the consonant "qu", so this is not the new style
    assert!(!has(&codes("Quý khách quỳ xuống, hòa bình.", "vi"), "TONE001"));
}

#[test]
fn test_dash_outside_code_only() {
    assert!(has(&codes("Bản cập nhật — đã xong — chạy tốt.", "vi"), "DASH001"));
    assert!(!has(&codes("```\na — b\n```\nChạy `a -- b` xong.\nKhoảng 5–10 giây.", "vi"), "DASH001"));
}

#[test]
fn test_ai_phrases_per_language() {
    assert!(has(&codes("Không chỉ nhanh mà còn rẻ.", "vi"), "AIW001"));
    assert!(has(&codes("Let's dive in. This is a testament to the team.", "en"), "AIW001"));
    assert!(has(&codes("これは技術ではなく文化の問題だ。", "ja"), "AIW001"));
    assert!(!has(&codes("The team ran 48 cases.", "en"), "AIW001"));
}

#[test]
fn test_bold_label_list() {
    let text = "- **Hiệu năng:** nhanh hơn\n- **Bảo mật:** mã hóa\n- **Giao diện:** mới\n";
    assert!(has(&codes(text, "vi"), "BOLD001"));
    assert!(!has(&codes("- **Hiệu năng:** nhanh hơn\n- Bảo mật tốt\n", "vi"), "BOLD001"));
}

#[test]
fn test_sentence_length_only_with_plain() {
    let long = words(30);
    assert!(!has(&codes(&long, "en"), "LEN001"));
    assert!(has(&plain(&long, "en"), "LEN001"));
}

#[test]
fn test_cli_exit_codes_and_fix_nfc() {
    let d = Tmp::new();
    let p = d.write("a.md", nfd("Tiếng Việt — có gạch."));
    assert_eq!(common::run(&["lint-text", &p, "--lang", "vi"]).2, 1);
    assert_eq!(common::run(&["lint-text", &p, "--lang", "vi", "--fix-nfc"]).2, 0);
    let text = std::fs::read_to_string(&p).unwrap();
    assert_eq!(text, nfc(&text));
    let (stdout, _, code) = common::run(&["lint-text", &p, "--lang", "vi", "--strict", "--json"]);
    assert_eq!(code, 1);
    let data: Value = json(&stdout);
    assert_eq!(data[p.as_str()][0]["code"], "DASH001");
}

#[test]
fn test_dash_exemptions() {
    for text in [
        "Khoảng 5 – 10 giây.",
        "Dịch Nhật – Việt – Anh.",
        "Xưng hô em – anh/chị.",
        "| --- | --- |",
        "<!-- a — b -->",
        "Đoạn văn.\n\n    a — b\n",
        "~~~~\n```\na — b\n~~~~\nXong.",
    ] {
        assert!(!has(&codes(text, "vi"), "DASH001"), "{text:?}");
    }
    assert!(has(&codes("Hệ thống chạy ổn định ― nhóm đã kiểm.", "vi"), "DASH001"));
    assert!(has(&codes("Bản cập nhật đã xong – nhóm vận hành sẽ theo dõi thêm.", "vi"), "DASH001"));
}

#[test]
fn test_fence_closes_only_on_same_char() {
    assert!(has(&codes("```\ncode\n```\nBản cập nhật — đã xong.", "vi"), "DASH001"));
    assert!(!has(&codes("````\n```\na — b\n````\n", "vi"), "DASH001"));
}

#[test]
fn test_ai_phrase_precision() {
    assert!(has(&codes("Đây không phải lỗi mà là tính năng.", "vi"), "AIW001"));
    assert!(!has(&codes("Danh sách câu hỏi hay gặp về đăng nhập.", "vi"), "AIW001"));
    assert!(has(&codes("Câu hỏi rất hay!", "vi"), "AIW001"));
    assert!(!has(&codes("この機能は必要不可欠です。手動ではなく自動で実行します。", "ja"), "AIW001"));
}

#[test]
fn test_bold_label_needs_colon() {
    let text = "- **Hiệu năng** nhanh hơn\n- **Bảo mật** mã hóa\n- **Giao diện** mới\n";
    assert!(!has(&codes(text, "vi"), "BOLD001"));
    assert!(has(&codes("- **A**: x\n- **B**: y\n- **C**: z\n", "vi"), "BOLD001"));
}

#[test]
fn test_procedure_steps_use_20_words() {
    let step = format!("1. {}", words(22));
    let desc = words(22);
    assert!(has(&plain(&step, "en"), "LEN001"));
    assert!(!has(&plain(&desc, "en"), "LEN001"));
}

#[test]
fn test_pronoun_mix() {
    assert!(has(&codes("Quý khách vui lòng đăng nhập. Sau đó bạn chọn gói.", "vi"), "PRON001"));
    assert!(!has(&codes("Quý khách vui lòng đăng nhập.", "vi"), "PRON001"));
}

#[test]
fn test_fix_nfc_keeps_bom_and_crlf() {
    let d = Tmp::new();
    let raw = format!("\u{feff}{}", nfd("Dòng một\r\nDòng hai\r\n"));
    let p = d.write("b.md", raw.as_bytes());
    assert_eq!(common::run(&["lint-text", &p, "--lang", "vi", "--fix-nfc"]).2, 0);
    let data = std::fs::read(&p).unwrap();
    assert!(data.starts_with(b"\xef\xbb\xbf"));
    assert_eq!(data.windows(2).filter(|w| *w == b"\r\n").count(), 2);
    assert_eq!(std::str::from_utf8(&data[3..]).unwrap(), nfc("Dòng một\r\nDòng hai\r\n"));
}

#[test]
fn test_step_rules_only_with_steps() {
    let text = "1. Mở file cấu hình rồi chạy lệnh cài.\nXem [tại đây](a.md).\n";
    assert!(!codes(text, "vi").iter().any(|c| c.starts_with("STEP")));
    assert!(has(&steps(text, "vi"), "STEP001"));
}

#[test]
fn test_step_two_actions() {
    assert!(has(&steps("1. Mở file cấu hình rồi chạy lệnh cài.", "vi"), "STEP001"));
    assert!(has(&steps("2) Open the file and run the installer.", "en"), "STEP001"));
    assert!(has(&steps("1. 設定ファイルを開き、インストーラーを実行します。", "ja"), "STEP001"));
    assert!(!has(&steps("1. Mở file cấu hình.\n2. Chạy lệnh cài.", "vi"), "STEP001"));
    // not a numbered step: not reported
    assert!(!has(&steps("Nhóm mở file rồi chạy lệnh.", "vi"), "STEP001"));
}

#[test]
fn test_step_condition_first() {
    assert!(has(&steps("1. Chạy lại lệnh nếu build lỗi.", "vi"), "STEP002"));
    assert!(has(&steps("1. Run it again if the build fails.", "en"), "STEP002"));
    assert!(!has(&steps("1. Nếu build lỗi, chạy lại lệnh.", "vi"), "STEP002"));
    assert!(!has(&steps("1. **If the build fails**, run it again.", "en"), "STEP002"));
    assert!(!has(&steps("1. ビルドが失敗した場合は再実行します。", "ja"), "STEP002"));
}

#[test]
fn test_step_before_and_after_are_order_not_condition() {
    // "trước khi" / "sau khi" state the order, as "before" / "after" do in English
    assert!(!has(&steps("1. Sao lưu thư mục trước khi nâng cấp.", "vi"), "STEP002"));
    assert!(!has(&steps("1. Khởi động lại máy sau khi cài xong.", "vi"), "STEP002"));
    assert!(!has(&steps("1. Back up the folder before you upgrade.", "en"), "STEP002"));
    assert!(has(&steps("1. Chạy lại lệnh khi build lỗi.", "vi"), "STEP002"));
    assert!(has(&steps("1. Sao lưu trước khi nâng cấp nếu có dữ liệu.", "vi"), "STEP002"));
}

#[test]
fn test_step_vague_links_and_screen_directions() {
    assert!(has(&steps("Xem [tại đây](a.md).", "vi"), "STEP003"));
    assert!(has(&steps("Details: [click here](x). See above.", "en"), "STEP003"));
    assert!(has(&steps("[こちら](x)を参照してください。", "ja"), "STEP003"));
    assert!(!has(&steps("Xem [hướng dẫn cài đặt](a.md).", "vi"), "STEP003"));
    assert!(has(&steps("Bấm nút bên phải.", "vi"), "STEP004"));
    assert!(has(&steps("Click the button on the right.", "en"), "STEP004"));
    assert!(has(&steps("右側のボタンを押します。", "ja"), "STEP004"));
    assert!(!has(&steps("Bấm nút **Lưu**.", "vi"), "STEP004"));
    assert!(!has(&steps("```\non the right\n```\n", "en"), "STEP004"));
}

#[test]
fn test_step_rules_are_warnings_cli() {
    let d = Tmp::new();
    let p = d.write("guide.md", "1. Mở file rồi chạy lệnh.\n");
    assert_eq!(common::run(&["lint-text", &p, "--lang", "vi", "--steps"]).2, 0);
    assert_eq!(common::run(&["lint-text", &p, "--lang", "vi", "--steps", "--strict"]).2, 1);
    assert_eq!(common::run(&["lint-text", &p, "--lang", "vi", "--strict"]).2, 0);
}

#[test]
fn test_missing_file_is_usage_error() {
    assert_eq!(common::run(&["lint-text", "/khong/co/file.md", "--lang", "vi"]).2, 2);
}
