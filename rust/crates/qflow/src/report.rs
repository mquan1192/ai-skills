//! What the review report behind a PASS says itself. `ticket done` compares it with the note of the ticket: a report
//! that ends in FAIL, or holds an item `Not met` or an open Critical or Major finding, is no proof for a PASS, and neither
//! is one without any `file:line`.
//!
//! Two forms are read (skill `card`, solo.md section 5; skill `q-review:code`, report-format.md): one row for each
//! acceptance item (Met / Not met / …), findings (`- Critical: file:line …` or a row), and the verdict, as the last line
//! `PASS` or `FAIL` or as the line `Verdict: …`. Quotes and code fences are not the words of the reviewer: they count only
//! when the reviewer gives no verdict. The text proves nothing about who wrote it.

use qlib::err::QErr;
use qlib::re::{Re, StaticRe, flags};
use qlib::verdict::{self, bare};
use qlib::{re_static, text};

// `src/a.rs:3`, `src/a.rs (dòng 2)`, `src/a.rs line 2`, `src/a.rs の 2 行目`, `line 2 of src/a.rs`, `| src/a.rs | 2 |`
re_static!(PLACE, r"(?:[^\s:：|`]*[./\\][^\s:：|`]*|\w*file)`?[:：]\d+|(?:\w\.[A-Za-z]\w+|[/\\][\w\-]+\.[A-Za-z]|\w*file\b)[^|\n]{0,20}?(?:\bL\d+|\b(?:lines?|dòng)\s*\d+|\d+\s*行)|(?:\blines?|\bdòng)\s*\d+[^|\n]{0,20}?(?:\w\.[A-Za-z]\w+|[/\\][\w\-]+\.[A-Za-z]|\w*file\b)|(?:\w\.[A-Za-z]\w+|[/\\][\w\-]+\.[A-Za-z])`?\s*\|\s*`?L?\d+(?:\s*[-–]\s*\d+)?`?\s*\||\w\.\w+[^|\n]*?\bL\d+", flags::I);
re_static!(RULE_ROW, r"^[\s|:\-]*-{3,}[\s|:\-]*$", 0);
// An item in a list: `- AC-1: Not met (src/a.rs:3)`; `Not met: 0` is a count.
re_static!(LIST_ITEM, r"^\s*(?:[-*+]|\d+[.)])\s.*(?:[:：]|\s[—–-])\s*[*_`]*(Not met|Partly|Không đạt|Chưa đạt|未達)[*_`]*(?!\s*[:：]?\s*(?:\d|none))(?:\W|$)", flags::I);
// A finding in a line: `- Critical: src/a.rs:3 …`, `**Major** src/a.rs:3`, `1. [CRITICAL] …`, `CR-01 (Major): …`. 1 = what it says.
re_static!(GRAVE_LINE, r"^\W*(?:\d+\W+)?(?:[A-Z]{1,3}-?\d+\W*)?(?:critical|major)\b(?:\s+(?:findings?|issues?|faults?|problems?|errors?))?(?:\s*[(（]\s*\d+\s*[)）])?(?:[\])）*_`]*\s*[:：]|[\])）*_`]+|\s+[–—-])[\])）*_`]*\s*(.*)$", flags::I);
// `Critical: none. Major: src/a.rs:3 …`: each level of the line. 1 = a level that stops a PASS.
re_static!(LEVEL, r"\b(?:(critical|major)|important|minor)\b[*_`]*\s*[:：]", flags::I);
// `Findings: 0 Critical, 1 Major`, `Critical 1, Major 0`; and the count in it that is not 0.
re_static!(COUNTS, r"^\W*(?:(?:open\s+)?(?:findings?|counts?|summary|total|phát\s+hiện|lỗi|tổng|指摘|件数)\b[^|]*?[:：]\s*)?(?:\d+\s+(?:critical|major)\b|(?:critical|major)\s*[:：=]?\s*\d+\b(?![.:]\d))", flags::I);
re_static!(COUNT, r"\b[1-9]\d*\s+(?:critical|major)\b|\b(?:critical|major)\s*[:：=]?\s*[1-9]\d*\b(?![.:]\d)", flags::I);
// A heading that opens the findings of one severity: `### Critical`.
re_static!(GRAVE_HEAD, r"^\s*(?:#{1,6}\s|\*\*)\W*(?:\d+(?:\.\d+)*\W*)?(?:critical|major)(?:\s+(?:(?:and|or|và|と|/|&)\s+)?(?:critical|major|findings?|issues?|faults?|problems?|errors?))*(?:\s*[(（]\s*\d+\s*[)）])?[*_:：\s]*$", flags::I);
re_static!(HEAD, r"^\s*#{1,6}\s+(.+)$", 0);
// Sections that do not count for the verdict (report-format.md of q-review:code).
re_static!(APART, r"pre-?existing|dropped\s+at\s+merge|suggestions?|có\s+(?:từ\s+)?(?:trước|sẵn)|đã\s+loại|gợi\s+ý|既存|除外|提案", flags::I);
re_static!(NOTHING, r"^\W*(?:$|0\b(?!\s+of\b)|none\b(?!\s+of\b)|nothing\b|nil\b|n/a\b|no\W*$|no\s+(?:\w+\s+)?(?:findings?|issues?|faults?|problems?|errors?|criticals?|majors?)\b|không\W*$|không\s+có\W*$|không\s+(?:có\s+)?(?:lỗi|phát\s+hiện|vấn\s+đề|mục|gì)\b|なし|無し|無\W*$|該当(?:なし|無し)|ありません)", flags::I);
// `(fixed)`, `: Fixed at src/a.rs:3`, `→ đã sửa`; "must be fixed" is open.
re_static!(CLOSED, r"(?:^|[(（\[:：→>;,|–—]|\s-)\W*(?:\d+\s+)?(?:(?:already|all|now|is|was)\s+)?(?:fixed|closed|resolved|đã\s+(?:sửa|đóng|xử\s+lý)|修正済み?|対応済み?|解決済み?)\b(?!\s*(?:only|partly|in\s+part|một\s+phần))", flags::I);
re_static!(STILL_OPEN, r"\b(?:not|partly|isn't)\s+(?:yet\s+)?(?:fixed|closed|resolved)\b|\bstill\s+open\b|chưa\s+(?:sửa|đóng|xử\s+lý)|未(?:修正|対応|解決)", flags::I);
re_static!(PASS_WORD, r"\b(?:PASS(?:ED)?|FIX-VERIFIED)\b|^\W*ĐẠT\b|^\W*合格", 0);
// A line of its own that gives a fail, whatever follows it: `FAIL: AC-2`, `KHÔNG ĐẠT`; `FAIL: 0` is a count.
re_static!(FAIL_LINE, r"^[\s#*_`]*(?:FAIL(?:ED)?|NOT PASS(?:ED)?|KHÔNG ĐẠT|CHƯA ĐẠT|(?:chưa|không) PASS|(?i:không đạt|chưa đạt)(?=\W*$)|不合格)[*_`]*(?:\W*$|\s*[-–—:：,.(（](?!\s*(?:0\b|none\b|không\b|なし)))", 0);
const PASS_LINES: [&str; 5] = ["pass", "pass with comments", "fix-verified", "đạt", "合格"];

