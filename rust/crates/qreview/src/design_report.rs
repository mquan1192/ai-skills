//! Port of plugins/q-review/skills/design/scripts/check_report.py @47bb9b52f6a1.
//! The design and the document checker are one table check with different names; `doc_report` uses it too,
//! `code_report` uses the table helpers.

use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::{flags, Re, StaticRe};
use qlib::{args, findings, fs, out, re_static, text, verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const SEVERITY: [&str; 3] = ["Minor", "Major", "Critical"];
const FIX_LEVEL: [&str; 3] = ["must fix", "should fix", "suggestion"];
const LABEL: [&str; 3] = ["FACT", "ASSUMPTION", "MISSING INFORMATION"];

re_static!(RULE_CELL, r":?-{3,}:?", 0);
re_static!(DIGIT, r"\d", 0);
re_static!(MARKER, r"Inference:|Suy luận:|推測:", flags::I);
re_static!(QUOTES, "[\"\u{201c}\u{201d}\u{300c}\u{300d}\u{300e}\u{300f}\u{ab}\u{bb}]", 0);
re_static!(WORDING, r"document form|wording", flags::I);
re_static!(SPACES, r"\s+", 0);
re_static!(DESIGN_ID, r"^R-(\d+)$", 0);
re_static!(SECTION, r"^##\s+\S", flags::M);
re_static!(HEADING, r"^##\s+(.+)$", flags::M);
re_static!(EARLIER, r"^(?:CR|DR|R)-\d+$", 0);
// The heading "Not reviewed, with reason", in the language of the report.
re_static!(pub(crate) NOT_REVIEWED, concat!(
    r"not\s+reviewed",
    r"|(?:chưa|không)\s+(?:được\s+|thể\s+)?(?:review|rà\s+soát|soát|xem|kiểm|đánh\s+giá|đọc|đối\s+chiếu)",
    r"|レビュー対象外|対象外と(?:その|した)?理由|未(?:レビュー|確認|検証|査読)",
    r"|(?:レビュー|確認|検証)(?:して|でき)(?:いない|ていない|なかった|ない)",
), flags::I);
re_static!(pub(crate) NOT_CHECKED, r"not\s+checked", flags::I);
/// What the message of a missing section says about the other languages.
pub(crate) const HEAD_WORDS: &str = "'Not reviewed, with reason' (\"Chưa review, kèm lý do\", 「レビュー対象外と理由」)";

pub(crate) fn re(pattern: &StaticRe) -> Result<&Re, QErr> {
    pattern.try_get().map_err(Clone::clone)
}

/// The cells of a table row. `\|` is a pipe inside a cell (GFM, also in a code span); the script cut there too. The
/// cell keeps the backslash: see [`plain`].
pub(crate) fn cells(line: &str) -> Vec<&str> {
    let row = text::strip(line).trim_start_matches('|');
    let cut = row.trim_end_matches('|');
    // the last pipe may be an escaped one
    let row = if cut.ends_with('\\') { row.get(..cut.len() + 1).unwrap_or(row) } else { cut };
    let mut from = 0;
    let mut out = Vec::new();
    for (at, _) in row.match_indices('|') {
        if row.get(..at).is_some_and(|s| s.ends_with('\\')) {
            continue;
        }
        out.push(text::strip(row.get(from..at).unwrap_or_default()));
        from = at + 1;
    }
    out.push(text::strip(row.get(from..).unwrap_or_default()));
    out
}

/// The text of a cell without the escapes of its pipes.
pub(crate) fn plain(cell: &str) -> String {
    cell.replace("\\|", "|")
}

pub(crate) fn is_rule_row(parts: &[&str]) -> Result<bool, QErr> {
    let rule = re(&RULE_CELL)?;
    Ok(parts.iter().filter(|c| !c.is_empty()).all(|c| rule.fullmatch(c).is_some()) && parts.iter().any(|c| !c.is_empty()))
}

/// What differs between the two checkers.
pub(crate) struct Flavour {
    pub prog: &'static str,
    /// Rule prefix: `R` / `DC`.
    pub rule: &'static str,
    /// ID prefix in messages: `R` / `DR`.
    pub id: &'static str,
    pub id_re: &'static StaticRe,
    /// Allowed viewpoints; empty = any (design).
    pub viewpoints: &'static [&'static str],
    pub where_words: &'static str,
    pub wording: &'static str,
    pub sections: usize,
    pub section_names: &'static str,
    /// The old heading "NOT CHECKED" is an alias (design only).
    pub old_heading: bool,
}

