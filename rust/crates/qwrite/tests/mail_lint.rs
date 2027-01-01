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

// ---- 4.3.0: weekdays, signatures ----

const NOW: &str = "2026-12-31";

#[test]
fn m13_weekday_that_does_not_fit_the_date() {
    // 7 January 2027 is a Thursday
    for (lang, good) in [
        ("vi", "Nhờ chị xác nhận trước 17:00 thứ Năm, 07/01/2027."),
        ("vi", "Nhờ chị xác nhận trước thứ 5 ngày 7/1."),
        ("vi", "Họp ngày 7 tháng 1 năm 2027 (thứ Năm)."),
        ("ja", "1月7日（木）までにお知らせください。"),
        ("ja", "2027年1月7日（木曜日）までにお知らせください。"),
        ("ja", "1/7（木）に伺います。"),
        ("en", "Could you reply by Thursday, 7 January 2027?"),
        ("en", "Could you reply by Thu, January 7?"),
        ("en", "The review is on 2027-01-07 (Thu)."),
        // no weekday, not a date, a day two months ago
        ("vi", "Nhờ chị xác nhận trước 07/01/2027. Đã xong 3/4 việc."),
        ("ja", "1月7日の月次報告です。"),
        ("ja", "10月4日（日）にお会いしました。"),
        ("vi", "> Thứ Sáu, 07/01/2027 nhé"),
    ] {
        let (_, out) = run(good, &["--lang", lang, "--kind", "chat", "--now", NOW]);
        assert!(!has(&out, "M13"), "{good}: {out}");
    }
    for (lang, bad, want) in [
        ("vi", "Nhờ chị xác nhận trước 17:00 thứ Sáu, 07/01/2027.", "07/01/2027 is a Thursday, the text says Friday"),
        ("vi", "Nhờ chị xác nhận trước thứ Sáu ngày 7/1.", "7/1 is a Thursday in 2027, the text says Friday"),
        ("ja", "1月7日（金）までにお知らせください。", "1月7日 is a Thursday in 2027, the text says Friday"),
        ("ja", "2027年1月7日（金）までに", "2027年1月7日 is a Thursday, the text says Friday"),
        ("en", "Reply by Friday, 7 January 2027, please.", "7 January 2027 is a Thursday, the text says Friday"),
        ("en", "Reply by January 7 (Fri), please.", "January 7 is a Thursday in 2027, the text says Friday"),
        ("en", "The date is 2027-02-30.", "no such date: 2027-02-30"),
    ] {
        let (code, out) = run(bad, &["--lang", lang, "--kind", "chat", "--now", NOW]);
        assert!(code == 0 && out.contains(&format!("CHECK M13 line 1: {want}")), "{bad}: {out}");
        assert_eq!(out.matches("M13").count(), 1, "{out}");
    }
}

