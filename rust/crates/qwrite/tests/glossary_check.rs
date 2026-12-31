//! Ported from `plugins/q-write/tests/test_glossary.py` (checker classes), through `q write glossary-check`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, rules};

const GOOD: &str = "# Glossary

| ja | vi | en | note | avoid |
|---|---|---|---|---|
| 保存 | Lưu | Save | UI | vi:Cất; en:Store |
| 終了 | Kết thúc | Exit | | |
| API | = | = | kept | |
";
const SRC: &str = "# 手順\n\n保存してから終了します。API を呼びます。\n\n```\n未登録\n```\n";
const TGT: &str = "# Các bước\n\nLưu rồi Kết thúc. Gọi API.\n";

/// `files`: (name, text); `args` may name the files.
fn run(files: &[(&str, &str)], args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let paths: Vec<(&str, String)> = files.iter().map(|(name, text)| (*name, tmp.write(name, text))).collect();
    let mut argv = vec!["glossary-check"];
    argv.extend(args.iter().map(|a| paths.iter().find(|(n, _)| n == a).map_or(*a, |(_, p)| p.as_str())));
    let (out, _, code) = common::run(&argv);
    (code, out)
}

fn lint_named(text: &str, name: &str) -> (i32, String) {
    run(&[(name, text)], &["lint", name])
}

fn lint(text: &str) -> (i32, String) {
    lint_named(text, "g.md")
}

fn has(out: &str, rule: &str) -> bool {
    rules(out).contains(rule)
}

/// `apply g.md s.md t.md --from <from> --to <to>`.
fn apply(glossary: &str, src: &str, tgt: &str, from: &str, to: &str) -> (i32, String) {
    let files = [("g.md", glossary), ("s.md", src), ("t.md", tgt)];
    run(&files, &["apply", "g.md", "s.md", "t.md", "--from", from, "--to", to])
}

// ---- lint ----
#[test]
fn test_good_glossary_passes() {
    let (code, out) = lint(GOOD);
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
}

#[test]
fn test_csv_and_tsv() {
    let (code, out) = lint_named("ja,vi,en\n保存,Lưu,Save\n", "g.csv");
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
    let (_, out) = lint_named("ja\tvi\n保存\tLưu\n保存\tGhi\n", "g.tsv");
    assert!(has(&out, "G02"), "{out}");
}

#[test]
fn test_g01_columns() {
    let (code, out) = lint("| ja | note |\n|---|---|\n| 保存 | x |\n");
    assert_eq!(code, 1);
    assert!(has(&out, "G01"), "{out}");
    let (_, out) = lint(&GOOD.replace("| note |", "| notes |"));
    assert!(has(&out, "G01"), "{out}");
}

#[test]
fn test_g02_duplicate() {
    let (code, out) = lint(&format!("{GOOD}| 保存 | Ghi | Store | | |\n"));
    assert_eq!(code, 1);
    assert!(has(&out, "G02"), "{out}");
}

#[test]
fn test_g03_synonyms() {
    let (code, out) = lint(&format!("{GOOD}| 格納 | Lưu | Store | | |\n"));
    assert_eq!(code, 0, "{out}");
    assert!(has(&out, "G03"), "{out}");
}

#[test]
fn test_g04_empty_cell() {
    let (_, out) = lint(&format!("{GOOD}| 削除 | | Delete | | |\n"));
    assert!(has(&out, "G04"), "{out}");
}

#[test]
fn test_g05_not_nfc() {
    // "Xóa" written decomposed, as in the Python test
    let (code, out) = lint(&format!("{GOOD}| 削除 | Xo\u{301}a | Delete | | |\n"));
    assert_eq!(code, 1);
    assert!(has(&out, "G05"), "{out}");
}

#[test]
fn test_g06_avoid() {
    for bad in ["Cất", "vi:Lưu", "fr:sauver"] {
        let (_, out) = lint(&GOOD.replace("vi:Cất; en:Store", bad));
        assert!(has(&out, "G06"), "{bad}: {out}");
    }
}

#[test]
fn test_g07_spaces() {
    let (_, out) = lint(&GOOD.replace("| Lưu |", "| Lưu\u{3000}|"));
    assert!(has(&out, "G07"), "{out}");
}