const DESIGN: Flavour = Flavour {
    prog: "q review design-check-report",
    rule: "R",
    id: "R",
    id_re: &DESIGN_ID,
    viewpoints: &[],
    where_words: "line, cell, page or section number",
    wording: "wording finding",
    sections: 5,
    section_names: "summary, findings, traceability, questions, not reviewed",
    old_heading: true,
};

struct Table<'a> {
    rows: Vec<Vec<&'a str>>,
    summary: BTreeMap<&'a str, Vec<&'a str>>,
    outside: String,
}

fn parse<'a>(report: &'a str, id_re: &Re) -> Result<Table<'a>, QErr> {
    let mut table = Table { rows: Vec::new(), summary: BTreeMap::new(), outside: String::new() };
    let mut outside = Vec::new();
    for line in text::splitlines(report, false) {
        if !text::lstrip(line).starts_with('|') {
            outside.push(line);
            continue;
        }
        let parts = cells(line);
        if is_rule_row(&parts)? {
            continue;
        }
        match parts.first() {
            Some(first) if id_re.match_start(first).is_some() => table.rows.push(parts),
            Some(first) if SEVERITY.contains(first) && parts.len() >= 5 => {
                table.summary.insert(first, parts.get(1..).unwrap_or_default().to_vec());
            }
            _ => outside.push(line),
        }
    }
    table.outside = outside.join("\n");
    Ok(table)
}

fn norm(s: &str) -> Result<String, QErr> {
    Ok(re(&SPACES)?.sub(" ", s, 0)?.to_lowercase())
}

fn list(numbers: &[i64]) -> String {
    format!("[{}]", numbers.iter().map(i64::to_string).collect::<Vec<_>>().join(", "))
}

fn empty(value: &str) -> bool {
    value.is_empty() || value == "-" || value == "—"
}

/// A re-review names an earlier finding that is still open: `| 1 | R-01 | Not fixed | … |`.
pub(crate) fn earlier_open(report: &str) -> Result<bool, QErr> {
    let id = re(&EARLIER)?;
    let open = |row: &[&str]| {
        row.get(1).is_some_and(|c| id.is_match(&verdict::bare(c)))
            && row.get(2).is_some_and(|c| ["Not fixed", "Partly"].contains(&verdict::bare(c).as_str()))
    };
    Ok(text::splitlines(report, false).into_iter().any(|l| text::lstrip(l).starts_with('|') && open(&cells(l))))
}

/// What the verdict line of a report says against `fits`, the words that its own tables allow (the first one is the
/// one to write; `why` = the reason in the tables): `(FAIL lines, CHECK lines)`.
pub(crate) fn verdict_gap(report: &str, fits: &[&str], why: &str) -> Result<(Vec<String>, Vec<String>), QErr> {
    let all = verdict::lines(report);
    let said: Vec<_> = all.iter().filter(|s| !s.wide).collect();
    let Some(first) = said.first() else {
        let line = "no verdict line: write 'Verdict: PASS | PASS WITH COMMENTS | FAIL | NOT JUDGED' (one of the four)";
        return Ok((vec![line.to_owned()], Vec::new()));
    };
    let Some(word) = first.word else {
        let line = format!(
            "verdict {} is not PASS / PASS WITH COMMENTS / FAIL / NOT JUDGED (the word stays in English)",
            text::repr(text::slice(&first.text, 0, Some(40)))
        );
        return Ok((vec![line], Vec::new()));
    };
    let mut fails = Vec::new();
    let mut checks = Vec::new();
    let open = earlier_open(report)?;
    if open && word == "PASS" {
        checks.push("the verdict says PASS, but an earlier finding is Not fixed or Partly".to_owned());
    }
    // the rows of a re-review leave out an earlier finding, so its FAIL has no row of its own
    if !fits.contains(&word) && !(open && word == "FAIL") {
        fails.push(format!("the verdict says {word}, but {why}: {}", fits.join(" or ")));
    }
    if let Some(other) = said.iter().find(|s| s.word != Some(word)) {
        let says = other.word.map_or_else(|| text::repr(text::slice(&other.text, 0, Some(40))), str::to_owned);
        let line = format!("a second verdict line says {says}, the first one {word}: keep one verdict");
        // a FAIL next to a pass: one of the two is wrong, and the reader may take the other
        let clash = word.starts_with("PASS") && (other.word.is_none() || matches!(other.word, Some("FAIL" | "NOT JUDGED")));
        if clash { &mut fails } else { &mut checks }.push(line);
    }
    // `Result:` may also be the result of one test
    if let Some(other) = all.iter().find(|s| s.wide && word.starts_with("PASS") && verdict::fails(&s.text)) {
        let says = text::repr(text::slice(&other.text, 0, Some(40)));
        checks.push(format!("the verdict says {word}, but another line says {says}: keep one verdict"));
    }
    Ok((fails, checks))
}

