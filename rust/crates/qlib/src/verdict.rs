//! The verdict line of a review report, for the report checkers of q-review and the review ticket of q-flow:
//! `Verdict: PASS | PASS WITH COMMENTS | FAIL | NOT JUDGED`. The word stays English in every language; the label may be
//! the Vietnamese or Japanese one of the review record sheet.

use crate::re::{StaticRe, flags};
use crate::{re_static, text};

/// The four words, the longer one before the one it starts with.
pub const WORDS: [&str; 4] = ["PASS WITH COMMENTS", "NOT JUDGED", "PASS", "FAIL"];

// 1 = a label of the verdict itself, 2 = a label that a review also uses for other things (`Result: 12 passed`), 3 = what
// stands after it. `Previous verdict:` and `Verdict (round 1):` are no label.
re_static!(LABEL, r"^[\s#*_\-+]*(?:\d+[.)]\s*)?[*_]*(?:(?:(?:the|my|our|final|overall|review|reviewer'?s?|general)\s+){0,3}(verdict)|(kết\s+luận)|(?:最終|総合|レビュー)*(判定|結論)|(?:(?:the|my|our|final|overall|review|general)\s+){0,3}(result|conclusion|decision|outcome|recommendation|overall)|(kết\s+quả|đánh\s+giá|quyết\s+định)|(?:最終|総合|レビュー)*(結果|評価|総評|総合))(?:\s+(?:cuối\s+cùng|cuối|chung|tổng\s+thể|review|summary))*(?:\s*[(（](?!\s*(?:round|earlier|previous|before|lần|vòng|trước|cũ|前|\d))[^)）]*[)）])?[\s*_`]*(?:[:：]\s*(.*))?$", flags::I);
re_static!(FENCE, r"^\s{0,3}(`{3,}|~{3,})(.*)$", 0);
// A pass that is taken back: `NOT PASS`, `chưa PASS`, `PASS不可`, `PASS: no`, `PASS only if ...`.
re_static!(DENIED, r"(?:\b(?:not|no|never|cannot|without|neither|hardly)|n't|n’t|không|chưa|未|非)\s*(?:(?:a|an|yet|be|to|can|được|thể|cho|phải|là)\s+){0,3}[*_`'\x22“]*pass(?:ed)?\b|\bpass(?:ed)?[*_`'\x22”]*\s*(?:[はがとも]*\s*(?:不可|なら|でき(?:ない|ません)|でき(?:ず)|しない|しません|ではな|ではあり|言えな|言えません|見送)|(?:is\s+|was\s+)?(?:not|cannot|denied|withheld|refused|rejected|impossible|revoked)\b(?!\s+(?:reviewed|checked|judged))|(?:không|chưa)\s+(?:được|thể|đạt|hợp\s+lệ)|[:=?？]\s*(?:no|không|false|いいえ)\s*(?:$|[.,;])|(?:only\s+)?(?:if|once|unless)\b|only\s+(?:after|when)\b|(?:nếu|với\s+điều\s+kiện|条件付き))", flags::I);
// Words of a fail, wherever they stand in the first sentence after a label.
re_static!(FAILS, r"(?-i:(?<!\b0 )(?<!\bno )(?<!\bNo )(?<!earlier )(?<!previous )(?<!former )(?<!old )(?<!không có )(?<!không )(?<!前回の)\bFAIL(?:ED|S|URE|URES)?\b(?!\s*[:：=]?\s*0\b)(?!\s*(?:なし|はない|cũ|trước))|\bNOT JUDGED\b)|(?:không|chưa)\s+đạt\b(?!\s*[:：=]?\s*0\b)|không\s+(?:nên\s+|được\s+)?(?:release|phát\s+hành|merge)|不合格(?!\s*(?:なし|0))|未達|(?:リリース|マージ|承認)不可|差し戻し|\b(?:not|isn't)\s+(?:yet\s+)?(?:approved|acceptable|releasable)\b|\b(?:do|must|should|can)\s*(?:not|n't)\s+(?:be\s+)?(?:releas|merg|ship)\w*", flags::I);
// Words that a review also uses for the work of the code ("bad input is rejected"): only as the whole start.
re_static!(FAIL_FIRST, r"^\W*(?:(?:overall\W+)?fail(?:ed|s|ure)?\b(?![-_]\w)(?!\s*[:：=]?\s*0\b)|(?:reject(?:ed)?|request\s+changes|changes\s+(?:requested|required|needed)|needs\s+(?:changes|work)|từ\s+chối|chưa\s+qua|không\s+qua|cần\s+sửa(?:\s+lại)?|却下|不可|要修正|NG)(?:\W|$)(?:\W*$|[^\w]))", flags::I);
re_static!(PASSES, r"^\W*(?:pass(?:ed)?(?:\s+with\s+comments)?\b|fix-verified\b|đạt\b|合格)", flags::I);

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&LABEL, &FENCE, &DENIED, &FAILS, &FAIL_FIRST, &PASSES]
}