/// A cell or an item that says "not done".
const OPEN: [&str; 7] = ["not met", "partly", "not fixed", "không đạt", "chưa đạt", "đạt một phần", "未達"];
const GRAVE: [&str; 2] = ["critical", "major"];

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &PLACE, &RULE_ROW, &LIST_ITEM, &GRAVE_LINE, &LEVEL, &COUNTS, &COUNT, &GRAVE_HEAD, &HEAD, &APART, &NOTHING, &CLOSED, &STILL_OPEN, &PASS_WORD,
        &FAIL_LINE,
    ]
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

/// Neither "none" nor a finding that the report calls fixed.
fn is_open(said: &str) -> Result<bool, QErr> {
    let closed = re(&CLOSED)?.is_match(said) && !re(&STILL_OPEN)?.is_match(said);
    Ok(!re(&NOTHING)?.is_match(said) && !closed)
}

/// Does the line name an open finding of level Critical or Major? `None` = it names no level.
fn grave_line(line: &str) -> Result<Option<bool>, QErr> {
    if re(&COUNTS)?.is_match(line) && re(&COUNT)?.is_match(line) {
        return Ok(Some(is_open(line)?));
    }
    let Some(m) = re(&GRAVE_LINE)?.search(line) else { return Ok(None) };
    let parts: Vec<_> = re(&LEVEL)?.find_iter(line).into_iter().collect();
    for (i, part) in parts.iter().enumerate().filter(|(_, p)| p.group(1).is_some()) {
        let end = parts.get(i + 1).map_or(line.len(), qlib::re::Match::start);
        if is_open(line.get(part.end()..end).unwrap_or_default())? {
            return Ok(Some(true));
        }
    }
    Ok(Some(parts.is_empty() && is_open(m.group_str(1))?))
}

/// Is the row a finding of level Critical or Major that is open? The level stands in one of the first three cells.
fn grave_row(cells: &[&str]) -> Result<bool, QErr> {
    let level = |c: &&str| GRAVE.contains(&bare(c).to_lowercase().as_str());
    // two levels in one row: the head of a table of counts
    if cells.iter().filter(|c| level(c)).count() != 1 || !cells.iter().take(3).any(|c| level(&c)) {
        return Ok(false);
    }
    let (mut said, mut closed) = (false, false);
    for cell in cells.iter().skip_while(|c| !level(c)).skip(1) {
        said |= !re(&NOTHING)?.is_match(cell);
        closed |= re(&CLOSED)?.is_match(cell) && !re(&STILL_OPEN)?.is_match(cell);
    }
    Ok(said && !closed)
}

