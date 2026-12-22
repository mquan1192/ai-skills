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
