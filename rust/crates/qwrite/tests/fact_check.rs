//! Ported from `plugins/q-write/tests/test_fact_check.py`, through the `q write` commands.
//! Cases marked "false alarm" are texts that must NOT be reported (number formats that change with the language).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, Value, json};

const VI: &str = "# Báo cáo tuần\n\
    Ngày 07/12/2026, nhóm chạy 1.234 ca kiểm thử, 12,5% lỗi.\n\
    Ngân sách 1,35 triệu đồng; phiên bản v2.2.0, mã DEMO0315-01.\n\
    Họp lúc 11:24 ngày 8 tháng 12 năm 2026. Có 3 việc mở.\n";
const EN: &str = "# Weekly report\n\
    On 7 December 2026 the team ran 1,234 test cases, 12.5% failed.\n\
    Budget 1.35 million dong; version v2.2.0, ID DEMO0315-01.\n\
    Meeting at 11:24 on Dec 8, 2026. Three items are open.\n";
const JA: &str = "# 週報\n\
    2026年12月7日、チームはテストを１，２３４件実行し、12.5%が失敗した。\n\
    予算は135万ドン、バージョンv2.2.0、ID DEMO0315-01。\n\
    会議は2026年12月8日11時24分。未完了は3件。\n";

fn run(src: &str, out: &str, flags: &[&str]) -> (i32, Value) {
    let d = Tmp::new();
    let (a, b) = (d.write("src.md", src), d.write("out.md", out));
    let mut argv = vec!["fact-check", &a, &b, "--json"];
    argv.extend_from_slice(flags);
    let (stdout, _, code) = common::run(&argv);
    (code, json(&stdout))
}

fn items(data: &Value) -> &[Value] {
    data["items"].as_array().unwrap()
}

fn field<'a>(item: &'a Value, name: &str) -> &'a str {
    item[name].as_str().unwrap()
}

fn errors(data: &Value) -> Vec<(&str, &str)> {
    let mut v: Vec<(&str, &str)> =
        items(data).iter().filter(|i| i["level"] == "error").map(|i| (field(i, "type"), field(i, "text"))).collect();
    v.sort_unstable();
    v
}

const VI_EN: &[&str] = &["--from", "vi", "--to", "en"];
const SUMMARY_VI_EN: &[&str] = &["--mode", "summary", "--from", "vi", "--to", "en"];

// ---- the same facts across languages: no error (false alarm cases) ----
#[test]
fn test_vi_to_en_same_facts() {
    let (code, data) = run(VI, EN, &[]);
    assert_eq!((code, errors(&data)), (0, vec![]));
    assert_eq!((field(&data, "source_lang"), field(&data, "output_lang")), ("vi", "en"));
}

#[test]
fn test_vi_to_ja_full_width_and_man() {
    let (code, data) = run(VI, JA, &[]);
    assert_eq!((code, errors(&data)), (0, vec![]));
}

#[test]
fn test_false_alarm_thousands_and_decimal_separators() {
    let (code, data) = run("Có 3.996 ký tự, tăng 0,5%.\n", "There are 3,996 characters, up 0.5%.\n", VI_EN);
    assert_eq!((code, errors(&data)), (0, vec![]));
}

#[test]
fn test_false_alarm_version_is_not_a_number() {
    for (token, lang, kind, key) in [
        ("2.2.0", "vi", "id", "id:2.2.0"),
        ("1.234.567", "vi", "number", "number:1234567"),
        ("1,234,567", "en", "number", "number:1234567"),
    ] {
        let (_, data) = run(token, "x\n", &["--from", lang, "--to", "en"]);
        assert_eq!(items(&data).len(), 1, "{token}");
        assert_eq!(field(&items(&data)[0], "kind"), kind, "{token}");
        assert_eq!(items(&data)[0]["keys"], json(&format!("[\"{key}\"]")), "{token}");
    }
}