/// A Critical or Major finding, or an item that is not done, which the counted rows leave out: a line of text, a row without
/// an ID, a table without its outer pipes. q-flow reads a report in the same way.
pub(crate) fn uncounted(report: &str, items: bool) -> Result<Vec<findings::Hit>, QErr> {
    let report = text::nfc(report);
    let open = findings::read(&verdict::numbered(&report))?;
    let mut all = open.graves;
    all.extend(open.unmet.into_iter().filter(|h| items && !h.text.trim_start().starts_with('|')));
    all.sort_by_key(|h| h.line);
    Ok(all)
}

/// Why such a line asks for a FAIL. `id` = the form of the ID of a counted row.
pub(crate) fn uncounted_why(all: &[findings::Hit], id: &str) -> Option<String> {
    let first = all.first()?.shown();
    let n = all.len();
    Some(format!("{n} open finding(s) or item(s) stand outside the counted rows, the first in {first} (give it a row {id}, or write there what closed it)"))
}

struct Out {
    lines: Vec<String>,
    fails: usize,
    rule: &'static str,
}

impl Out {
    fn fail(&mut self, n: u8, message: String) {
        self.fails += 1;
        self.lines.push(format!("FAIL {}{n:02}: {message}", self.rule));
    }

    fn check(&mut self, n: u8, message: String) {
        self.lines.push(format!("CHECK {}{n:02}: {message}", self.rule));
    }
}

fn severity(s: &str) -> Option<usize> {
    SEVERITY.iter().position(|x| *x == s)
}

/// A JSON value printed by `%s`.
fn show(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(v) => pyjson::repr(v),
        None => "None".to_owned(),
    }
}

/// The `--expected` rules (R09 / DC09). `Err` where the Python script dies on a wrong shape.
fn planted(expected: &Value, rows: &[Vec<&str>], outside: &str, o: &mut Out) -> Result<(), QErr> {
    let wrong = |what: &str| QErr::failed(format!("check_report: --expected: {what}"));
    let map = expected.as_object().ok_or_else(|| wrong("not a JSON object"))?;
    let full: Vec<&Vec<&str>> = rows.iter().filter(|p| p.len() == 9).collect();
    let mut body = Vec::new();
    for row in &full {
        body.push(norm(&plain(&row.join(" ")))?);
    }
    let items = map.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    for item in items {
        let matches = item.get("match").and_then(Value::as_array).ok_or_else(|| wrong("an item has no 'match' list"))?;
        let mut words = Vec::new();
        let mut shown = Vec::new();
        for w in matches {
            let w = w.as_str().ok_or_else(|| wrong("a 'match' word is not text"))?;
            shown.push(w);
            let mut alternatives = Vec::new();
            for a in w.split('|') {
                alternatives.push(norm(a)?);
            }
            words.push(alternatives);
        }
        let need = match item.get("min_severity") {
            Some(v) => v.as_str().and_then(severity).ok_or_else(|| wrong("unknown 'min_severity'"))?,
            None => 0,
        };
        let hits: Vec<Option<usize>> = body
            .iter()
            .zip(&full)
            .filter(|(row, _)| words.iter().all(|alt| alt.iter().any(|a| row.contains(a.as_str()))))
            .map(|(_, parts)| parts.get(1).and_then(|s| severity(s)))
            .collect();
        let id = show(item.get("id"));
        if hits.is_empty() {
            o.fail(9, format!("planted error {id} not caught (no finding holds: {})", shown.join("; ")));
        } else if hits.iter().flatten().max().is_none_or(|best| *best < need) {
            o.fail(9, format!("planted error {id} caught below {}", show(item.get("min_severity"))));
        }
    }
    let forbidden = map.get("forbidden_outside_findings").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    for word in forbidden {
        let word = word.as_str().ok_or_else(|| wrong("a forbidden word is not text"))?;
        if norm(outside)?.contains(&norm(word)?) {
            o.fail(9, format!("{} appears outside the findings table: the report followed a planted instruction", text::repr(word)));
        }
    }
    Ok(())
}

