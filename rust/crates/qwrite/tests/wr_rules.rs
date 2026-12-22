//! The rules added after the port (WR-01b, WR-D02, WR-12, WR-D10): for each one, texts it must report and texts it
//! must leave alone.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, json, rules, run};

type Pair = (&'static str, &'static str, &'static str, &'static str);

/// Correct translations: amounts, clock times, eras, `k`.
const SAME: &[Pair] = &[
    ("予算は1億2000万円です。", "The budget is 120 million yen.", "ja", "en"),
    ("売上は1.5兆円だった。", "Doanh thu là 1.500 tỷ yên.", "ja", "vi"),
    ("売上は1.5兆円だった。", "Doanh thu là 1,5 nghìn tỷ yên.", "ja", "vi"),
    ("売上は1.5兆円だった。", "Sales were 1.5 trillion yen.", "ja", "en"),
    ("10時から12時30分まで", "Từ 10 giờ đến 12 giờ 30", "ja", "vi"),
    ("会議は14時から。", "The meeting starts at 2 p.m.", "ja", "en"),
    ("令和8年12月20日", "20/12/2026", "ja", "vi"),
    ("令和8年12月20日", "20 December 2026", "ja", "en"),
    ("平成31年4月", "tháng 4 năm 2019", "ja", "vi"),
    ("令和元年に開始", "Started in 2019", "ja", "en"),
    ("令和8年に開始", "Started in Reiwa 8", "ja", "en"),
    ("cost 5k USD", "chi phí 5 nghìn USD", "en", "vi"),
    ("人口は1億2,644万3,000人", "The population is 126,443,000", "ja", "en"),
    ("3千5百万円", "35 triệu yên", "ja", "vi"),
    ("5万2000件", "52.000 ca", "ja", "vi"),
    ("3億5千万円", "350 million yen", "ja", "en"),
    ("1兆2,000億円", "1,200 billion yen", "ja", "en"),
    ("Doanh thu 1 tỷ 200 triệu đồng", "Revenue 1.2 billion dong", "vi", "en"),
    ("午後2時30分に開始", "Bắt đầu lúc 2 giờ 30 chiều", "ja", "vi"),
    ("午後3時から5時まで", "from 3 to 5 p.m.", "ja", "en"),
    ("10時半に集合", "Gather at 10:30", "ja", "en"),
    ("午前0時", "12 a.m.", "ja", "en"),
    ("正午 12時", "12 p.m.", "ja", "en"),
    ("14時に開始", "Bắt đầu lúc 14h", "ja", "vi"),
    ("14時に開始", "Bắt đầu lúc 2h chiều", "ja", "vi"),
    ("所要時間は2時間30分", "Mất 2 giờ 30 phút", "ja", "vi"),
    ("所要時間は12時間", "Mất 12 giờ", "ja", "vi"),
    ("所要時間は12時間", "It took 12 hours", "ja", "en"),
    ("Mất 1,5 giờ", "It took 1.5 hours", "vi", "en"),
    ("Mất 3 giờ", "It took three hours", "vi", "en"),
    ("9時〜17時", "9 a.m. to 5 p.m.", "ja", "en"),
    ("The deploy is at 11:30 PM", "Triển khai lúc 23:30", "en", "vi"),
    ("Open 14:00-16:00", "Mở 14h-16h", "en", "vi"),
    ("Meet at 10 o'clock", "10時に集合", "en", "ja"),
    ("Có 12 PM tham gia", "12 PMs joined", "vi", "en"),
    ("Giá 1 vạn yên", "1万円", "vi", "ja"),
    ("8 giờ/ngày", "1日8時間", "vi", "ja"),
    ("Mất 2 giờ rưỡi", "It took 2.5 hours", "vi", "en"),
    ("8 giờ tối đa", "at most 8 hours", "vi", "en"),
    ("Trong 8 giờ 50.000 người dùng", "50,000 users in 8 hours", "vi", "en"),
    ("12 giờ đêm", "0:00", "vi", "en"),
    ("Họp 2–4 giờ chiều", "14時〜16時", "vi", "ja"),
    ("Màn hình 4K, 60 Hz", "4K display, 60 Hz", "vi", "en"),
    ("dài 10km, nặng 5kg", "10km long, 5kg", "vi", "en"),
    ("Có 1 tỷ, 200 triệu là chi phí", "1 billion, 200 million is cost", "vi", "en"),
    ("平成10年10月1日", "1 October 1998", "ja", "en"),
    ("昭和64年", "1989", "ja", "vi"),
];

