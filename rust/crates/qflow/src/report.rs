//! What the review report behind a PASS says itself. `ticket done` compares it with the note of the ticket: a report
//! that ends in FAIL, or holds an item `Not met`, is no proof for a PASS, and neither is one without any `file:line`.
//!
//! Two forms are read (skill `card`, solo.md section 5; skill `q-review:code`, report-format.md): one row for each
//! acceptance item (Met / Not met / …), findings, and the verdict, as the last line `PASS` or `FAIL` or as the line
//! `Verdict: …`. The text proves nothing about who wrote it.

use qlib::err::QErr;
use qlib::re::{Re, StaticRe, flags};
use qlib::verdict::{self, bare};
use qlib::{re_static, text};

re_static!(PLACE, r"(?:[^\s:|`]*[./\\][^\s:|`]*|\w*file):\d+|\w\.\w+[^|\n]*?\bL\d+", flags::I);
re_static!(RULE_ROW, r"^[\s|:\-]*-{3,}[\s|:\-]*$", 0);
// An item in a list: `- AC-1: Not met (src/a.rs:3)`; `Not met: 0` is a count.
re_static!(LIST_ITEM, r"^\s*(?:[-*+]|\d+[.)])\s.*(?:[:：]|\s[—–-])\s*[*_`]*(Not met|Partly|Không đạt|Chưa đạt|未達)[*_`]*(?!\s*[:：]?\s*(?:\d|none))(?:\W|$)", flags::I);
re_static!(FINDING_ID, r"^(?:CR|DR|R)-\d+$", 0);
re_static!(CRITICAL, r"^[\s\-*+#|]*critical\b[^:：]*[:：](?!\s*(?:0|none|no\b|không|なし))", flags::I);
re_static!(PASS_WORD, r"\b(?:PASS(?:ED)?|FIX-VERIFIED)\b|^\W*ĐẠT\b|^\W*合格", 0);
re_static!(FAIL_WORD, r"(?<!\b0 )(?<!\bno )\bFAIL(?:ED|S)?\b|\bNOT JUDGED\b|(?i:không đạt|chưa đạt)|不合格", 0);

/// A cell or an item that says "not done".
const OPEN: [&str; 7] = ["not met", "partly", "not fixed", "không đạt", "chưa đạt", "đạt một phần", "未達"];

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&PLACE, &RULE_ROW, &LIST_ITEM, &FINDING_ID, &CRITICAL, &PASS_WORD, &FAIL_WORD]
}