fn hit(pattern: &'static StaticRe, s: &str) -> bool {
    pattern.get().is_some_and(|r| r.is_match(s))
}

/// The first sentence: what comes after it explains the verdict and may name an earlier FAIL.
fn sentence(value: &str) -> &str {
    let end = [". ", "。", ".\t"].iter().filter_map(|m| value.find(m)).min().unwrap_or(value.len());
    value.get(..end).unwrap_or(value)
}

/// Does `value` (what stands after a label, or a line that is a verdict) say that the work does not pass?
pub fn fails(value: &str) -> bool {
    let first = sentence(value);
    hit(&FAILS, first) || hit(&FAIL_FIRST, first) || hit(&DENIED, first)
}

/// Does `value` start with a word that lets the work pass, and take nothing back? `PASS | FAIL` is a template.
pub fn passes(value: &str) -> bool {
    hit(&PASSES, value) && !fails(value) && word(value) != Some("FAIL") && !choice(value)
}

fn choice(value: &str) -> bool {
    let v = value.to_uppercase();
    v.contains("PASS") && v.contains("FAIL") && v.contains(['|', '/'])
}

/// One verdict line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// One of `WORDS`; `None` = the line says something else, or takes a PASS back.
    pub word: Option<&'static str>,
    /// What stands after the label.
    pub text: String,
    /// The label is `Result`, `Kết quả`, `総合` or the like: such a line is here only when it decides something.
    pub wide: bool,
}

/// The word at the start of `value`; Markdown marks and symbols before it do not count. `PASS | FAIL` (a template that
/// nobody filled in) and `PASS不可` are no word.
pub fn word(value: &str) -> Option<&'static str> {
    let clean = text::split_ws(value.trim_start_matches(|c: char| !c.is_alphanumeric())).join(" ");
    let found = WORDS.into_iter().find(|w| clean.get(..w.len()).is_some_and(|v| v.eq_ignore_ascii_case(w)))?;
    let rest = clean.get(found.len()..).unwrap_or_default();
    let choice = matches!(rest.trim_start().chars().next(), Some('|' | '/'));
    let taken_back = found.starts_with("PASS") && fails(value);
    (!choice && !taken_back && !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')).then_some(found)
}

/// The text of a cell without the marks around it: `**✅ Met**` is `Met`.
pub fn bare(cell: &str) -> String {
    text::split_ws(cell.trim_matches(|c: char| !c.is_alphanumeric())).join(" ")
}

/// The lines that the reviewer wrote: no quote (`>`), no code fence. A review quotes test output, and passages that try to
/// steer it. A fence that nobody closes is none. A report that is quoted or fenced as a whole is read as it stands.
pub fn own(report: &str) -> Vec<&str> {
    let all: Vec<&str> = text::splitlines(report, false);
    let Some(fence) = FENCE.get() else { return all };
    let mark = |line: &str| fence.search(line).map(|m| (m.group_str(1).to_owned(), text::strip(m.group_str(2)).is_empty()));
    let (mut mine, mut i) = (Vec::new(), 0);
    while let Some(line) = all.get(i) {
        i += 1;
        if let Some((open, _)) = mark(line) {
            let shuts = |l: &&str| mark(l).is_some_and(|(m, bare)| bare && m.starts_with(open.as_str()));
            if let Some(n) = all.iter().skip(i).position(shuts) {
                i += n + 1;
                continue;
            }
        }
        if !line.trim_start().starts_with('>') {
            mine.push(*line);
        }
    }
    if mine.iter().all(|l| text::strip(l).is_empty()) {
        // the marks of the quote go, so that a label is found
        return all.into_iter().map(|l| l.trim_start_matches(|c: char| c == '>' || c.is_whitespace())).collect();
    }
    mine
}