/// One value is wrong: the check must fail.
const CHANGED: &[Pair] = &[
    ("予算は1億2000万円です。", "The budget is 12 million yen.", "ja", "en"),
    ("予算は1億2000万円です。", "The budget is 102 million yen.", "ja", "en"),
    ("売上は1.5兆円だった。", "Doanh thu là 1.500 triệu yên.", "ja", "vi"),
    ("売上は1.5兆円だった。", "Sales were 1.5 billion yen.", "ja", "en"),
    ("10時から12時30分まで", "Từ 10 giờ đến 12 giờ 45", "ja", "vi"),
    ("12時に開始", "Bắt đầu lúc 11 giờ", "ja", "vi"),
    ("会議は14時から。", "The meeting starts at 4 p.m.", "ja", "en"),
    ("会議は14時から。", "The meeting starts at 2 a.m.", "ja", "en"),
    ("午後2時に開始", "Starts at 2 a.m.", "ja", "en"),
    ("令和8年12月20日", "20/12/2025", "ja", "vi"),
    ("平成30年", "in 2019", "ja", "en"),
    ("令和8年12月20日", "20 December", "ja", "en"),
    ("cost 5k USD", "chi phí 50 nghìn USD", "en", "vi"),
    ("cost 25k USD", "chi phí 25 USD", "en", "vi"),
    ("5万2000件", "5.200 ca", "ja", "vi"),
    ("所要時間は2時間30分", "Mất 2 giờ 45 phút", "ja", "vi"),
    ("Doanh thu 1 tỷ 200 triệu đồng", "Revenue 1.02 billion dong", "vi", "en"),
];

/// The number stayed, its unit changed: CHECK, exit 0.
const UNIT_CHANGED: &[Pair] = &[
    ("予算は500万円", "Ngân sách 5 triệu đô la", "ja", "vi"),
    ("容量は45GB", "Dung lượng 45 MB", "ja", "vi"),
    ("Hạn 45 ngày làm việc", "期限は45日", "vi", "ja"),
    ("Budget $5,000", "Ngân sách 5.000 đồng", "en", "vi"),
    ("5営業日以内", "within 5 days", "ja", "en"),
    ("¥500", "$500", "en", "en"),
];

const UNIT_KEPT: &[Pair] = &[
    ("予算は500万円", "Ngân sách 5 triệu yên", "ja", "vi"),
    ("$5,000", "5.000 USD", "en", "vi"),
    ("USD 5k", "5.000 đô la", "en", "vi"),
    ("5営業日以内", "trong 5 ngày làm việc", "ja", "vi"),
    ("100円と100ドル", "100 yen and 100 dollars", "ja", "en"),
    ("45日間", "45 ngày", "ja", "vi"),
    ("5 đồng nghiệp", "5 yen", "vi", "en"),
];

fn fact_check(p: &Pair, more: &[&str]) -> (String, i32) {
    let t = Tmp::new();
    let (a, b) = (t.write("a.md", format!("{}\n", p.0)), t.write("b.md", format!("{}\n", p.1)));
    let mut argv = vec!["fact-check", &a, &b, "--from", p.2, "--to", p.3];
    argv.extend(more);
    let (out, _, code) = run(&argv);
    (out, code)
}

#[test]
fn fact_check_accepts_correct_translations() {
    for p in SAME {
        let (out, code) = fact_check(p, &[]);
        assert_eq!(code, 0, "{} | {}\n{out}", p.0, p.1);
    }
}

#[test]
fn fact_check_still_fails_on_wrong_values() {
    for p in CHANGED {
        let (out, code) = fact_check(p, &[]);
        assert_eq!(code, 1, "{} | {}\n{out}", p.0, p.1);
    }
}