fn re(pattern: &'static StaticRe) -> Result<&'static Re, QErr> {
    pattern.try_get().map_err(Clone::clone)
}

/// What a report says against a PASS.
#[derive(Debug, Default)]
pub struct Read {
    /// Why it cannot carry a PASS; empty = it can.
    pub against: Vec<String>,
    /// What the session should look at.
    pub notes: Vec<String>,
}

/// The first words of a line, for a message.
fn shown(line: &str) -> String {
    let line = text::split_ws(line).join(" ");
    let cut = text::slice(&line, 0, Some(80));
    if cut.len() < line.len() { format!("{cut}...") } else { line }
}

pub fn read(report: &str) -> Result<Read, QErr> {
    let report = text::nfc(report);
    let lines: Vec<&str> = report.lines().filter(|l| !text::strip(l).is_empty()).collect();
    let mut res = Read::default();
    // the verdict lines, a line that is only PASS or FAIL, and the last line when it holds one of the two
    let said = verdict::lines(&report);
    for s in said.iter().filter(|s| !matches!(s.word, Some("PASS" | "PASS WITH COMMENTS"))) {
        // `FIX-VERIFIED` is a word of the ticket, not of a report format
        if !re(&PASS_WORD)?.is_match(&s.text) || s.word.is_some() || re(&FAIL_WORD)?.is_match(&s.text) {
            res.against.push(format!("its verdict is '{}'", shown(&s.text)));
        }
    }
    let last = lines.last().map(|l| text::strip(l)).filter(|l| !l.starts_with('|')).unwrap_or_default();
    let (pass, fail) = (re(&PASS_WORD)?.is_match(last), re(&FAIL_WORD)?.is_match(last));
    let alone = |words: &[&str]| lines.iter().find(|l| words.contains(&bare(l).as_str()));
    if let Some(line) = alone(&["FAIL", "FAILED"]) {
        res.against.push(format!("it has the line '{}'", shown(line)));
    } else if fail && !pass && said.is_empty() {
        res.against.push(format!("its last line is '{}'", shown(last)));
    } else if said.is_empty() && !pass && alone(&["PASS", "FIX-VERIFIED"]).is_none() {
        res.notes.push("the report has no verdict of its own (last line PASS or FAIL, or 'Verdict: ...')".into());
    }
    // the rows: a cell after the first one, so that a count (`| Not met | 0 |`) does not match; no head of a table
    let mut unmet = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let row = text::lstrip(line).starts_with('|');
        if row && !lines.get(i + 1).is_some_and(|next| RULE_ROW.get().is_some_and(|r| r.is_match(next))) {
            let cells: Vec<String> = text::strip(line).trim_matches('|').split('|').map(bare).collect();
            let open = cells.iter().skip(1).any(|c| OPEN.contains(&c.to_lowercase().as_str()));
            let grave = cells.first().is_some_and(|c| FINDING_ID.get().is_some_and(|r| r.is_match(c)))
                && cells.get(1).is_some_and(|c| c == "Critical" || c == "Major");
            if open || grave {
                unmet.push(*line);
            }
        } else if !row && re(&LIST_ITEM)?.is_match(line) {
            unmet.push(line);
        } else if !row && re(&CRITICAL)?.is_match(line) {
            res.notes.push(format!("look at '{}'", shown(line)));
        }
    }
    if let Some(first) = unmet.first() {
        res.against.push(format!("{} row(s) or item(s) are open, the first: '{}'", unmet.len(), shown(first)));
    }
    if res.against.is_empty() && !re(&PLACE)?.is_match(&report) {
        res.against.push("it names no place in the files (file:line), so nothing shows what was read".into());
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    /// Reports as a reviewer writes them, in three languages and both forms.
    const GOOD: &[&str] = &[
        "| Item | Verdict | Evidence |\n|---|---|---|\n| AC-1 | Met | src/lib.rs:7 |\n\nFindings: none\nNot judged: none\nPASS\n",
        "| AC-1 | Met | src/lib.rs:7 |\n| AC-2 | Cannot verify | no log given |\n- Minor: src/lib.rs:9 a name\n\n**PASS**\n",
        "# Code review: x\n\nVerdict: PASS WITH COMMENTS. One Minor.\n\n| AC-1 | Met | src/a.py:4 | |\n\
         | CR-01 | Minor | r | src/a.py:4 | q | f |\n\n| Axis | Critical | Major |\n|---|---|---|\n| R | 0 | 0 |\n\
         axis S: Met 1, Partly 0, Not met 0, Not checked 0\n",
        "| Tiêu chí | Kết quả | Bằng chứng |\n|---|---|---|\n| AC-1 | Đạt | src/đơn.rs:7 |\n\nCritical: không có\nKết luận: PASS\n",
        "| 項目 | 判定 | 根拠 |\n|---|---|---|\n| AC-1 | Met | src/lib.rs:7 |\n\n判定：PASS\n",
        "| Status | Count |\n|---|---|\n| Met | 3 |\n| Not met | 0 |\n\nsrc/a.rs:1 read\n- Not met: 0\n- Summary: Not met: none\nCritical: none\nPASS\n",
        "All three were closed: src/a.rs:3.\nVerdict: FIX-VERIFIED\n",
        "| AC-1 | Met | src/a.rs:1 |\nPASS\n\nTests of the author: 12 passed, 0 FAIL\n",
        "Read Makefile:3.\nSkills opened: none\nPASS, no finding\n",
        "report.md §2 L41 is right now.\nPASS\n",
        "| Met | Not met | Note |\n|---|---|---|\n| 2 | 0 | src/a.rs:2 |\nPASS\n",
    ];

    #[test]
    fn a_report_that_carries_a_pass() {
        for report in GOOD {
            let r = read(report).unwrap();
            assert!(r.against.is_empty() && r.notes.is_empty(), "{report}\n{r:?}");
        }
    }

    #[test]
    fn a_report_against_a_pass() {
        for (report, want) in [
            ("PASS\n", "it names no place"),
            ("No findings.\n**PASS**", "it names no place"),
            ("| AC-1 | Met | src/lib.rs:7 |\nFAIL\n", "it has the line 'FAIL'"),
            ("src/lib.rs:7 sai\n**FAIL**\nReviewer: opus\n", "it has the line '**FAIL**'"),
            ("src/lib.rs:7 is wrong\nResult: FAILED, do not release", "its last line is"),
            ("src/lib.rs:7 sai\nKẾT LUẬN CHUNG LÀ KHÔNG ĐẠT", "its last line is"),
            ("src/lib.rs:7\n不合格", "its last line is"),
            ("Verdict: FAIL\n\nsrc/lib.rs:7\n", "its verdict is 'FAIL'"),
            ("Verdict: NOT JUDGED. No log.\n\nsrc/lib.rs:7\n", "its verdict is 'NOT JUDGED"),
            ("Verdict: APPROVED\n\nsrc/lib.rs:7\n", "its verdict is 'APPROVED'"),
            ("Verdict: PASS\n\nsrc/lib.rs:7\nFAIL\n", "it has the line 'FAIL'"),
            ("| AC-1 | Not met | src/lib.rs:7 |\nPASS\n", "1 row(s) or item(s) are open"),
            ("| AC-1 | ❌ **Not Met** | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("| AC-1 | Partly | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("| AC-1 | Chưa đạt | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("- AC-1: Met (src/a.rs:2)\n- AC-2: Not met (src/a.rs:3)\nPASS\n", "1 row(s)"),
            ("2. AC-2 rounding — **Not met**\nsrc/a.rs:3\nPASS\n", "1 row(s)"),
            ("| CR-01 | Major | r | src/a.py:4 | q | f |\nVerdict: PASS\n", "1 row(s)"),
            ("| 1 | CR-01 | Not fixed | src/a.py:4 |\nVerdict: PASS\n", "1 row(s)"),
        ] {
            let r = read(report).unwrap();
            assert!(r.against.first().is_some_and(|a| a.contains(want)), "{report}\n{r:?}");
        }
    }

    #[test]
    fn doubts_are_notes() {
        for (report, want) in [
            ("src/a.rs:3 is right.\n", "no verdict of its own"),
            ("Critical: src/a.rs:7 rounds down\nPASS\n", "look at 'Critical: src/a.rs:7"),
        ] {
            let r = read(report).unwrap();
            assert!(r.against.is_empty() && r.notes.iter().any(|n| n.contains(want)), "{report}\n{r:?}");
        }
    }
}
