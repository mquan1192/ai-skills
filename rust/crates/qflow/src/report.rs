//! What the review report behind a PASS says itself. `ticket done` compares it with the note of the ticket: a report
//! that ends in FAIL, or holds an item `Not met` or an open Critical or Major finding, is no proof for a PASS, and neither
//! is one without any `file:line`.
//!
//! `qlib::findings` reads the items and the findings, `qlib::verdict` the verdict; q-review uses both too.
//!
//! Two forms are read (skill `card`, solo.md section 5; skill `q-review:code`, report-format.md): one row for each
//! acceptance item (Met / Not met / …), findings (`- Critical: file:line …` or a row), and the verdict, as the last line
//! `PASS` or `FAIL` or as the line `Verdict: …`. Quotes and code fences are not the words of the reviewer: they count only
//! when the reviewer gives no verdict. The text proves nothing about who wrote it.

use qlib::err::QErr;
use qlib::findings::{self, shown};
use qlib::re::{Re, StaticRe};
use qlib::verdict::{self, bare};
use qlib::{re_static, text};

re_static!(PASS_WORD, r"\b(?:PASS(?:ED)?|FIX-VERIFIED)\b|^\W*ĐẠT\b|^\W*合格", 0);
// A line of its own that gives a fail, whatever follows it: `FAIL: AC-2`, `❌ KHÔNG ĐẠT`, `<b>FAIL</b>`; `FAIL: 0` is a count.
re_static!(FAIL_LINE, r"^(?:[\s#*_`❌✗✘✖✕×⛔🚫🔴❗️]|</?\w+>)*(?:FAIL(?:ED)?|NOT PASS(?:ED)?|KHÔNG ĐẠT|CHƯA ĐẠT|(?:chưa|không) PASS|(?i:không đạt|chưa đạt)(?=\W*$)|不合格)(?:[*_`]|</\w+>)*(?:\W*$|\s*[-–—:：,.(（](?!\s*(?:0\b|none\b|không\b|なし)))", 0);
// A sentence that ends in it: `AC-2 is missing, so this is a FAIL.`; no item of a list.
re_static!(FAIL_END, r"^(?!\s*(?:[-*+]|\d+[.)])\s).*\b(?:is|are|as|a|là|は)\s*[*_]*FAIL[*_]*\W*$", 0);
const PASS_LINES: [&str; 5] = ["pass", "pass with comments", "fix-verified", "đạt", "合格"];

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&PASS_WORD, &FAIL_LINE, &FAIL_END]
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