pub fn read(report: &str) -> Result<Read, QErr> {
    let report = text::nfc(report);
    let filled = |l: &&str| !text::strip(l).is_empty();
    let own: Vec<&str> = verdict::own(&report).into_iter().filter(filled).collect();
    let mut res = Read::default();
    let passes = |l: &str| PASS_LINES.contains(&bare(l).to_lowercase().as_str()) && !verdict::fails(l);
    let last = own.last().map(|l| text::strip(l)).filter(|l| !l.starts_with('|')).unwrap_or_default();
    // the verdict lines
    let said = verdict::lines(&report);
    for s in said.iter().filter(|s| !verdict::passes(&s.text)) {
        res.against.push(format!("its verdict is '{}'", shown(&s.text)));
    }
    let own_pass = !said.is_empty() || own.iter().any(|l| passes(l));
    // no verdict of the reviewer: a quoted FAIL counts too
    let decided = own_pass || re(&PASS_WORD)?.is_match(last);
    let lines: Vec<&str> = if decided { own } else { report.lines().filter(filled).collect() };
    let unquoted = |l: &str| l.trim_start_matches(|c: char| c == '>' || c.is_whitespace()).to_owned();
    // a line that is only a fail, and the last line when it gives one
    let mut fail = None;
    for line in &lines {
        if fail.is_none() && re(&FAIL_LINE)?.is_match(&unquoted(line)) {
            fail = Some(*line);
        }
    }
    if let Some(line) = fail {
        res.against.push(format!("it has the line '{}'", shown(line)));
    } else if !own_pass && verdict::fails(last) {
        res.against.push(format!("its last line is '{}'", shown(last)));
    } else if !decided {
        res.notes.push("the report has no verdict of its own (last line PASS or FAIL, or 'Verdict: ...')".into());
    }
    // the rows: a cell after the first one, so that a count (`| Not met | 0 |`) does not match; no head of a table
    let (mut unmet, mut graves) = (Vec::new(), Vec::new());
    // in a section that does not count; under a heading of one severity
    let (mut apart, mut under) = (false, false);
    for (i, line) in lines.iter().enumerate() {
        if let Some(m) = re(&HEAD)?.search(line) {
            apart = re(&APART)?.is_match(m.group_str(1));
        }
        if re(&GRAVE_HEAD)?.is_match(line) {
            under = true;
            continue;
        }
        // the next heading, a line of bold text that is one, or a line that is the verdict
        if re(&HEAD)?.is_match(line) || line.trim_start().starts_with("**") || passes(line) || !verdict::lines(line).is_empty() {
            under = false;
        }
        if text::lstrip(line).starts_with('|') {
            let raw: Vec<&str> = text::strip(line).trim_matches('|').split('|').map(text::strip).collect();
            let rule = |l: &str| RULE_ROW.get().is_some_and(|r| r.is_match(l));
            if rule(line) || raw.len() > 2 && lines.get(i + 1).is_some_and(|next| rule(next)) {
                continue;
            }
            // `| Verdict | FAIL |`
            if let &[label, value, ..] = raw.as_slice() {
                let said = verdict::lines(&format!("{}: {value}", bare(label)));
                if let Some(s) = said.iter().find(|s| verdict::fails(&s.text)) {
                    res.against.push(format!("its verdict is '{}'", shown(&s.text)));
                }
            }
            if raw.iter().skip(1).any(|c| OPEN.contains(&bare(c).to_lowercase().as_str())) {
                unmet.push(*line);
            } else if !apart && (grave_row(&raw)? || under && raw.iter().any(|c| PLACE.get().is_some_and(|r| r.is_match(c))) && is_open(line)?) {
                graves.push(*line);
            }
        } else if re(&LIST_ITEM)?.is_match(line) {
            unmet.push(line);
        } else if !apart {
            let open = match grave_line(line)? {
                Some(open) => open,
                None => {
                    let item = text::strip(line).trim_start_matches(|c: char| c.is_ascii_digit() || "-*+.) ".contains(c));
                    under && (item.len() < text::strip(line).len() || re(&PLACE)?.is_match(line)) && is_open(item)?
                }
            };
            if open {
                graves.push(line);
            }
        }
    }
    if let Some(first) = unmet.first() {
        res.against.push(format!("{} row(s) or item(s) are open, the first: '{}'", unmet.len(), shown(first)));
    }
    if let Some(first) = graves.first() {
        res.against.push(format!("{} Critical or Major finding(s) are open, the first: '{}'", graves.len(), shown(first)));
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
}
