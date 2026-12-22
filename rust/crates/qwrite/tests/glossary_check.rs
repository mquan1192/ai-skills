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