#[test]
fn test_false_alarm_small_number_written_as_word() {
    let (code, data) = run("Có 3 việc mở.\n", "Three items are open.\n", VI_EN);
    assert_eq!(code, 0);
    assert_eq!(items(&data).iter().map(|i| field(i, "level")).collect::<Vec<_>>(), vec!["hint"]);
}

#[test]
fn test_false_alarm_ambiguous_slash_date_in_english() {
    let (code, data) = run("Hạn 12/07/2026.\n", "Due 12/07/2026.\n", VI_EN);
    assert_eq!((code, errors(&data)), (0, vec![]));
}

#[test]
fn test_false_alarm_vi_tech_decimal_with_dot() {
    let (code, data) = run("Thời gian 1.5 giây.\n", "Time 1.5 seconds.\n", VI_EN);
    assert_eq!((code, errors(&data)), (0, vec![]));
}

#[test]
fn test_known_false_alarm_vi_dot_with_three_digits() {
    // vi reads "1.234" as one thousand two hundred thirty-four; a vi text that means 1.234 is reported,
    // and --from en is the documented way out
    let (code, _) = run("Độ trễ 1.234 giây.\n", "Latency 1.234 seconds.\n", VI_EN);
    assert_eq!(code, 1);
    let (code, _) = run("Độ trễ 1.234 giây.\n", "Latency 1.234 seconds.\n", &["--from", "en", "--to", "en"]);
    assert_eq!(code, 0);
}

#[test]
fn test_language_detection_by_share() {
    let detect = |text: &str| field(&run(text, "x\n", &[]).1, "source_lang").to_owned();
    assert_eq!(detect("Ngày 07/12/2026 chạy 1.234 ca, 12,5% lỗi, bản v2.2.0."), "vi");
    assert_eq!(
        detect(
            "The review was led by Nguyễn Văn An and the team ran 1,234 test cases \
             over two weeks before the release candidate was approved."
        ),
        "en"
    );
    assert_eq!(detect("会議は11時24分。"), "ja");
}

#[test]
fn test_hours_duration_is_not_a_time() {
    let kinds = |text: &str| -> Vec<String> {
        let (_, data) = run(text, "x\n", &["--from", "ja", "--to", "en"]);
        items(&data).iter().map(|i| field(i, "kind").to_owned()).collect()
    };
    assert_eq!(kinds("作業は3時間かかった。"), vec!["number"]);
    assert_eq!(kinds("会議は11時24分。"), vec!["time"]);
}

#[test]
fn test_hash_and_ids() {
    let (_, data) = run("manifest 3fa9c1e07b2d, card TKT-0042, UTF-8, 5ms", "x\n", &["--from", "en", "--to", "en"]);
    let kinds: Vec<(&str, &str)> = items(&data).iter().map(|i| (field(i, "kind"), field(i, "text"))).collect();
    assert!(kinds.contains(&("id", "3fa9c1e07b2d")), "{kinds:?}");
    assert!(kinds.contains(&("id", "TKT-0042")), "{kinds:?}");
    assert!(kinds.contains(&("number", "5")), "{kinds:?}");
}

// ---- real changes: reported ----
#[test]
fn test_changed_number_date_id_time() {
    let bad = "On 7 December 2026 the team ran 1,243 test cases, 12.5% failed.\n\
               Budget 1.35 million dong; version v2.2.1, ID DEMO0315-01. Deadline 15/12.\n";
    let (code, data) = run(VI, bad, &[]);
    assert_eq!(code, 1);
    let found = errors(&data);
    for item in [
        ("added", "1,243"),
        ("added", "v2.2.1"),
        ("added", "15/12"),
        ("missing", "1.234"),
        ("missing", "v2.2.0"),
        ("missing", "11:24"),
        ("missing", "ngày 8 tháng 12 năm 2026"),
    ] {
        assert!(found.contains(&item), "{item:?} not in {found:?}");
    }
}

#[test]
fn test_scale_word_changed() {
    let (code, data) = run("Ngân sách 1,35 triệu.\n", "Budget 1.35 billion.\n", VI_EN);
    assert_eq!(code, 1);
    assert_eq!(items(&data).iter().map(|i| field(i, "type")).collect::<Vec<_>>(), vec!["added", "missing"]);
}