#[test]
fn m13_in_a_list_a_weekday_belongs_to_its_own_date() {
    let m13 = |lang: &str, text: &str| {
        let (_, out) = run(text, &["--lang", lang, "--kind", "chat", "--now", NOW]);
        out.lines().filter(|l| l.contains("M13")).map(str::to_owned).collect::<Vec<_>>()
    };
    // 8 January 2027 is a Friday, 11 January a Monday
    for (lang, good) in [
        ("vi", "Lịch: thứ Sáu 8/1, thứ Hai 11/1."),
        ("vi", "Lịch: thứ Sáu 08/01/2027, thứ Hai 11/01/2027."),
        ("vi", "Lịch: Thứ Sáu, 8/1, Thứ Hai, 11/1."),
        ("vi", "Lịch: 8/1 thứ Sáu, 11/1 thứ Hai."),
        ("vi", "Lịch: 8/1 thứ Sáu, 11/1 họp."),
        ("vi", "Lịch: 8/1, thứ Sáu, 11/1, thứ Hai."),
        ("vi", "Lịch: 8/1 (thứ Sáu), 11/1 (thứ Hai)."),
        ("vi", "Thứ nhất, đã hoàn thành 3/4, thứ hai là phần kho."),
        ("vi", "Thứ nhất là kho; thứ hai, 3/4 số đơn đã xong."),
        ("ja", "1/8（金）、1/11（月）に伺います。"),
        ("ja", "1月8日金曜、1月11日月曜に伺います。"),
        ("ja", "1月11日（月・祝）は休みです。"),
        ("en", "We meet Friday 8 January, Monday 11 January."),
        ("en", "We meet Friday, 8 January 2027, Monday, 11 January 2027."),
        ("en", "We meet January 8, Friday, and January 11, Monday."),
        // a range of weekdays, 4 January (Monday) to 8 January
        ("vi", "Nghỉ từ thứ Hai đến thứ Sáu (4/1-8/1)."),
        ("vi", "Nghỉ từ thứ Hai đến thứ Sáu 4/1 - 8/1."),
        ("vi", "Nghỉ từ sáng thứ 2 đến hết thứ 6, 04/01/2027 đến 08/01/2027."),
        ("vi", "Nghỉ 4/1 - 8/1 (thứ Hai đến thứ Sáu)."),
        ("vi", "Nghỉ từ thứ Hai 4/1 đến thứ Sáu 8/1."),
        ("vi", "Họp thứ Hai và thứ Sáu (4/1 và 8/1)."),
        ("ja", "1/4〜1/8（月曜〜金曜）は休みです。"),
        ("ja", "1月4日〜8日（月〜金）は休みです。"),
        ("ja", "1月4日〜1月8日（月曜日から金曜日）は休みです。"),
        ("en", "Closed Mon-Fri, Jan 4-8."),
        ("en", "Closed Mon, Wed and Fri, Jan 4, 6 and 8."),
        ("en", "Open Saturday and Sunday, January 9 and 10."),
        ("en", "Closed Monday to Friday, 4 January to 8 January."),
        ("en", "Closed January 4 to January 8 (Monday to Friday)."),
        // "second", "third"
        ("vi", "Lần thứ hai 3/4 số đơn bị trả."),
        ("vi", "Trong báo cáo thứ ba 5/10 điểm đã sửa."),
        ("vi", "Ở vòng thứ tư 1/2 nhóm đã xong."),
        ("vi", "Thứ Ba, 5/10 điểm đã sửa."),
        // the next day of the same month
        ("ja", "1月8日(金)〜11日(月)は休みです。"),
        ("ja", "1月4日（月）、5日（火）、6日（水）に伺います。"),
        ("ja", "12月30日（水）〜2日（土）は休みです。"),
        ("ja", "2026年12月30日（水）から2日（土）まで休みです。"),
        ("ja", "1月8日（金）から12日間（月をまたぎます）休みです。"),
        ("vi", "Họp thứ Tư tuần sau, 6/1."),
        ("en", "We meet Friday the 8th of January, Monday the 11th of January."),
    ] {
        assert!(m13(lang, good).is_empty(), "{good}: {:?}", m13(lang, good));
    }
    for (lang, bad, wrong) in [
        ("vi", "Lịch: thứ Sáu 8/1, thứ Ba 11/1.", "11/1 is a Monday"),
        ("vi", "Lịch: thứ Năm 8/1, thứ Hai 11/1.", "8/1 is a Friday"),
        ("vi", "Lịch: 8/1 thứ Năm, 11/1 thứ Hai.", "8/1 is a Friday"),
        ("vi", "Họp ngày 11/1, Thứ Ba nhé.", "11/1 is a Monday"),
        ("vi", "Họp ngày 11/1, thứ ba.", "11/1 is a Monday"),
        ("ja", "1月11日（火・祝）は休みです。", "1月11日 is a Monday"),
        ("ja", "1月11日（火祝）は休みです。", "1月11日 is a Monday"),
        ("en", "We meet Friday 8 January, Tuesday 11 January.", "11 January is a Monday"),
        ("vi", "Nghỉ từ thứ Hai đến thứ Sáu (5/1-9/1).", "5/1 is a Tuesday in 2027, the text says Monday and Friday"),
        ("vi", "Nghỉ từ thứ Hai 5/1 đến thứ Sáu 8/1.", "5/1 is a Tuesday"),
        ("vi", "Nghỉ 4/1 - 9/1 (thứ Hai đến thứ Sáu).", "9/1 is a Saturday"),
        ("en", "Closed Mon-Fri, Jan 5-9.", "Jan 5 is a Tuesday"),
        ("vi", "Họp thứ hai 5/1 lúc 9h.", "5/1 is a Tuesday"),
        ("vi", "Họp sáng thứ hai 5/1.", "5/1 is a Tuesday"),
        ("ja", "1月8日(金)〜12日(月)は休みです。", "12日 is a Tuesday in 2027, the text says Monday"),
        ("ja", "1月4日（月）、5日（火）、6日（木）に伺います。", "6日 is a Wednesday"),
        ("ja", "2026年12月30日（水）から2日（日）まで休みです。", "2日 is a Wednesday"),
        ("vi", "Họp thứ Tư tuần sau, 7/1.", "7/1 is a Thursday"),
        ("vi", "Họp thứ Tư tuần sau (7/1).", "7/1 is a Thursday"),
        ("en", "We meet Friday the 9th of January.", "9th of January is a Saturday"),
    ] {
        let found = m13(lang, bad);
        assert!(found.len() == 1 && found.iter().all(|l| l.contains(wrong)), "{bad}: {found:?}");
    }
}