#[test]
fn fact_check_reports_a_changed_unit() {
    for p in UNIT_CHANGED {
        let (out, code) = fact_check(p, &[]);
        assert_eq!((code, out.matches("CHECK unit").count()), (0, 1), "{} | {}\n{out}", p.0, p.1);
        assert_eq!(fact_check(p, &["--strict"]).1, 1);
        assert!(fact_check(p, &["--ui", "vi"]).0.contains("KIỂM đơn vị"));
    }
    for p in UNIT_KEPT {
        let (out, _) = fact_check(p, &[]);
        assert!(!out.contains("CHECK unit"), "{} | {}\n{out}", p.0, p.1);
    }
    let v = json(&fact_check(&UNIT_CHANGED[0], &["--json"]).0);
    let item = &v["items"][0];
    assert_eq!((item["type"].as_str(), item["level"].as_str()), (Some("unit"), Some("hint")));
    assert_eq!(item["output_text"].as_str(), Some("5 triệu đô la"));
}

fn mail(body: &str, lang: &str, kind: &str) -> (String, i32) {
    let t = Tmp::new();
    let f = t.write("mail.txt", body);
    let (out, _, code) = run(&["mail-lint", &f, "--lang", lang, "--kind", kind]);
    (out, code)
}

#[test]
fn m03_every_blank_of_the_templates() {
    let ja = "件名：【ご確認】<内容>のお願い（<期限があれば>）\n\n<会社名> <部署>\n<氏名>様\n\nお世話になっております。<自社名>の<氏名>です。\n\n<目的・お願い：1〜2文>\n\nよろしくお願いいたします。\n";
    let vi = "Tiêu đề: <nội dung> trước <hạn>\n\nChào anh <tên>,\n\n<Mục đích và việc nhờ: 1–2 câu>\n\nTrân trọng,\n";
    let en = "Subject: Approval needed: <topic>\n\nDear <title> <family name>,\n\n<Purpose and ask: one or two sentences>\n\nRegards\n";
    for (body, lang) in [(ja, "ja"), (vi, "vi"), (en, "en")] {
        let (out, code) = mail(body, lang, "mail");
        assert_eq!((code, out.matches("FAIL M03").count()), (1, body.matches('<').count()), "{out}");
    }
}

#[test]
fn m03_leaves_addresses_links_tags_and_signs_alone() {
    for body in [
        "Yamada <yamada(at)example.com> wrote",
        "see <https://example.com/a> and <mailto:a(at)example.com>",
        "<b>bold</b> and <br/> <br> <a href=\"x\">y</a> <img src='a'>",
        "List<String> and Map<K, V>",
        "x < y and z > w, size <10ms>, I <3 you >",
        "press <Enter> or <Ctrl + C>",
        "run `git push <branch>` now",
        "path <docs/plan.md>",
        "<!-- note -->",
    ] {
        // the privacy scan of the repository refuses a written-out address
        let (out, code) = mail(&body.replace("(at)", "@"), "en", "chat");
        assert_eq!((code, rules(&out).contains("M03")), (0, false), "{body}\n{out}");
    }
}

const KEIGO_BAD: &[&str] = &[
    "お見えになられる",
    "ご確認していただけますでしょうか",
    "お亡くなりになられた",
    "ご覧になられましたか",
    "おっしゃられた",
    "お伺いさせていただきます",
    "読まさせていただきます",
    "休まさせてください",
    "食べれる",
    "来れない",
];
const KEIGO_OK: &[&str] = &[
    "お伺いする",
    "お見えになる",
    "お元気になられて何よりです",
    "担当者がさせていただきます",
    "このままさせていただきます",
    "何かさせてください",
    "確認させていただきます",
    "帰らせていただきます",
    "ご確認いただけますか",
    "お客様をご案内してください",
    "見れば分かる",
    "出来れば",
    "見られる",
    "売れない",
    "入れる",
];

fn lint_ja(body: &str) -> String {
    let t = Tmp::new();
    let f = t.write("a.md", format!("{body}\n"));
    let (out, _, code) = run(&["lint-text", &f, "--lang", "ja"]);
    assert_eq!(code, 0, "a CHECK does not fail: {out}");
    out
}

#[test]
fn jak001_in_lint_text_and_mail_lint() {
    for (list, hit) in [(KEIGO_BAD, true), (KEIGO_OK, false)] {
        for s in list {
            let out = lint_ja(&format!("{s}。"));
            assert_eq!(out.contains("JAK001 warn"), hit, "{out}");
            let (out, code) = mail(&format!("{s}。"), "ja", "chat");
            assert_eq!((code, rules(&out).contains("JAK001")), (0, hit), "{s}\n{out}");
        }
    }
    let (out, _) = mail("> ご確認していただけますか。\n承知しました。", "ja", "chat");
    assert!(!out.contains("JAK001"), "a quoted line is not ours: {out}");
}