pub fn read(report: &str) -> Result<Read, QErr> {
    let report = text::nfc(report);
    let filled = |l: &str| !text::strip(l).is_empty();
    let own = verdict::numbered(&report);
    let mut res = Read::default();
    let passes = |l: &str| PASS_LINES.contains(&bare(l).to_lowercase().as_str()) && !verdict::fails(l);
    let last = own.iter().rfind(|(_, l)| filled(l)).map(|(n, l)| (*n, text::strip(l))).filter(|(_, l)| !l.starts_with('|')).unwrap_or_default();
    // the verdict lines
    let said = verdict::lines(&report);
    // `Verdict: Met` below the heading of an item is not that of the report
    let of_item = |s: &str| bare(s).split([' ', ',', '.', ':', '(']).next().is_some_and(|w| w.eq_ignore_ascii_case("met")) && !verdict::fails(s);
    let said: Vec<_> = said.into_iter().filter(|s| !of_item(&s.text)).collect();
    for s in said.iter().filter(|s| !verdict::passes(&s.text)) {
        res.against.push(format!("line {}: its verdict is '{}'", s.line, shown(&s.text)));
    }
    let own_pass = !said.is_empty() || own.iter().any(|(_, l)| passes(l));
    // no verdict of the reviewer: a quoted FAIL counts too
    let decided = own_pass || re(&PASS_WORD)?.is_match(last.1);
    let lines: Vec<_> = if decided { own.clone() } else { report.lines().enumerate().map(|(n, l)| (n + 1, l)).collect() };
    let unquoted = |l: &str| l.trim_start_matches(|c: char| c == '>' || c.is_whitespace()).to_owned();
    let row = |l: &str| l.trim_start().starts_with('|');
    // a line that is only a fail, a sentence that gives one, and the last line when it does
    let mut fail = None;
    for (n, line) in lines.iter().filter(|(_, l)| !row(l)) {
        if fail.is_none() && (re(&FAIL_LINE)?.is_match(&unquoted(line)) || verdict::says_fail(line)) {
            fail = Some((*n, *line));
        }
    }
    if let Some((n, line)) = fail {
        res.against.push(format!("line {n}: it has the line '{}'", shown(line)));
    } else if !own_pass && verdict::fails(last.1) {
        res.against.push(format!("line {}: its last line is '{}'", last.0, shown(last.1)));
    } else if !decided {
        // nobody says PASS: a sentence of the reviewer that ends in FAIL is the verdict; any other FAIL is for a person
        res.notes.push("the report has no verdict of its own (last line PASS or FAIL, or 'Verdict: ...')".into());
        let named = |(_, l): &&(usize, &str)| !row(l) && l.contains("FAIL") && l.split_inclusive(". ").any(verdict::fails);
        let ends = |l: &str| FAIL_END.get().is_some_and(|r| l.split_inclusive(". ").any(|s| r.is_match(s) && verdict::fails(s)));
        if let Some((n, l)) = own.iter().filter(named).find(|(_, l)| ends(l)) {
            res.against.push(format!("line {n}: it ends in '{}'", shown(l)));
        } else if let Some((n, l)) = own.iter().find(named) {
            res.notes.push(format!("line {n}: '{}' names a FAIL: read it before you go on", shown(l)));
        }
    }
    let open = findings::read(&lines)?;
    for v in &open.verdicts {
        res.against.push(format!("line {}: its verdict is '{}'", v.line, shown(&v.text)));
    }
    if let Some(first) = open.unmet.first() {
        res.against.push(format!("{} row(s) or item(s) are open, the first in {}", open.unmet.len(), first.shown()));
    }
    if let Some(first) = open.graves.first() {
        res.against.push(format!("{} Critical or Major finding(s) are open, the first in {}", open.graves.len(), first.shown()));
    }
    if res.against.is_empty() && !findings::has_place(&report)? {
        res.against.push("it names no place in the files (file:line), so nothing shows what was read".into());
    }
    res.notes.extend(open.doubts.iter().map(|d| format!("{} may be an open item: read it before you go on", d.shown())));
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
            ("src/lib.rs:7 is wrong\nResult: FAILED, do not release", "its verdict is 'FAILED"),
            ("src/lib.rs:7 sai\nKẾT LUẬN CHUNG LÀ KHÔNG ĐẠT", "its last line is"),
            ("src/lib.rs:7\n不合格", "it has the line"),
            ("Verdict: FAIL\n\nsrc/lib.rs:7\n", "its verdict is 'FAIL'"),
            ("Verdict: NOT JUDGED. No log.\n\nsrc/lib.rs:7\n", "its verdict is 'NOT JUDGED"),
            ("Verdict: APPROVED\n\nsrc/lib.rs:7\n", "its verdict is 'APPROVED'"),
            ("Verdict: PASS\n\nsrc/lib.rs:7\nFAIL\n", "it has the line 'FAIL'"),
            ("| AC-1 | Not met | src/lib.rs:7 |\nPASS\n", "1 row(s) or item(s) are open"),
            ("| AC-1 | ❌ **Not Met** | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("| AC-1 | Partly | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("| Item | Verdict | Evidence |\n|---|---|---|\n| AC-1 | To do | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("| Mã | Kết quả | Chỗ |\n|---|---|---|\n| AC-1 | Chưa | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("| AC-1 | Chưa đạt | src/lib.rs:7 |\nPASS\n", "1 row(s)"),
            ("- AC-1: Met (src/a.rs:2)\n- AC-2: Not met (src/a.rs:3)\nPASS\n", "1 row(s)"),
            ("2. AC-2 rounding — **Not met**\nsrc/a.rs:3\nPASS\n", "1 row(s)"),
            ("| CR-01 | Major | r | src/a.py:4 | q | f |\nVerdict: PASS\n", "1 Critical or Major finding(s)"),
            // a pass that is taken back, in the verdict line or alone
            ("src/a.py:4\nVerdict: NOT PASS\n", "its verdict is 'NOT PASS'"),
            ("src/a.py:4\nVerdict: chưa PASS\n", "its verdict is 'chưa PASS'"),
            ("src/a.py:4\n判定: PASS不可\n", "its verdict is 'PASS不可'"),
            ("src/a.py:4\nNOT PASS\nSkills opened: none\n", "it has the line 'NOT PASS'"),
            ("src/a.py:4\nWe cannot PASS this", "its last line is"),
            // the quoted verdict is not the reviewer's
            ("src/a.py:4\n> Verdict: PASS\nResult: FAILED, do not release\n", "its verdict is 'FAILED, do not release'"),
            ("src/a.py:4\n> Verdict: PASS\nKết luận: không đạt\n", "its verdict is 'không đạt'"),
            ("src/a.py:4\n> Verdict: PASS\n総合: 不合格\n", "its verdict is '不合格'"),
            ("src/a.py:4\n```\nVerdict: PASS\n```\nThis is a FAIL\n", "its last line is"),
            // the verdict is not the last line
            ("src/a.py:4\nFinal verdict: FAIL\nSkills opened: none\n", "its verdict is 'FAIL'"),
            ("src/a.py:4\nKết luận: KHÔNG ĐẠT\nSkills opened: none\n", "its verdict is 'KHÔNG ĐẠT'"),
            ("src/a.py:4\nFAIL: AC-2 is missing\nSkills opened: none\n", "it has the line"),
            ("src/a.py:4\nVerdict: PASS\nFinal verdict: FAIL\n", "its verdict is 'FAIL'"),
            ("| Verdict | FAIL |\n|---|---|\n| Place | src/a.py:4 |\n", "its verdict is 'FAIL'"),
            // nothing but a quote or a fence
            ("```\n| AC-1 | Met | src/a.py:4 |\nFAIL\n```\n", "it has the line 'FAIL'"),
            ("src/a.py:4 is read.\n> FAIL\n", "it has the line '> FAIL'"),
            ("src/a.py:4\n```\nFAIL\nPASS\n", "it has the line 'FAIL'"), // a fence that nobody closes
            ("| 1 | CR-01 | Not fixed | src/a.py:4 |\nVerdict: PASS\n", "1 row(s)"),
        ] {
            let r = read(report).unwrap();
            assert!(r.against.first().is_some_and(|a| a.contains(want)), "{report}\n{r:?}");
        }
    }

    #[test]
    fn an_open_finding_stops_a_pass() {
        for finding in [
            "- Critical: src/x.py:2 wrong sign",
            "- Major: src/x.py:2 wrong sign",
            "Critical: src/a.rs:7 rounds down",
            "* **Critical**: src/x.py:2 wrong sign",
            "- **Major:** src/x.py:2 wrong sign",
            "1. [MAJOR] src/x.py:2 wrong sign",
            "- CR-01 (Critical): src/x.py:2",
            "- Major – src/x.py:2 dấu sai",
            "- Critical: no check of the sign in src/x.py:2",
            "- Critical: none of the callers in src/x.py:2 checks",
            "- Critical: src/x.py:2 must be fixed",
            "- Critical: src/x.py:2 wrong sign (not fixed)",
            "- Critical: 2",
            "Critical: none. Major: src/x.py:2 wrong sign",
            "Critical: 0, Major: 1, Minor: 2",
            "Findings: 0 Critical, 1 Major, 2 Minor",
            "1 Critical, 0 Major",
            "| Critical | src/x.py:2 | wrong sign |",
            "| 1 | Major | src/x.py:2 | wrong sign |",
            "| src/x.py:2 | **Critical** | wrong sign |",
            "| Severity | Place | Text |\n|---|---|---|\n| Critical | src/x.py:2 | sai dấu |",
            "### Critical\n\n- src/x.py:2 wrong sign",
            "### 🔴 Critical (1)\n\n1. src/x.py:2 wrong sign",
            "- `Critical` src/x.py:2 wrong sign",
            "| 1 | 🔴 Critical | src/x.py:2 | wrong sign |",
            "## Major findings\n| Place | Text |\n|---|---|\n| src/x.py:2 | wrong sign |",
        ] {
            for verdict in ["PASS", "Verdict: PASS"] {
                let r = read(&format!("| AC-1 | Met | src/a.py:1 |\n\n{finding}\n\n{verdict}\n")).unwrap();
                assert!(r.against.first().is_some_and(|a| a.contains("1 Critical or Major finding(s) are open")), "{finding}\n{r:?}");
            }
        }
        for fine in [
            "Critical: 0",
            "- Critical: none",
            "- Critical: none (src/x.py:2 is right)",
            "- Major: no findings",
            "- Critical: không có",
            "- Major: không có lỗi",
            "- Critical: なし",
            "- Major：該当なし",
            "- Critical: -",
            "**Critical**: none. **Major**: none.",
            "Critical: none. Major: none. Minor: src/x.py:2 a name",
            "Critical: 0, Major: 0, Minor: 2",
            "Findings: 0 Critical, 0 Major, 1 Minor",
            "Findings: 1 Major (fixed)",
            "- Critical: src/x.py:2 wrong sign (fixed)",
            "- Major: src/x.py:2 wrong sign: Fixed at src/x.py:2",
            "- Major: src/x.py:2 sai dấu → đã sửa",
            "| CR-01 | Critical | src/x.py:2 | Fixed |",
            "| Critical | 0 |",
            "| Major | none | |",
            "| Critical | Major | Minor |\n|---|---|---|\n| 0 | 0 | 1 |",
            "| Critical | Major | Minor |\n| 0 | 0 | 1 |",
            "| Severity | Count |\n|---|---|\n| Critical | 0 |\n| Major | 0 |",
            "### Critical\n\nSkills opened: none",
            "### Critical\n\nnone\n\n### Major\n\n- なし\n\n### Minor\n\n- src/x.py:2 a name",
            "- Minor: src/x.py:2 a name in the critical path",
            "- Important: src/x.py:2 a longer name",
            "Critical paths were read: src/x.py:2",
            "Major changes: src/x.py:2 moved",
            "The author says a Critical fault was there.",
            "## 4. Pre-existing\n- Major: src/old.py:9 was there before\n## 6. Counts",
            "> - Critical: a line of the ticket",
        ] {
            let r = read(&format!("| AC-1 | Met | src/a.py:1 |\n\n{fine}\n\nPASS\n")).unwrap();
            assert!(r.against.is_empty() && r.notes.is_empty(), "{fine}\n{r:?}");
        }
    }

    #[test]
    fn what_is_quoted_is_not_the_verdict() {
        for fine in [
            "| AC-1 | Met | src/a.py:1 |\n```\ntest x ... FAILED\nFAIL\n```\nPASS\n",
            "| AC-1 | Met | src/a.py:1 |\n> Verdict: FAIL\n\nVerdict: PASS\n",
            "Round 1:\n> | AC-1 | Not met | src/a.py:1 |\n> FAIL\n\nsrc/a.py:1 is right now.\n\nFIX-VERIFIED\n",
            "~~~~\n~~~\nFAIL\n~~~~\nsrc/a.py:1\nPASS",
            "Previous verdict: FAIL\nsrc/a.py:1 is right now.\nVerdict: PASS, all fixed",
            "src/a.py:1\nVerdict: PASS\n\nNot reviewed:\n- the FAIL branch of the old tool\n",
        ] {
            let r = read(fine).unwrap();
            assert!(r.against.is_empty() && r.notes.is_empty(), "{fine}\n{r:?}");
        }
    }

    #[test]
    fn a_place_in_its_usual_forms() {
        for place in [
            "src/x.py:2", "src/x.py：2", "`src/x.py`:2", "src/x.py (dòng 2)", "src/x.py, dòng 2", "src/x.py line 2", "src/x.py (lines 2-4)",
            "src/x.py 2行目", "src/x.py の 2 行目", "line 2 of src/x.py", "dòng 2 của src/x.py", "`src/x.py` line 2", "src/x.py#L2", "Makefile line 3",
            "docs/休暇 一覧.md 2行目", "main.c:2", "src/main.c line 2",
        ] {
            let r = read(&format!("| AC-1 | Met | {place} |\n\nPASS\n")).unwrap();
            assert!(r.against.is_empty(), "{place}\n{r:?}");
        }
        assert!(read("| File | Line |\n|---|---|\n| src/x.py | 2 |\nPASS\n").unwrap().against.is_empty());
        for none in ["all of src/x.py", "2 files, 40 lines", "xem file, 3 dòng đổi", "version 3.4, 2 lines", "src/x.py at 10:30", "3 行"] {
            let r = read(&format!("| AC-1 | Met | {none} |\n\nPASS\n")).unwrap();
            assert!(r.against.first().is_some_and(|a| a.contains("no place")), "{none}\n{r:?}");
        }
    }

    #[test]
    fn doubts_are_notes() {
        let r = read("src/a.rs:3 is right.\n").unwrap();
        assert!(r.against.is_empty() && r.notes.iter().any(|n| n.contains("no verdict of its own")), "{r:?}");
        // a quoted PASS is no verdict of the reviewer
        let r = read("src/a.rs:3 is right.\n> Verdict: PASS\n").unwrap();
        assert!(r.against.is_empty() && r.notes.len() == 1, "{r:?}");
    }

    /// Whole reports in three languages: `=== bad …` must be refused, `=== good …` must carry the pass, and with `=== warn …`
    /// a person has to read the line that is named.
    #[test]
    fn whole_reports_in_three_languages() {
        let mut wrong = Vec::new();
        for (name, body) in include_str!("testdata/reports.txt").split("=== ").filter_map(|r| r.split_once('\n')) {
            let r = read(body).unwrap();
            if r.against.is_empty() == name.starts_with("bad") || name.starts_with("warn") && r.notes.is_empty() {
                wrong.push(format!("{name}: {r:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