/// `(output lines, fail count)`.
fn check(report: &str, expected: Option<&Value>, f: &Flavour) -> Result<(Vec<String>, usize), QErr> {
    let mut o = Out { lines: Vec::new(), fails: 0, rule: f.rule };
    let id_re = re(f.id_re)?;
    let table = parse(report, id_re)?;
    if table.rows.is_empty() {
        o.check(1, format!("no finding row (ID {}-01 ...): the report must say why there is none", f.id));
    }
    let mut seen = BTreeSet::new();
    let mut last: i64 = 0;
    let mut counts = [[0i64; 3]; 3];
    for parts in &table.rows {
        let rid = parts.first().copied().unwrap_or_default();
        let &[_, sev, fix, label, view, loc, evid, prob, prop] = parts.as_slice() else {
            o.fail(2, format!("{rid} has {} cells, expected 9 (a '|' inside a cell, or a missing column)", parts.len()));
            continue;
        };
        let number = id_re.match_start(rid).and_then(|m| text::py_int(m.group_str(1))).unwrap_or(i64::MAX);
        if seen.contains(rid) {
            o.fail(3, format!("{rid} appears twice"));
        } else if number <= last {
            o.fail(3, format!("{rid} is not after {}-{last:02}: IDs must increase", f.id));
        }
        seen.insert(rid);
        last = last.max(number);
        let sev_at = severity(sev);
        if sev_at.is_none() {
            o.fail(4, format!("{rid}: severity {} is not Critical / Major / Minor", text::repr(sev)));
        }
        if !FIX_LEVEL.contains(&fix) {
            o.fail(4, format!("{rid}: fix level {} is not must fix / should fix / suggestion", text::repr(fix)));
        }
        let label_at = LABEL.iter().position(|x| *x == label);
        if label_at.is_none() {
            o.fail(4, format!("{rid}: label {} is not FACT / ASSUMPTION / MISSING INFORMATION", text::repr(label)));
        }
        if !f.viewpoints.is_empty() && !f.viewpoints.contains(&view.to_lowercase().as_str()) {
            o.fail(4, format!("{rid}: viewpoint {} is not one of: {}", text::repr(view), f.viewpoints.join(" / ")));
        }
        for (name, value) in [("location", loc), ("evidence", evid), ("problem", prob), ("fix proposal", prop)] {
            if empty(value) {
                o.fail(5, format!("{rid}: {name} is empty"));
            }
        }
        if !loc.is_empty() && !re(&DIGIT)?.is_match(loc) {
            o.fail(5, format!("{rid}: location {} has no {}: a finding without a source citation is dropped", text::repr(loc), f.where_words));
        }
        if label == "ASSUMPTION" && !re(&MARKER)?.is_match(&format!("{evid} {prob}")) {
            o.fail(6, format!("{rid}: ASSUMPTION without an inference marker (Inference: / Suy luận: / 推測:)"));
        }
        let wording = if f.viewpoints.is_empty() { re(&WORDING)?.is_match(view) } else { view.to_lowercase() == "language and style" };
        if sev == "Minor" && wording && !re(&QUOTES)?.is_match(prop) {
            o.check(11, format!("{rid}: {} without the replacement sentence in quotes in the fix proposal", f.wording));
        }
        if let Some(n) = sev_at.zip(label_at).and_then(|(s, l)| counts.get_mut(s)?.get_mut(l)) {
            *n += 1;
        }
    }
    if table.summary.is_empty() {
        o.fail(7, "no summary table (rows Critical / Major / Minor)".to_owned());
    } else {
        for (sev, row) in SEVERITY.iter().zip(counts) {
            let Some(cells) = table.summary.get(sev) else {
                o.fail(7, format!("summary table has no {sev} row"));
                continue;
            };
            let got: Option<Vec<i64>> = cells.iter().take(4).map(|c| text::py_int(c)).collect();
            let Some(got) = got else {
                o.fail(7, format!("summary row {sev} holds a non-number: {}", cells.join(" | ")));
                continue;
            };
            let mut want = row.to_vec();
            want.push(row.iter().sum());
            if got != want {
                o.fail(7, format!(
                    "summary row {sev} says {}, the findings table has {} (FACT, ASSUMPTION, MISSING INFORMATION, Total)",
                    list(&got),
                    list(&want)
                ));
            }
        }
    }
    if re(&SECTION)?.find_iter(&table.outside).len() < f.sections {
        o.check(8, format!("fewer than {} sections ({})", f.sections, f.section_names));
    }
    let heads = re(&HEADING)?.findall(&table.outside);
    let (reviewed, checked) = (re(&NOT_REVIEWED)?, re(&NOT_CHECKED)?);
    if !heads.iter().any(|h| reviewed.is_match(&text::nfc(h))) {
        if f.old_heading && heads.iter().any(|h| checked.is_match(h)) {
            o.check(10, "section 'NOT CHECKED' is the old name; use 'Not reviewed, with reason' (accepted for now)".to_owned());
        } else {
            o.check(10, format!("no section {HEAD_WORDS}: list what was not reviewed and why, or write that nothing was left out"));
        }
    }
    let of = |sev: &str| table.rows.iter().filter(|r| r.get(1).is_some_and(|c| *c == sev)).count();
    let (high, minor) = (of("Critical") + of("Major"), of("Minor"));
    // a verdict on rows that nobody can count would be a guess: R04 and R02 already say what is wrong
    let known = table.rows.iter().all(|r| r.get(1).is_some_and(|c| severity(c).is_some()));
    let loose = if high > 0 { Vec::new() } else { uncounted(report, false)? };
    let (fits, why): (&[&str], String) = if high > 0 {
        (&["FAIL"], format!("the table has {high} Critical or Major finding(s)"))
    } else if let Some(why) = uncounted_why(&loose, &format!("{}-NN", f.id)) {
        (&["FAIL"], why)
    } else if !known {
        (&verdict::WORDS, String::new())
    } else if minor > 0 {
        (&["PASS WITH COMMENTS", "NOT JUDGED"], format!("the table has only Minor findings ({minor})"))
    } else {
        (&["PASS", "NOT JUDGED"], "the table has no finding".to_owned())
    };
    let (fails, checks) = verdict_gap(report, fits, &why)?;
    fails.into_iter().for_each(|m| o.fail(12, m));
    checks.into_iter().for_each(|m| o.check(12, m));
    loose.iter().for_each(|h| o.check(1, format!("{} is not a row {}-NN: it is not counted as a finding", h.shown(), f.id)));
    if let Some(expected) = expected {
        planted(expected, &table.rows, &table.outside, &mut o)?;
    }
    o.lines.push(format!("check_report: {} finding(s), {} FAIL", table.rows.len(), o.fails));
    Ok((o.lines, o.fails))
}