#[test]
fn test_dropped_year_is_reported() {
    let (code, _) = run("Ngày 07/12/2026.\n", "On 7 December.\n", VI_EN);
    assert_eq!(code, 1);
}

#[test]
fn test_summary_mode_allows_drop_not_add() {
    let src = "Chạy 48 ca, 2 ca lỗi, mất 41 phút.\n";
    let (code, data) = run(src, "48 cases ran.\n", SUMMARY_VI_EN);
    assert_eq!(code, 0);
    assert!(items(&data).iter().all(|i| i["level"] == "hint"));
    let (code, _) = run(src, "48 cases ran in 45 minutes.\n", SUMMARY_VI_EN);
    assert_eq!(code, 1);
}

#[test]
fn test_strict_makes_hints_fail() {
    let (code, _) = run("Có 3 việc mở.\n", "Three items are open.\n", &["--strict", "--from", "vi", "--to", "en"]);
    assert_eq!(code, 1);
}

#[test]
fn test_ignore_pattern() {
    let flags = ["--ignore", r"^1\.234$", "--from", "vi", "--to", "en"];
    let (code, _) = run("Bản 1.234 dòng.\n", "Version with lines.\n", &flags);
    assert_eq!(code, 0);
}

// ---- output contract (PROPOSAL 4.1) ----
#[test]
fn test_summary_first_and_limit_with_next_command() {
    let src = (11..111).map(|i| format!("Mục {i}: giá trị {},5", 1000 + i)).collect::<Vec<_>>().join("\n") + "\n";
    let d = Tmp::new();
    let (a, b) = (d.write("a.md", src), d.write("b.md", "empty\n"));
    let (stdout, _, code) = common::run(&["fact-check", &a, &b, "--from", "vi", "--to", "en"]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(code, 1);
    assert!(lines[0].starts_with("fact_check: FAIL;"), "{}", lines[0]);
    assert!(lines.len() <= 40);
    assert!(lines[lines.len() - 1].contains("--full"));
}

#[test]
fn test_json_never_over_cap_and_full_file() {
    let src = (0..3000).map(|i| format!("Mã ABC-{i:05} giá {},25", 100_000 + i)).collect::<Vec<_>>().join("\n") + "\n";
    let d = Tmp::new();
    let (a, b, full) = (d.write("a.md", src), d.write("b.md", "empty\n"), d.path("full.json"));
    let (stdout, _, _) = common::run(&["fact-check", &a, &b, "--json", "--from", "vi", "--to", "en", "--full", &full]);
    // OUTPUT_CAP of the command + the final newline
    assert!(stdout.chars().count() <= 30000 + 1);
    assert_eq!(json(&stdout)["truncated"], true);
    let written = std::fs::read_to_string(&full).unwrap();
    assert_eq!(items(&json(&written)).len(), 6000);
    let (_, err, code) = common::run(&["fact-check", &a, &b, "--full", &full]);
    assert_eq!(code, 2);
    assert!(err.contains("Fix:"), "{err}");
}

#[test]
fn test_binary_and_missing_file_errors_say_how_to_fix() {
    let d = Tmp::new();
    let p = d.write("a.pptx", b"PK");
    let none = d.path("none.md");
    for argv in [["fact-check", &p, &p], ["fact-check", &none, &p]] {
        let (_, err, code) = common::run(&argv);
        assert_eq!(code, 2);
        assert!(err.contains("Fix:"), "{err}");
    }
}

#[test]
fn test_ui_vi_runs() {
    // the Python test also compares the two message tables, which no command prints
    let (code, _) = run(VI, EN, &["--ui", "vi"]);
    assert_eq!(code, 0);
}

// ---- #9 (2.4.0): in mode summary, file names and quotes of the output must occur in the source;
// an added number that is a rounded or unit-changed source number is a hint ----
const SRC: &str = "Họp ngày 07/12/2026. Bản spec_v2.pdf và docs/plan.md được duyệt.\n\
    Tỷ lệ lỗi 12,46%, thời gian chạy 1.500 ms, 41 ca kiểm thử.\n\
    Kết luận: \u{201c}giữ nguyên kiến trúc hiện tại\u{201d} theo `report_check.py`.\n";

fn summary(out: &str, flags: &[&str]) -> (i32, Value) {
    let mut all = vec!["--mode", "summary"];
    all.extend_from_slice(flags);
    run(SRC, out, &all)
}

fn file_or_quote(data: &Value) -> Vec<&Value> {
    items(data).iter().filter(|i| i["kind"] == "file" || i["kind"] == "quote").collect()
}

#[test]
fn test_file_named_in_source_passes() {
    let (code, data) = summary("Duyệt spec_v2.pdf và docs/plan.md.\n", &[]);
    assert_eq!(code, 0, "{}", data["items"]);
}

#[test]
fn test_file_not_in_source_fails() {
    let (code, data) = summary("Duyệt spec_v3.pdf và docs\\design.md.\n", &[]);
    assert_eq!(code, 1);
    assert!(errors(&data).contains(&("added", "spec_v3.pdf")));
    assert!(errors(&data).contains(&("added", "docs\\design.md")));
    // id + file: one item
    assert_eq!(items(&data).iter().filter(|i| i["text"] == "spec_v3.pdf").count(), 1);
}

#[test]
fn test_false_alarm_not_file_names() {
    let (_, data) = summary("Họp 07/12/2026, e.g. bản v2.2.0 hay 1.5 lần.\n", &[]);
    assert!(file_or_quote(&data).is_empty(), "{}", data["items"]);
}

#[test]
fn test_quote_must_be_in_source() {
    let (code, data) = summary("Kết luận: \u{201c}giữ nguyên  kiến trúc hiện tại\u{201d}.\n", &[]);
    assert_eq!(code, 0, "{}", data["items"]);
    let (code, data) = summary("Kết luận: \u{201c}thay toàn bộ kiến trúc\u{201d}.\n", &[]);
    assert_eq!(code, 1);
    assert!(errors(&data).contains(&("added", "thay toàn bộ kiến trúc")));
    for q in ["\"thay toàn bộ kiến trúc\"", "\u{300c}thay toàn bộ kiến trúc\u{300d}"] {
        assert_eq!(summary(&format!("Kết luận: {q}.\n"), &[]).0, 1, "{q}");
    }
}

#[test]
fn test_backtick_span_must_be_in_source() {
    assert_eq!(summary("Dùng `report_check.py`.\n", &[]).0, 0);
    let (code, data) = summary("Dùng `--force-all` cho mọi file.\n", &[]);
    assert_eq!(code, 1);
    assert!(errors(&data).contains(&("added", "--force-all")));
}

#[test]
fn test_short_quote_and_other_language_not_checked() {
    assert_eq!(summary("Họp \"ngắn\".\n", &[]).0, 0);
    let flags = ["--mode", "summary", "--to", "en"];
    let (code, data) = run(SRC, "Decision: \"keep the current architecture\" (spec_v2.pdf).\n", &flags);
    assert_eq!(code, 0, "{}", data["items"]);
    let (_, data) = run(SRC, "Approved spec_v9.pdf.\n", &flags);
    assert!(errors(&data).contains(&("added", "spec_v9.pdf")));
}

#[test]
fn test_keep_mode_has_no_file_or_quote_check() {
    let (_, data) = run("Ghi chú.\n", "Note \"a quote that is new\" in new_file.md.\n", VI_EN);
    assert!(file_or_quote(&data).is_empty());
}

#[test]
fn test_rounded_or_unit_changed_number_is_hint() {
    let (code, data) = summary("Tỷ lệ lỗi 12,5%, chạy 1,5 giây, 41 ca.\n", &[]);
    assert_eq!(code, 0, "{}", data["items"]);
    let mut hints: Vec<&str> = items(&data)
        .iter()
        .filter(|i| i["level"] == "hint" && i["type"] == "added")
        .map(|i| field(i, "text"))
        .collect();
    hints.sort_unstable();
    assert_eq!(hints, vec!["1,5", "12,5"]);
    let (_, data) = summary("Có 45 ca kiểm thử.\n", &[]);
    assert!(errors(&data).contains(&("added", "45")));
    // keep: error
    assert_eq!(run("Chạy 1.500 ms.\n", "Chạy 1,5 giây.\n", &["--from", "vi", "--to", "vi"]).0, 1);
}

#[test]
fn test_rounded_hint_message_names_source_number() {
    for (ui, word) in [("en", "near source number 12.46"), ("vi", "gần số nguồn 12.46")] {
        let d = Tmp::new();
        let (a, b) = (d.write("s.md", SRC), d.write("o.md", "Tỷ lệ lỗi 12,5%.\n"));
        let (stdout, _, _) = common::run(&["fact-check", &a, &b, "--mode", "summary", "--ui", ui]);
        assert!(stdout.contains(word), "{stdout}");
    }
}

#[test]
fn test_ignore_skips_file_and_quote() {
    let (code, _) = summary("Xem spec_v3.pdf.\n", &["--ignore", r"spec_v3"]);
    assert_eq!(code, 0);
}

// ---- lint-text and pptx-check: summary line first, --limit, next command (PROPOSAL 4.1, A-2) ----
#[test]
fn test_lint_text_summary_first_and_limit() {
    let d = Tmp::new();
    let text: String = (0..60).map(|i| format!("Dòng {i} — có gạch — dài.\n")).collect();
    let p = d.write("a.md", text);
    let (stdout, _, _) = common::run(&["lint-text", &p, "--lang", "vi", "--limit", "5"]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines[0].starts_with("lint_text: 60 gợi ý"), "{}", lines[0]);
    assert_eq!(lines.len(), 7);
    assert!(lines[lines.len() - 1].contains("--full"));
}

#[test]
fn test_pptx_check_has_limit_and_full() {
    let (stdout, _, code) = common::run(&["pptx-check", "--help"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("--limit") && stdout.contains("--full"), "{stdout}");
}

// ---- transcripts: time stamps, utterance and speaker numbers are no facts (4.3.0) ----

/// Texts of the errors of `--mode summary`.
fn added(src: &str, out: &str) -> Vec<String> {
    let (_, data) = run(src, out, &["--mode", "summary"]);
    errors(&data).into_iter().map(|e| e.1.to_owned()).collect()
}

#[test]
fn a_figure_is_not_found_in_the_time_stamp_of_a_transcript() {
    let none: [&str; 0] = [];
    for src in [
        "[43:12] Hoa: Kho lệch 34 thùng.\n",
        "[00:00] Nam: Bắt đầu.\n[20:10] Hoa: Vâng.\n[43:12] Hoa: Kho lệch 34 thùng.\n",
        "(00:00:02) Nam: Bắt đầu.\n(00:20:10) Hoa: Vâng.\n(00:43:12) Hoa: Kho lệch 34 thùng.\n",
        "0:00\nBắt đầu.\n20:10\nVâng.\n43:12\nKho lệch 34 thùng.\n",
        "Nam   0:00\nBắt đầu.\nHoa   20:10\nVâng.\nHoa   43:12\nKho lệch 34 thùng.\n",
        "［００:００］話者1：始めます。\n［20:10］話者12：はい。\n［43:12］話者43：34箱の差があります。\n",
        "42\n00:43:09,000 --> 00:43:11,500\nXin nói tiếp.\n\n43\n00:43:12,000 --> 00:43:15,000\nKho lệch 34 thùng.\n",
        "WEBVTT\n\n00:43.000 --> 00:47.120\n<v Hoa>Kho lệch 34 thùng.\n",
        "41. Nam: Bắt đầu.\n42. Hoa: Vâng.\n43. Hoa: Kho lệch 34 thùng.\n",
        "41 [00:01] Nam: Bắt đầu.\n42 [00:02] Hoa: Vâng.\n43 [00:03] Hoa: Kho lệch 34 thùng.\n",
        "#41 Nam: Start.\n#42 Hoa: Yes.\n#43 Hoa: The count is off by 34 boxes.\n",
        "Speaker 43: The count is off by 34 boxes.\n",
    ] {
        assert_eq!(added(src, "Kho lệch 43 thùng.\n"), ["43"], "{src}");
        assert_eq!(added(src, "Kho lệch 34 thùng.\n"), none, "{src}");
    }
    // the time of the next meeting stands in a stamp only
    let src = "[00:00] Nam: Bắt đầu.\n[05:10] Hoa: Vâng.\n[09:30] Nam: Họp lại lúc 10:00.\n";
    assert_eq!(added(src, "Họp lại lúc 09:30.\n"), ["09:30"]);
    assert_eq!(added(src, "Họp lại lúc 10:00.\n"), none);
}

#[test]
fn a_dropped_stamp_gives_no_hint_and_a_cited_one_passes() {
    let src = "[00:00] Speaker 1: Bắt đầu.\n[20:10] Speaker 12: Vâng.\n[43:12] Speaker 12: Kho lệch 34 thùng.\n";
    let (code, data) = run(src, "Kho lệch 34 thùng [43:12], theo Speaker 12.\n", &["--mode", "summary"]);
    assert_eq!((code, items(&data).len()), (0, 0), "{data}");
    assert_eq!(added(src, "Kho lệch 34 thùng (từ 43:12).\n").len(), 0);
    assert_eq!(added(src, "Kho lệch 34 thùng [44:12].\n"), ["12", "44"]);
}

#[test]
fn a_real_time_of_day_stays_a_fact() {
    let ok: [&str; 0] = [];
    for (src, out) in [
        // a time in a sentence, also in brackets and in a transcript with stamps
        ("Họp lúc 14:30 ở phòng 2.\n", "Họp 14:30.\n"),
        ("[00:00] Nam: Họp lại lúc 14:30.\n[00:20] Hoa: Vâng.\n[01:10] Nam: Phòng lớn (15:30).\n", "Họp lại 14:30, phòng lớn 15:30.\n"),
        ("[00:00] Nam: Họp lại\n09:30 sáng thứ Hai.\n[00:20] Hoa: Vâng.\n[01:10] Nam: Thôi.\n", "Họp lại 9:30 sáng.\n"),
        ("会議は14:30からです。\n", "会議：14:30\n"),
        ("The call is at 14:30.\n", "Call at 14:30.\n"),
        // an agenda, a night plan, a log, a chat: clock times at the start of the line
        ("09:00 Khai mạc\n09:30 Báo cáo\n10:15 Nghỉ\n", "Báo cáo lúc 9:30, nghỉ lúc 10:15.\n"),
        ("00:00 Dừng hệ thống\n00:30 Sao lưu\n02:00 Chạy lại\n", "Chạy lại lúc 02:00.\n"),
        ("00:00:01 INFO start\n02:13:05 ERROR disk full\n02:20:00 INFO restart\n", "Disk full at 02:13:05.\n"),
        ("[14:02] Nam: server chậm\n[14:05] Hoa: đang xem\n[14:20] Nam: ổn rồi\n", "14:02 server chậm, 14:20 ổn.\n"),
        // a list of people with their numbers of days
        ("Nam: 12 ngày\nHoa: 43 ngày\n", "Hoa làm 43 ngày, Nam 12 ngày.\n"),
    ] {
        assert_eq!(added(src, out), ok, "{src}");
    }
    // an edited or translated transcript keeps its stamps
    let (code, data) = run("[43:12] Hoa: 34.\n", "[43:21] Hoa: 34.\n", &[]);
    assert_eq!((code, errors(&data).len()), (1, 2), "{data}");
}

#[test]
fn a_word_file_is_read_with_its_tables() {
    let d = Tmp::new();
    let src = common::docx(&d, "src.docx", &[("Heading1", "Quy định kho")], &[&["Mục", "Giá trị"], &["Chờ tối đa", "48 giờ"]]);
    let good = d.write("good.md", "Chờ tối đa 48 giờ.\n");
    let bad = d.write("bad.md", "Chờ tối đa 84 giờ.\n");
    let (out, err, code) = common::run(&["fact-check", &src, &good, "--mode", "summary"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("Word file"), "{out}");
    let (out, _, code) = common::run(&["fact-check", &src, &bad, "--mode", "summary"]);
    assert!(code == 1 && out.contains("ADDED number \"84\""), "{out}");
    // named like a Word file, but none
    let fake = d.write("fake.docx", "x");
    let (_, err, code) = common::run(&["fact-check", &fake, &good]);
    assert!(code == 2 && err.contains("fake.docx") && err.contains("Fix:"), "{err}");
    let deck = d.write("a.pptx", b"PK\x03\x04");
    let (_, err, code) = common::run(&["fact-check", &deck, &good]);
    assert!(code == 2 && err.contains("q review doc-scan"), "{err}");
}

#[test]
fn a_word_file_beyond_the_limits_is_refused() {
    let d = Tmp::new();
    let p = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
    let ok = common::docx_xml(&d, "ok.docx", &p("48 giờ"));
    let refused = |name: &str, body: &str, want: &str| {
        let file = common::docx_xml(&d, name, body);
        for args in [["fact-check", &file, &ok], ["fact-check", &ok, &file]] {
            let (out, err, code) = common::run(&args);
            assert!(code == 2 && out.is_empty() && err.contains(name) && err.contains(want), "{code} {err}");
        }
    };
    let nested = |n: usize| format!("{}{}{}", "<w:sdt>".repeat(n), p("48 giờ"), "</w:sdt>".repeat(n));
    refused("deep.docx", &nested(200_000), "more than 256 tags inside each other");
    refused("row.docx", &format!("<w:tr>{}</w:tr>", nested(5_000)), "tags inside each other");
    refused("xml.docx", &p(&"kho ".repeat(13 << 20)), "more than 50 MB of XML; split the file");
    refused("text.docx", &p(&"kho ".repeat(9 << 18)), "more than 8 MB of text; split the file");
    // deeper than Word nests, and a long report
    let deep = common::docx_xml(&d, "deep-ok.docx", &nested(200));
    let long = common::docx_xml(&d, "long.docx", &format!("{}{}", p("48 giờ"), p("một dòng của báo cáo dài").repeat(20_000)));
    for file in [&deep, &long] {
        let (out, err, code) = common::run(&["fact-check", file, &ok]);
        assert!(code == 0 && err.is_empty(), "{out}{err}");
    }
}

#[test]
fn text_moved_in_tracked_changes_is_read_at_its_new_place() {
    let d = Tmp::new();
    let run = |t: &str| format!("<w:r><w:t>{t}</w:t></w:r>");
    let body = |old: &str, new: &str| {
        format!("<w:p>{old}</w:p><w:p>{}</w:p><w:p>{new}</w:p>", run("Chờ tối đa 48 giờ."))
    };
    let from = format!("<w:moveFrom>{}</w:moveFrom>", run("Phí 77 đồng."));
    let to = format!("<w:moveTo>{}</w:moveTo>", run("Phí 88 đồng."));
    let moved = common::docx_xml(&d, "moved.docx", &body(&from, &to));
    // a whole paragraph in the wrapper
    let block = common::docx_xml(&d, "block.docx", &format!("<w:moveFrom><w:p>{}</w:p></w:moveFrom>{}", run("Phí 77 đồng."), body("", &to)));
    let plain = d.write("plain.txt", "Chờ tối đa 48 giờ.\nPhí 88 đồng.\n");
    for file in [&moved, &block] {
        let (out, _, code) = common::run(&["fact-check", file, &plain]);
        assert!(code == 0 && !out.contains("77"), "{out}");
    }
}