#[test]
fn m13_a_date_without_a_year_is_of_the_nearest_year() {
    // 8 January: Thursday in 2026, Friday in 2027
    for (now, text, alarm) in [
        ("2026-12-31", "Họp ngày 8/1 (thứ Năm).", true),
        ("2026-12-31", "Họp ngày 8/1 (thứ Sáu).", false),
        ("2027-01-05", "Họp ngày 8/1 (thứ Năm).", true),
        ("2026-02-05", "Đã họp ngày 8/1 (thứ Năm).", false),
        ("2026-02-05", "Đã họp ngày 8/1 (thứ Sáu).", true),
        // 31 December 2025 was a Wednesday
        ("2026-01-05", "Đã họp ngày 31/12 (thứ Tư).", false),
        // half a year away: last January or the next one
        ("2026-07-10", "Họp ngày 8/1 (thứ Năm).", false),
        ("2026-07-10", "Họp ngày 8/1 (thứ Sáu).", false),
        ("2026-07-10", "Họp ngày 8/1 (thứ Tư).", true),
    ] {
        let (_, out) = run(text, &["--lang", "vi", "--kind", "chat", "--now", now]);
        assert_eq!(has(&out, "M13"), alarm, "{now} {text}: {out}");
    }
    let (_, out) = run("1/8（木）に伺います。", &["--lang", "ja", "--kind", "chat", "--now", NOW]);
    assert!(out.contains("1/8 is a Friday in 2027, the text says Thursday"), "{out}");
}

#[test]
fn a_long_signature_does_not_hide_the_closing_line() {
    let vi = VI_GOOD.replace("anh Nam,", "anh Nam ạ,").replace("Cảm ơn anh.", "Kính thư,")
        + "Nguyễn Văn An\nPhòng Hành chính\nĐiện thoại: 024 0000 0000\nĐịa chỉ: 12 phố Ví Dụ\nEmail: an(at)example.com\n";
    let vi2 = VI_GOOD.to_owned() + "Quang\n-- \nNguyễn Quang\nPhòng Kỹ thuật, Công ty Ví Dụ\nĐT: 0900 000 000\nquang(at)example.com\nwww.example.com\n";
    let ja = JA_GOOD.to_owned() + "\n株式会社テスト物流\n佐藤\nTEL: 03-0000-0000\nMail: sato(at)example.com\n住所：東京都\n";
    let en = "Subject: Report\n\nHi Anna,\n\nThe report is ready.\n\nThanks,\nQuang Le\nExample Co., Ltd.\nEngineering\n12 Example Street\nquang(at)example.com\n+00 000 0000\n";
    for (text, lang) in [(vi.as_str(), "vi"), (&vi2, "vi"), (&ja, "ja"), (en, "en")] {
        let (_, out) = run(&text.replace("(at)", "@"), &["--lang", lang]);
        assert!(!has(&out, "M05"), "{out}");
    }
    // thanks at the start of the mail are no closing line, with or without a signature
    let body = "Tiêu đề: Báo cáo\n\nChào anh Nam,\n\nCảm ơn anh đã gửi số liệu.\nEm đã kiểm tra lại toàn bộ số liệu của tuần này.\n- Kho Bắc: đủ\n- Kho Nam: đủ\n- Kho Đông: đủ\n";
    for tail in ["", "Nguyễn Văn An\nPhòng Hành chính\nĐiện thoại: 024 0000 0000\nEmail: an(at)example.com\n"] {
        let (_, out) = run(&(body.to_owned() + tail).replace("(at)", "@"), &["--lang", "vi"]);
        assert!(has(&out, "M05"), "{out}");
    }
}