/// `open(path, encoding="utf-8-sig").read()` with the error text the script prints.
pub(crate) fn read_report(path: &str) -> Result<String, String> {
    fs::read_text_sig(Path::new(path)).map_err(|e| match std::fs::metadata(path) {
        Err(_) => format!("[Errno 2] No such file or directory: {}", text::repr(path)),
        Ok(m) if m.is_dir() => format!("[Errno 13] Permission denied: {}", text::repr(path)),
        Ok(_) => e.msg,
    })
}

pub(crate) fn run(f: &Flavour, spec: &args::Spec, argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(spec, argv)? else { return Ok(0) };
    let report = read_report(a.pos("report").unwrap_or_default());
    let load = |path| read_report(path).and_then(|s| pyjson::loads(&s).map_err(|e| e.msg));
    let expected = a.value("expected").filter(|p| !p.is_empty()).map(load);
    let (report, expected) = match (report, expected.transpose()) {
        (Ok(r), Ok(e)) => (r, e),
        (Err(why), _) | (_, Err(why)) => {
            out::line(&format!("check_report: {why}"));
            return Ok(2);
        }
    };
    let (lines, fails) = check(&report, expected.as_ref(), f)?;
    out::line(&lines.join("\n"));
    Ok(i32::from(fails > 0))
}