/// Every verdict line of a report, in order. A quoted or fenced one is none.
pub fn lines(report: &str) -> Vec<Said> {
    let Some(label) = LABEL.get() else { return Vec::new() };
    let report = text::nfc(report);
    let own = own(&report);
    let mut found = Vec::new();
    for (i, line) in own.iter().enumerate() {
        let Some(m) = label.search(line) else { continue };
        let wide = [4, 5, 6].into_iter().any(|g| m.group(g).is_some());
        let alone = m.group(7).is_none_or(|v| bare(v).is_empty());
        let value = if alone {
            // the label as a heading of its own: the word is the next line with text
            let next = own.iter().skip(i + 1).map(|l| text::strip(l)).find(|l| !l.is_empty());
            next.filter(|v| !v.starts_with(['|', '#']) && (word(v).is_some() || fails(v)))
        } else {
            m.group(7).map(text::strip)
        };
        let Some(value) = value.or_else(|| m.group(7).filter(|_| m.group(1).is_some())) else { continue };
        let said = Said { word: word(value), text: value.to_owned(), wide };
        // "Kết luận:" and "結論：" also open a usual sentence, and "Result:" the result of a test
        if m.group(1).is_some() || said.word.is_some() || fails(value) || passes(value) {
            found.push(said);
        }
    }
    found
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
            ("> Verdict: PASS", "PASS"), // the whole report is a quote
            ("```\n# Review\nVerdict: FAIL\n```", "FAIL"),
            ("Final verdict: FAIL", "FAIL"),
            ("Verdict: PASS, no findings", "PASS"),
            ("Verdict: PASS. The earlier FAIL is fixed.", "PASS"),
            ("Kết luận cuối cùng: PASS, không có lỗi", "PASS"),
            ("総合判定: PASS", "PASS"),
        ] {
            assert_eq!(words(report), [Some(want)], "{report}");
        }
        for unknown in ["Verdict: APPROVED", "Verdict: Đạt", "Verdict: PASSED", "Verdict: PASS | FAIL", "Verdict:", "Verdict: NOT PASS", "Verdict: chưa PASS",
            "判定: PASS不可", "Kết luận: KHÔNG ĐẠT", "Result: FAILED, do not release", "総合: 不合格", "Verdict: PASS only if AC-2 is fixed",
            "Verdict: PASS on style, FAIL on AC-2", "Verdict: PASS không được", "## Final verdict\n\nNot approved."] {
            assert_eq!(words(unknown), [None], "{unknown}");
        }
        for none in ["", "Kết luận: tài liệu cần sửa.", "結論：修正が必要", "| Item | Verdict |", "## Verdict\nThe text.",
            "Previous verdict: FAIL", "Verdict (round 1): FAIL", "Result: 12 passed, 0 FAIL", "Kết quả: 3 file đã đọc", "a\n> Verdict: PASS",
            "a\n```\nVerdict: PASS\n```", "Result: no FAIL", "結果: 指摘なし"] {
            assert_eq!(words(none), [], "{none}");
        }
    }

    #[test]
    fn what_passes_and_what_fails() {
        for yes in ["PASS", "**PASS**", "PASS no findings", "PASS after the second look", "FIX-VERIFIED", "Đạt", "合格", "PASS, không có lỗi", "PASS (0 FAIL)",
            "PASS. Security was not checked.", "PASS, not reviewed: docs", "PASS, bad input is rejected", "PASS with comments"] {
            assert!(passes(yes) && !fails(yes), "{yes}");
        }
        for no in ["NOT PASS", "not a PASS", "chưa PASS", "không PASS", "PASS不可", "PASSできない", "PASS: no", "PASS is not possible", "không đạt",
            "chưa đạt", "FAIL", "Rejected.", "Request changes: AC-2", "từ chối", "却下", "リリース不可", "Failed", "不合格", "do not release", "PASS if AC-2 is fixed", "PASS / FAIL"] {
            assert!(!passes(no), "{no}");
        }
        for open in ["12 passed", "no failure", "fail-safe default kept", "the log is read", "rejected input is logged", "bad input is rejected", "không đạt: 0"] {
            assert!(!passes(open) && !fails(open), "{open}");
        }
        assert_eq!(own("a\n```\nb\n```\n> c\nd\n```\ne"), ["a", "d", "```", "e"]);
    }

    #[test]
    fn a_cell_without_its_marks() {
        for (cell, want) in [("**✅ Met**", "Met"), ("`Not  met`", "Not met"), ("Chưa đạt", "Chưa đạt"), ("—", "")] {
            assert_eq!(bare(cell), want);
        }
    }
}
