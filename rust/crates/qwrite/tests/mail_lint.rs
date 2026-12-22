//! Ported from `plugins/q-write/tests/test_mail.py` (class Checker), through `q write mail-lint`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, rules};

const JA_GOOD: &str = "件名：【ご確認】試験報告書の承認のお願い

株式会社サンプル 品質保証部
山田様

お世話になっております。開発部の佐藤です。

試験報告書をお送りしますので、12月20日までにご承認いただけますでしょうか。

- 試験件数: 1,200 件
- 合格率: 98.5%（前回比 +1.2%）

よろしくお願いいたします。
";
const VI_GOOD: &str = "Tiêu đề: [Cần duyệt] Báo cáo kiểm thử bản 3.0

Chào anh Nam,

Em gửi anh báo cáo kiểm thử bản 3.0 và nhờ anh duyệt trước ngày 20 tháng 12.

- Số ca: 1.200
- Tỷ lệ đạt: 98,5 %

Cảm ơn anh.
";
const EN_CHAT: &str = "The deploy moves to tomorrow 09:00. Please hold merges until then.\n";

fn run(text: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let path = tmp.write("mail.txt", text);
    let mut argv = vec!["mail-lint", path.as_str()];
    argv.extend_from_slice(args);
    let (out, _, code) = common::run(&argv);
    (code, out)
}

fn has(out: &str, rule: &str) -> bool {
    rules(out).contains(rule)
}

#[test]
fn test_good_mails_pass() {
    for (text, lang) in [(JA_GOOD, "ja"), (VI_GOOD, "vi")] {
        let (code, out) = run(text, &["--lang", lang]);
        assert_eq!(code, 0, "{out}");
        assert!(rules(&out).is_empty(), "{out}");
    }
    let (code, out) = run(EN_CHAT, &["--lang", "en", "--kind", "chat"]);
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
}

#[test]
fn test_m01_no_subject() {
    let (code, out) = run(VI_GOOD.splitn(3, '\n').nth(2).unwrap(), &["--lang", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "M01"), "{out}");
}

#[test]
fn test_m02_long_subject() {
    let text = JA_GOOD.replace("試験報告書の承認のお願い", &"試験報告書の承認のお願い".repeat(4));
    let (_, out) = run(&text, &["--lang", "ja"]);
    assert!(has(&out, "M02"), "{out}");
}

#[test]
fn test_m03_placeholder() {
    let (code, out) = run(&VI_GOOD.replace("anh Nam", "anh [Tên]"), &["--lang", "vi"]);
    assert_eq!(code, 1);
    assert!(has(&out, "M03"), "{out}");
    let (_, out) = run(&JA_GOOD.replace("山田様", "〇〇様"), &["--lang", "ja"]);
    assert!(has(&out, "M03"), "{out}");
}

#[test]
fn test_m04_m05_greeting_and_closing() {
    let text = "Subject: Report\n\nThe report is ready for review.\nIt has 12 pages.\n";
    let (_, out) = run(text, &["--lang", "en"]);
    assert!(has(&out, "M04") && has(&out, "M05"), "{out}");
}

#[test]
fn test_m06_attachment() {
    let (_, out) = run(&VI_GOOD.replace("Em gửi anh", "Em đính kèm"), &["--lang", "vi"]);
    assert!(has(&out, "M06"), "{out}");
}

#[test]
fn test_m07_exclamation() {
    let (_, out) = run(&VI_GOOD.replace("Cảm ơn anh.", "Cảm ơn anh!"), &["--lang", "vi"]);
    assert!(has(&out, "M07"), "{out}");
}

#[test]
fn test_m08_change_without_comparison() {
    let (_, out) = run(&JA_GOOD.replace("（前回比 +1.2%）", "（+1.2%）"), &["--lang", "ja"]);
    assert!(has(&out, "M08"), "{out}");
    let (_, out) = run(JA_GOOD, &["--lang", "ja"]);
    assert!(!has(&out, "M08"), "{out}");
    let (_, out) = run(&VI_GOOD.replace("- Số ca: 1.200", "- 3 ca còn lỗi"), &["--lang", "vi"]);
    assert!(!has(&out, "M08"), "a list dash is not a minus sign");
}

#[test]
fn test_m09_mixed_register() {
    let text =
        JA_GOOD.replace("よろしくお願いいたします。", "結果は良好である。課題はない。\nよろしくお願いいたします。");
    let (_, out) = run(&text, &["--lang", "ja"]);
    assert!(has(&out, "M09"), "{out}");
}

#[test]
fn test_m10_ceremonial_chat() {
    let text = "山田さん、お疲れ様です。\n確認させていただきます。何卒よろしくお願い申し上げます。\n";
    let (_, out) = run(text, &["--lang", "ja", "--kind", "chat"]);
    assert!(has(&out, "M10"), "{out}");
}

#[test]
fn test_m11_long_chat() {
    let (_, out) = run(&"Line of the chat message.\n".repeat(20), &["--lang", "en", "--kind", "chat"]);
    assert!(has(&out, "M11"), "{out}");
}

#[test]
fn test_m12_ambiguous_date() {
    let (_, out) = run(&EN_CHAT.replace("tomorrow", "12/2"), &["--lang", "en", "--kind", "chat"]);
    assert!(has(&out, "M12"), "{out}");
    let (_, out) = run(&EN_CHAT.replace("tomorrow", "25/12"), &["--lang", "en", "--kind", "chat"]);
    assert!(!has(&out, "M12"), "{out}");
}

#[test]
fn test_code_block_skipped() {
    let text = VI_GOOD.replace("Cảm ơn anh.", "```\nTODO !!\n```\nCảm ơn anh.");
    let (code, out) = run(&text, &["--lang", "vi"]);
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
}