// ---- apply ----
#[test]
fn test_good_translation_passes() {
    let (code, out) = apply(GOOD, SRC, TGT, "ja", "vi");
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
}

#[test]
fn test_a01_missing_term() {
    let (code, out) = apply(GOOD, SRC, &TGT.replace("Lưu", "Ghi"), "ja", "vi");
    assert_eq!(code, 1);
    assert!(has(&out, "A01"), "{out}");
}

#[test]
fn test_a01_kept_term() {
    let (_, out) = apply(GOOD, SRC, &TGT.replace("API", "giao diện"), "ja", "vi");
    assert!(has(&out, "A01"), "{out}");
}

#[test]
fn test_a02_avoided_word() {
    let (code, out) = apply(GOOD, SRC, &format!("{TGT}Cất file.\n"), "ja", "vi");
    assert_eq!(code, 1);
    assert!(has(&out, "A02"), "{out}");
}

#[test]
fn test_whole_word_for_latin() {
    let (code, out) = apply(GOOD, "Save the file.\n", "保存します。\n", "en", "ja");
    assert_eq!(code, 0, "{out}");
    let (code, _) = apply(GOOD, "Saved files.\n", "ファイル。\n", "en", "ja");
    assert_eq!(code, 0, "'Saved' is not the term 'Save'");
}

#[test]
fn test_code_is_skipped() {
    let glossary = format!("{GOOD}| 未登録 | chưa đăng ký | unregistered | | |\n");
    let (code, out) = apply(&glossary, SRC, TGT, "ja", "vi");
    assert_eq!(code, 0, "{out}");
}

// ---- extract ----
#[test]
fn test_candidates() {
    let text = "サーバーマネージャーを起動します。サーバーマネージャーのログを見ます。API と API。\n";
    let (code, out) = run(&[("d.md", text)], &["extract", "d.md", "--lang", "ja"]);
    assert_eq!(code, 0);
    assert!(out.contains("CANDIDATE 2 サーバーマネージャー"), "{out}");
    assert!(out.contains("CANDIDATE 2 API"), "{out}");
}

#[test]
fn test_known_terms_skipped() {
    let files = [("d.md", "API and API, ServerManager and ServerManager.\n"), ("g.md", GOOD)];
    let (_, out) = run(&files, &["extract", "d.md", "--lang", "en", "--glossary", "g.md"]);
    assert!(!out.split_once('\n').unwrap().1.contains(" API"), "{out}");
    assert!(out.contains("ServerManager"), "{out}");
}

// ---- 4.3.0: a word inside the right term, candidates without capitals ----

#[test]
fn an_avoided_word_inside_the_right_term_does_not_count() {
    let g = "| ja | vi | en | avoid |\n|---|---|---|---|\n| サーバー | máy chủ | server | ja:サーバ |\n\
             | 残業 | làm thêm giờ | overtime work | vi:làm thêm; en:overtime |\n| 残業申請 | đơn làm thêm | overtime request | |\n";
    for (src, tgt, from, to) in [
        ("máy chủ mới", "新しいサーバーです。", "vi", "ja"),
        ("残業する", "Tôi làm thêm giờ.", "ja", "vi"),
        ("残業申請", "Gửi đơn làm thêm.", "ja", "vi"),
        ("残業する", "He does overtime work; two overtime requests.", "ja", "en"),
    ] {
        let (code, out) = apply(g, src, tgt, from, to);
        assert!(code == 0 && rules(&out).is_empty(), "{tgt}: {out}");
    }
    for (src, tgt, from, to) in [
        ("máy chủ mới", "新しいサーバーです。サーバを再起動する。", "vi", "ja"),
        ("残業する", "Tôi làm thêm giờ, tuần sau lại làm thêm.", "ja", "vi"),
        ("残業する", "Overtime work is paid; overtime is not rare.", "ja", "en"),
    ] {
        let (code, out) = apply(g, src, tgt, from, to);
        assert!(code == 1 && has(&out, "A02"), "{tgt}: {out}");
    }
    // the same for a source term that stands only inside a longer one
    let g = "| ja | vi |\n|---|---|\n| 注文 | đơn hàng |\n| 注文書 | phiếu đặt hàng |\n";
    let (code, out) = apply(g, "注文書を印刷する。", "In phiếu đặt hàng.", "ja", "vi");
    assert_eq!(code, 0, "{out}");
    let (_, out) = apply(g, "注文書を印刷し、注文を確認する。", "In phiếu đặt hàng rồi xem lại.", "ja", "vi");
    assert!(out.contains("A01") && out.contains("\"注文\" is in the source"), "{out}");
}

