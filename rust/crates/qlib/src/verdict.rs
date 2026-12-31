//! The verdict line of a review report, for the report checkers of q-review and the review ticket of q-flow:
//! `Verdict: PASS | PASS WITH COMMENTS | FAIL | NOT JUDGED`. The word stays English in every language; the label may be
//! the Vietnamese or Japanese one of the review record sheet.

use crate::re::{StaticRe, flags};
use crate::{re_static, text};

/// The four words, the longer one before the one it starts with.
pub const WORDS: [&str; 4] = ["PASS WITH COMMENTS", "NOT JUDGED", "PASS", "FAIL"];

re_static!(LABEL, r"^[\s#*_\-]*(?:\d+[.)]\s*)?[*_]*(verdict|kết\s+luận|判定|結論)[\s*_`]*(?:[:：]\s*(.*))?$", flags::I);
re_static!(FENCE, r"^\s*(?:```|~~~)", 0);

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&LABEL, &FENCE]
}

/// One verdict line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// One of `WORDS`; `None` = the line says something else.
    pub word: Option<&'static str>,
    /// What stands after the label.
    pub text: String,
}

/// The word at the start of `value`; Markdown marks and symbols before it do not count. `PASS | FAIL` (a template that
/// nobody filled in) is no word.
pub fn word(value: &str) -> Option<&'static str> {
    let value = text::split_ws(value.trim_start_matches(|c: char| !c.is_alphanumeric())).join(" ");
    let found = WORDS.into_iter().find(|w| value.get(..w.len()).is_some_and(|v| v.eq_ignore_ascii_case(w)))?;
    let rest = value.get(found.len()..).unwrap_or_default();
    let choice = matches!(rest.trim_start().chars().next(), Some('|' | '/'));
    (!choice && !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')).then_some(found)
}

/// The text of a cell without the marks around it: `**✅ Met**` is `Met`.
pub fn bare(cell: &str) -> String {
    text::split_ws(cell.trim_matches(|c: char| !c.is_alphanumeric())).join(" ")
}

/// Every verdict line of a report, in order. A line in a quote (`>`) or in a code fence counts only when there is no
/// other: a review may quote a passage that tries to steer it.
pub fn lines(report: &str) -> Vec<Said> {
    let (Some(label), Some(fence)) = (LABEL.get(), FENCE.get()) else { return Vec::new() };
    let report = text::nfc(report);
    let all: Vec<&str> = text::splitlines(&report, false);
    let (mut plain, mut quoted, mut fenced) = (Vec::new(), Vec::new(), false);
    for (i, line) in all.iter().enumerate() {
        if fence.is_match(line) {
            fenced = !fenced;
            continue;
        }
        let bare = line.trim_start_matches(|c: char| c == '>' || c.is_whitespace());
        let Some(m) = label.search(bare) else { continue };
        let value = match m.group(2) {
            Some(v) => text::strip(v),
            // the label as a heading of its own: the word is the next line with text
            None => match all.iter().skip(i + 1).map(|l| text::strip(l)).find(|l| !l.is_empty()) {
                Some(next) if word(next).is_some() => next,
                _ => continue,
            },
        };
        let said = Said { word: word(value), text: value.to_owned() };
        // "Kết luận:" and "結論：" also open a usual sentence
        if said.word.is_none() && !m.group_str(1).eq_ignore_ascii_case("verdict") {
            continue;
        }
        let quote = fenced || line.trim_start().starts_with('>');
        if quote { &mut quoted } else { &mut plain }.push(said);
    }
    if plain.is_empty() { quoted } else { plain }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(report: &str) -> Vec<Option<&'static str>> {
        lines(report).into_iter().map(|s| s.word).collect()
    }

    #[test]
    fn patterns_compile() {
        assert_eq!(crate::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn a_verdict_line_in_its_usual_forms() {
        for (report, want) in [
            ("# Review\n\nVerdict: PASS. Good.\n", "PASS"),
            ("Verdict: PASS WITH COMMENTS\n", "PASS WITH COMMENTS"),
            ("**Verdict:** FAIL. One Major finding.", "FAIL"),
            ("**Verdict: NOT JUDGED**", "NOT JUDGED"),
            ("## 1. Verdict: Fail", "FAIL"),
            ("- Verdict: ❌ **FAIL**", "FAIL"),
            ("## Verdict\n\nPASS\n", "PASS"),
            ("**Kết luận**: PASS WITH COMMENTS", "PASS WITH COMMENTS"),
            ("判定：FAIL（重大 1 件）", "FAIL"),
            ("```\nVerdict: PASS\n```\nVerdict: FAIL\n> Verdict: PASS\n", "FAIL"),
            ("> Verdict: PASS", "PASS"),
        ] {
            assert_eq!(words(report), [Some(want)], "{report}");
        }
        for unknown in ["Verdict: APPROVED", "Verdict: Đạt", "Verdict: PASSED", "Verdict: PASS | FAIL", "Verdict:"] {
            assert_eq!(words(unknown), [None], "{unknown}");
        }
        for none in ["", "The verdict: FAIL", "Kết luận: tài liệu cần sửa.", "結論：修正が必要", "| Item | Verdict |", "## Verdict\nThe text."] {
            assert_eq!(words(none), [], "{none}");
        }
    }

    #[test]
    fn a_cell_without_its_marks() {
        for (cell, want) in [("**✅ Met**", "Met"), ("`Not  met`", "Not met"), ("Chưa đạt", "Chưa đạt"), ("—", "")] {
            assert_eq!(bare(cell), want);
        }
    }
}