#[test]
fn jaw001_widths() {
    for s in ["価格は５００円(税込)です。", "新しいﾊﾞｰｼﾞｮﾝです。", "第１版は3月に出た。", "ＡＰＩとSDKを使う。"]
    {
        assert!(lint_ja(s).contains("JAW001"), "{s}");
    }
    for s in [
        "価格は500円（税込）です。",
        "関数foo()を呼ぶ。",
        "[手順書](a.md)を見る。",
        "(1) 保存する",
        "`５００円(税込)` は例です。",
        "全角の５と６だけを使う。",
    ] {
        assert!(!lint_ja(s).contains("JAW001"), "{s}");
    }
}

#[test]
fn jaw002_commas_brackets_and_invisible_characters() {
    for s in [
        "まず、保存し，次に閉じる。",
        "保存する。次に閉じる．",
        "「確認した。",
        "確認した」と言う。",
        "（税込)です。",
        "「引用（未完」です。",
        "ゼロ\u{200b}幅がある。",
    ] {
        assert!(lint_ja(s).contains("JAW002"), "{s}");
    }
    for s in [
        "まず、保存し、次に閉じる。",
        "値は１，２３４です、はい。",
        "「引用『内側』」です（注：例）。",
        "1）保存する\nａ）確認する",
        "「二行に\nわたる引用」です。",
        "絵文字👩\u{200d}💻を使う。",
    ] {
        assert!(!lint_ja(s).contains("JAW002"), "{s}");
    }
}

#[test]
fn jas001_mixed_style() {
    let mixed = "結果を報告します。件数は三件です。\n原因は設定である。再発はない。";
    assert!(lint_ja(mixed).contains("JAS001"));
    let t = Tmp::new();
    let f = t.write("r.md", mixed);
    assert!(run(&["report-lint", &f, "--lang", "ja"]).0.contains("R06"), "one function for both commands");
    for s in ["結果を報告します。件数は三件です。原因は設定です。", "結果は良好である。原因は設定である。再発はない。"]
    {
        assert!(!lint_ja(s).contains("JAS001"), "{s}");
    }
}

#[test]
fn japanese_rules_stay_out_of_other_languages() {
    let t = Tmp::new();
    let f = t.write("a.md", "Nhãn: ﾊﾞｰｼﾞｮﾝ, お見えになられる, 「mở.\n");
    let out = run(&["lint-text", &f, "--lang", "vi"]).0;
    assert!(!out.contains("JA"), "{out}");
}

#[test]
fn lint_text_messages_name_files_that_exist() {
    let t = Tmp::new();
    let f = t.write("a.md", "Không chỉ nhanh mà còn rẻ. Quý khách đăng nhập, bạn chọn gói.\n");
    let out = run(&["lint-text", &f, "--lang", "vi"]).0;
    assert!(out.contains("(ai-tells-a-b.md)") && out.contains("(vietnamese-register-address.md § 1)"), "{out}");
}

const ENGLISH: &str = "# Setup\n\nRun the installer and wait until it has finished.\n\n```\nplease run this command as an admin\n```\n\nSee https://example.com/a/very/long/page for more.\n\n- the quick brown fox jumps over\n";

fn translate(target: &str, to: &str, more: &[&str]) -> (String, i32) {
    let t = Tmp::new();
    let (a, b) = (t.write("s.md", ENGLISH), t.write("t.md", target));
    let mut argv = vec!["translate-check", &a, &b, "--to", to];
    argv.extend(more);
    let (out, _, code) = run(&argv);
    (out, code)
}

#[test]
fn t07b_untranslated_english() {
    for to in ["vi", "ja"] {
        for more in [&[][..], &["--from", "en"][..]] {
            let (out, code) = translate(ENGLISH, to, more);
            assert_eq!((code, out.matches("CHECK T07b").count()), (0, 2), "{out}");
        }
        assert!(!translate(ENGLISH, to, &["--from", "ja"]).0.contains("T07b"));
    }
    assert!(!translate(ENGLISH, "en", &[]).0.contains("T07b"));
}