#[test]
fn a_term_only_inside_a_longer_term_of_the_target_is_looked_at() {
    let g = "| ja | vi |\n|---|---|\n| 在庫 | tồn kho |\n| 在庫管理 | quản lý tồn kho |\n| 在庫表 | bảng tồn kho |\n";
    let src = "在庫管理の画面で在庫を確認する。";
    let (code, out) = apply(g, src, "Xem ở màn hình quản lý tồn kho.", "ja", "vi");
    assert!(code == 0 && out.contains("CHECK A01") && out.contains("\"tồn kho\" only inside a longer term"), "{out}");
    for (src, tgt) in [
        (src, "Xem tồn kho ở màn hình quản lý tồn kho."),
        ("在庫管理の画面を開く。", "Mở màn hình quản lý tồn kho."),
        // the longer term is not in the source: the words of the translator
        ("在庫を表にする。", "Lập bảng tồn kho."),
    ] {
        let (code, out) = apply(g, src, tgt, "ja", "vi");
        assert!(code == 0 && !has(&out, "A01"), "{tgt}: {out}");
    }
    let (code, out) = apply(g, src, "Xem ở màn hình kho.", "ja", "vi");
    assert!(code == 1 && out.contains("FAIL A01"), "{out}");
}

#[test]
fn candidates_of_kanji_and_of_vietnamese_syllables() {
    let ja = "出荷指示画面を開き、検収一覧を確認する。必要な場合は在庫サーバーを停止する。\n\
              出荷指示画面でエラーが出た場合は、必要に応じて在庫サーバーを停止する。検収一覧の2日分を田中さんが見る。2日分、田中さん。\n";
    let (_, out) = run(&[("d.md", ja)], &["extract", "d.md", "--lang", "ja"]);
    for term in ["出荷指示画面", "検収一覧", "在庫サーバー", "停止"] {
        assert!(out.contains(&format!("CANDIDATE 2 {term}\n")) || out.ends_with(&format!("CANDIDATE 2 {term}\n")), "{term}: {out}");
    }
    for word in [" 場合", " 必要", " 日分", " 田中", " 確認", " 出荷\n", " 在庫\n"] {
        assert!(!out.contains(word), "{word}: {out}");
    }
    let vi = "Phiếu xuất kho được lập khi đơn hàng đã duyệt. Người lập phiếu xuất kho kiểm tra tồn kho tối thiểu.\n\
              Nếu dưới tồn kho tối thiểu, hệ thống gửi cảnh báo. Phiếu xuất kho in hai bản. Tồn kho tối thiểu do trưởng kho đặt.\n";
    let (_, out) = run(&[("d.md", vi)], &["extract", "d.md", "--lang", "vi"]);
    let want = "glossary_check extract: 2 candidate(s)\nCANDIDATE 3 tồn kho tối thiểu\nCANDIDATE 3 phiếu xuất kho\n";
    assert_eq!(out, want);
    let many: String = (b'a'..=b'z').map(|c| format!("máy {0}, máy {0}\n", (c as char).to_string().repeat(3))).collect::<String>()
        + &(b'a'..=b'z').map(|c| format!("kho {0}ở, kho {0}ở\n", (c as char).to_string().repeat(3))).collect::<String>();
    let (_, out) = run(&[("d.md", &many)], &["extract", "d.md", "--lang", "vi"]);
    assert!(out.starts_with("glossary_check extract: 52 candidate(s), the 30 most frequent shown (all: --limit 0)\n"), "{out}");
    assert_eq!(out.lines().count(), 31);
    let (_, out) = run(&[("d.md", &many)], &["extract", "d.md", "--lang", "vi", "--limit", "0"]);
    assert_eq!(out.lines().count(), 53);
}