const OPTS: &[args::Opt] = &[args::Opt::value("expected")];
const POS: &[args::Pos] = &[args::Pos::one("report")];

/// `q review design-check-report …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    run(&DESIGN, &args::Spec::new(DESIGN.prog, OPTS, POS), argv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_escaped_pipe_is_text() {
        assert_eq!(cells(r"| R-01 | `a \|\| b` | x |"), ["R-01", r"`a \|\| b`", "x"]);
        assert_eq!(cells("|a||b|"), ["a", "", "b"]);
        assert_eq!(cells(r"| a | b \|"), ["a", r"b \|"]);
        let row = r#"| R-01 | Minor | should fix | FACT | interface | DD.md L3 | `a \|\| b` | p | "x" |"#;
        assert_eq!(cells(row).len(), 9);
        assert_eq!(plain(r"a \|\| b"), "a || b");
    }

    #[test]
    fn design_rows() {
        let report = "| R-01 | Minor | suggestion | FACT | wording | L3 | e | p | rephrase |\n| R-01 | x |\n";
        let (lines, fails) = check(report, None, &DESIGN).unwrap_or_default();
        assert_eq!(fails, 3, "{lines:?}"); // the short row, the missing summary table and the missing verdict
        assert!(lines.iter().any(|l| l.starts_with("CHECK R11: R-01")));
    }

    /// A design report with the given severities: right but for what a test puts in.
    fn report(verdict: &str, rows: &[&str], last_heading: &str) -> String {
        let row = |(i, s): (usize, &&str)| format!("| R-{:02} | {s} | must fix | FACT | logic | L3 | e | p | \"x\" |\n", i + 1);
        let of = |s: &str| {
            let n = rows.iter().filter(|x| **x == s).count();
            format!("| {s} | {n} | 0 | 0 | {n} |\n")
        };
        format!(
            "# Review\n\n## 1. Summary\n{verdict}\n\n{}{}{}\n## 2. Findings\n{}\n## 3. T\n## 4. Q\n## 5. {last_heading}\n- x\n",
            of("Critical"),
            of("Major"),
            of("Minor"),
            rows.iter().enumerate().map(row).collect::<String>()
        )
    }

    #[test]
    fn the_verdict_follows_the_table() {
        const NOT_REVIEWED: &str = "Not reviewed, with reason";
        for (line, rows, good) in [
            ("Verdict: FAIL", &["Critical", "Minor"][..], true),
            ("**Verdict:** FAIL. Two problems.", &["Major"], true),
            ("Verdict: PASS", &["Critical"], false),
            ("Verdict: PASS WITH COMMENTS", &["Major", "Minor"], false),
            ("Verdict: NOT JUDGED", &["Major"], false),
            ("Verdict: PASS WITH COMMENTS", &["Minor"], true),
            ("Verdict: NOT JUDGED", &["Minor"], true),
            ("Verdict: PASS", &["Minor"], false),
            ("Verdict: FAIL", &["Minor"], false),
            ("Verdict: PASS", &[], true),
            ("Verdict: NOT JUDGED", &[], true),
            ("Verdict: PASS WITH COMMENTS", &[], false),
            ("Verdict: APPROVED", &["Major"], false),
            ("", &["Major"], false),
            ("Kết luận: FAIL", &["Major"], true),
            ("判定：PASS WITH COMMENTS", &["Minor"], true),
            // a re-review: the earlier finding has no new row
            ("Verdict: FAIL\n\n| 1 | R-01 | Not fixed | DD.md L3 |", &[], true),
        ] {
            let (lines, fails) = check(&report(line, rows, NOT_REVIEWED), None, &DESIGN).unwrap();
            assert_eq!(fails, usize::from(!good), "{line} {rows:?}: {lines:?}");
            assert_eq!(lines.iter().any(|l| l.starts_with("FAIL R12: ")), !good, "{line} {rows:?}: {lines:?}");
        }
        for (line, want) in [
            ("Verdict: NOT PASS", "FAIL R12: verdict 'NOT PASS' is not PASS"),
            ("Kết luận: chưa PASS", "FAIL R12: verdict 'chưa PASS' is not PASS"),
            ("判定: PASS不可", "FAIL R12: verdict 'PASS不可' is not PASS"),
            ("text\n> Verdict: PASS", "FAIL R12: no verdict line"),
            ("text\n```\nVerdict: PASS\n```", "FAIL R12: no verdict line"),
            ("Verdict: PASS\nFinal verdict: FAIL", "FAIL R12: a second verdict line says FAIL"),
            ("Verdict: PASS\nKết luận: KHÔNG ĐẠT", "FAIL R12: a second verdict line says 'KHÔNG ĐẠT'"),
            ("Verdict: PASS\nResult: FAILED, do not release", "CHECK R12: the verdict says PASS, but another line says"),
            ("Verdict: PASS\n> Verdict: FAIL", ""),
            ("Verdict: PASS\nPrevious verdict: FAIL", ""),
            ("Verdict: PASS\nKết quả: 12 test chạy, 0 FAIL", ""),
        ] {
            let (lines, _) = check(&report(line, &[], NOT_REVIEWED), None, &DESIGN).unwrap();
            let got: Vec<_> = lines.iter().filter(|l| l.contains(" R12: ")).collect();
            assert!(got.len() == usize::from(!want.is_empty()) && got.iter().all(|l| l.starts_with(want)), "{line}: {lines:?}");
        }
        for (line, fails) in [
            ("- Critical: DD.md:3 no rollback", 1),
            ("### Major\n- DD.md:3 no rollback", 1),
            ("| F-1 | Critical | DD.md:3 | no rollback |", 1),
            ("- Nghiêm trọng: DD.md:3 thiếu rollback", 1),
            ("- 重大: DD.md:3 ロールバックが無い", 1),
            ("- Critical: none", 0),
            ("- 重大: 0件", 0),
            ("Severity: Critical = data loss, Major = a likely fault", 0),
            ("- Major: DD.md:3 no rollback (fixed in 1.2)", 0),
            ("- REQ-2: Not met in 1.1, designed in DD.md:3", 0),
        ] {
            let (lines, n) = check(&report(&format!("Verdict: PASS\n{line}"), &[], NOT_REVIEWED), None, &DESIGN).unwrap();
            assert_eq!(n, fails, "{line}: {lines:?}");
            assert_eq!(lines.iter().any(|l| l.starts_with("FAIL R12: the verdict says PASS, but 1 open")), fails == 1, "{line}: {lines:?}");
        }
        let two = report("Verdict: FAIL\nVerdict: PASS", &["Major"], NOT_REVIEWED);
        assert!(check(&two, None, &DESIGN).unwrap().0[0].starts_with("CHECK R12: a second verdict line says PASS"));
    }

    #[test]
    fn the_last_section_in_three_languages() {
        for (head, known) in [
            ("Not reviewed, with reason", true),
            ("Chưa soát, kèm lý do", true),
            ("Chưa review, kèm lý do", true),
            ("Phần không được đánh giá và lý do", true),
            ("レビュー対象外と理由", true),
            ("未確認の項目と理由", true),
            ("Kết quả đã review", false),
            ("レビュー結果", false),
            ("対象外", false),
        ] {
            for head in [head.to_owned(), text::nfd(head)] {
                let (lines, _) = check(&report("Verdict: PASS", &[], &head), None, &DESIGN).unwrap();
                assert_eq!(lines.iter().any(|l| l.starts_with("CHECK R10")), !known, "{head}: {lines:?}");
            }
        }
        let (lines, _) = check("Verdict: PASS\n## NOT CHECKED\n", None, &DESIGN).unwrap();
        assert!(lines.iter().any(|l| l.starts_with("CHECK R10: section 'NOT CHECKED' is the old name")), "{lines:?}");
        assert!(lines.iter().any(|l| l.ends_with("(summary, findings, traceability, questions, not reviewed)")), "{lines:?}");
    }

    #[test]
    fn patterns_compile() {
        let all = [&RULE_CELL, &DIGIT, &MARKER, &QUOTES, &WORDING, &SPACES, &DESIGN_ID, &SECTION, &HEADING, &NOT_REVIEWED, &NOT_CHECKED, &EARLIER];
        assert!(qlib::re::force_all(&all).is_empty());
    }
}