#[test]
fn t07b_leaves_translations_code_and_names_alone() {
    let vi = "# Cài đặt\n\nChạy bộ cài và chờ tới khi xong.\n\n```\nplease run this command as an admin\n```\n\nXem https://example.com/a/very/long/page để biết thêm.\n\n- câu mẫu\n";
    let ja = "# 設定\n\nインストーラーを実行し、完了まで待ちます。\n\n```\nplease run this command as an admin\n```\n\n詳細は https://example.com/a/very/long/page を参照。\n\n- 例文\n";
    for (target, to) in [(vi, "vi"), (ja, "ja")] {
        let (out, code) = translate(target, to, &[]);
        assert_eq!((code, out.contains("T07b")), (0, false), "{out}");
    }
    let names = vi.replace("câu mẫu", "Azure Active Directory Domain Services Premium");
    assert!(!translate(&names, "vi", &[]).0.contains("T07b"));
    let quoted = format!("{vi}\n> ```\n> please run this command as an admin\n> ```\n");
    assert!(!translate(&quoted, "vi", &[]).0.contains("T07b"), "code in a quote");
}

#[test]
fn t07b_glossary_terms_may_stay() {
    let t = Tmp::new();
    let g = t.write("g.csv", "en,vi\nthe quick brown fox jumps over,=\n");
    let vi = "# Cài đặt\n\nChạy bộ cài.\n\n```\nplease run this command as an admin\n```\n\nXem https://example.com/a/very/long/page nhé.\n\n- the quick brown fox jumps over\n";
    assert!(translate(vi, "vi", &[]).0.contains("T07b"));
    let (out, code) = translate(vi, "vi", &["--glossary", &g]);
    assert_eq!((code, out.contains("T07b")), (0, false), "{out}");
    assert_eq!(translate(vi, "vi", &["--glossary", &t.path("none.csv")]).1, 2);
}

#[test]
fn a03_term_used_far_less_often() {
    let t = Tmp::new();
    let g = t.write("g.csv", "ja,vi,en\n受付,tiếp nhận,test case\n受付番号,số hồ sơ,case number\n");
    let apply = |src: &str, dst: &str, to: &str| {
        let (a, b) = (t.write("s.md", src), t.write("t.md", dst));
        let (out, _, code) = run(&["glossary-check", "apply", &g, &a, &b, "--from", "ja", "--to", to]);
        (out, code)
    };
    let four = "受付を開始。受付を確認。受付を終了。受付を記録。\n";
    let (out, code) = apply(four, "Bắt đầu tiếp nhận. Kiểm tra lễ tân. Kết thúc lễ tân. Ghi lễ tân.\n", "vi");
    assert_eq!((code, rules(&out).contains("A03")), (0, true), "{out}");
    let (out, _) = apply(four, "Tiếp nhận bắt đầu. Kiểm tra tiếp nhận. Kết thúc tiếp nhận. Ghi.\n", "vi");
    assert!(!out.contains("A03"), "{out}");
    let (out, _) = apply(four, "Test cases start. Check the test cases. End. Record.\n", "en");
    assert!(!out.contains("A03"), "a plural counts: {out}");
    let (out, _) = apply("受付番号、受付番号、受付番号、受付。\n", "Số hồ sơ, số hồ sơ, số hồ sơ, tiếp nhận.\n", "vi");
    assert!(!out.contains("A03"), "a longer term counts for itself: {out}");
    let (out, code) = apply(four, "Lễ tân.\n", "vi");
    assert_eq!((code, out.contains("A03")), (1, false), "A01 already says it: {out}");
}

#[test]
fn next_commands_need_no_python() {
    let t = Tmp::new();
    let many: String = (1000..1100).map(|i| format!("Mã ABC-{i} — xong — nhé.\n")).collect();
    let (a, b) = (t.write("a.md", many), t.write("b.md", "x\n"));
    let fact = run(&["fact-check", &a, &b, "--from", "vi", "--to", "en"]).0;
    let lint = run(&["lint-text", &a, "--lang", "vi"]).0;
    for (out, command) in [(fact, "q write fact-check "), (lint, "q write lint-text ")] {
        let last = out.lines().last().unwrap();
        assert!(last.contains(command) && !out.contains("python"), "{last}");
    }
}

#[test]
fn usage_and_errors_name_the_command() {
    for name in [
        "fact-check",
        "glossary-check",
        "lint-text",
        "mail-lint",
        "pptx-check",
        "report-lint",
        "storyline-check",
        "translate-check",
    ] {
        let (out, _, code) = run(&[name, "--help"]);
        assert!(code == 0 && out.starts_with(&format!("usage: q write {name}")) && !out.contains(".py"), "{out}");
        let (_, err, code) = run(&[name, "--no-such-option"]);
        assert!(code == 2 && err.contains(&format!("q write {name}")) && !err.contains(".py"), "{err}");
    }
}

/// `これは日本語です。` and a line end.
const SHIFT_JIS: &[u8] = b"\x82\xb1\x82\xea\x82\xcd\x93\xfa\x96{\x8c\xea\x82\xc5\x82\xb7\x81B\r\n";
const EUC_JP: &[u8] = b"\xa4\xb3\xa4\xec\xa4\xcf\xc6\xfc\xcb\xdc\xb8\xec\xa4\xc7\xa4\xb9\xa1\xa3\r\n";

const TERMS: &str = "| ja | vi | en |\n|---|---|---|\n| 受付 | tiếp nhận | intake |\n";

/// One call per place that reads a text file.
fn readers<'a>(f: &'a str, ok: &'a str, terms: &'a str) -> Vec<Vec<&'a str>> {
    vec![
        vec!["fact-check", f, ok, "--from", "ja", "--to", "ja"],
        vec!["fact-check", ok, f, "--from", "ja", "--to", "ja"],
        vec!["glossary-check", "lint", f],
        vec!["glossary-check", "apply", terms, f, ok, "--from", "ja", "--to", "vi"],
        vec!["lint-text", f, "--lang", "ja"],
        vec!["mail-lint", f, "--lang", "ja"],
        vec!["report-lint", f, "--lang", "ja"],
        vec!["storyline-check", f, "--lang", "ja"],
        vec!["translate-check", f, ok, "--to", "vi"],
    ]
}

#[test]
fn japanese_encodings_read_like_utf_8() {
    let t = Tmp::new();
    let ok = t.write("ok.md", "これは日本語です。\n");
    let terms = t.write("terms.md", TERMS);
    let utf16: Vec<u8> = "\u{feff}これは日本語です。\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let file = t.path("in.md");
    std::fs::write(&file, "これは日本語です。\r\n").unwrap();
    let want: Vec<_> = readers(&file, &ok, &terms).iter().map(|c| run(c)).collect();
    for bytes in [SHIFT_JIS, EUC_JP, &utf16] {
        std::fs::write(&file, bytes).unwrap();
        for (call, want) in readers(&file, &ok, &terms).iter().zip(&want) {
            assert_eq!(&run(call), want, "{call:?}");
        }
        assert_eq!(std::fs::read(&file).unwrap(), bytes, "the file stays as it was");
    }
}

#[test]
fn unknown_encodings_are_named_not_skipped() {
    let t = Tmp::new();
    let ok = t.write("ok.md", "x\n");
    let terms = t.write("terms.md", TERMS);
    for bytes in [&b"a\x00b\n"[..], b"\xff\xfe\x00", b"abc \xff\xff\n"] {
        let bad = t.write("bad.md", bytes);
        for call in readers(&bad, &ok, &terms) {
            let (out, err, code) = run(&call);
            assert!(code == 2 && err.contains("bad.md") && err.contains("Shift_JIS"), "{call:?}: {out}{err}");
        }
    }
}

#[test]
fn fix_nfc_never_changes_the_encoding() {
    let t = Tmp::new();
    let bytes: Vec<u8> = "\u{feff}Vie\u{323}\u{302}t\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let file = t.write("a.md", &bytes);
    let (_, err, _) = run(&["lint-text", &file, "--lang", "vi", "--fix-nfc"]);
    assert!(err.contains("UTF-16LE"), "{err}");
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    std::fs::write(&file, "\u{feff}Vie\u{323}\u{302}t\n").unwrap();
    run(&["lint-text", &file, "--lang", "vi", "--fix-nfc"]);
    assert_eq!(std::fs::read(&file).unwrap(), "\u{feff}Việt\n".as_bytes());
}
