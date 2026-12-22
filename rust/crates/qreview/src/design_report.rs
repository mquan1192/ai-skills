//! Port of plugins/q-review/skills/design/scripts/check_report.py @47bb9b52f6a1 (RS-12).
//! The design and the document checker are one table check with different names; `doc_report` uses it too,
//! `code_report` uses the table helpers.

use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::{flags, Re, StaticRe};
use qlib::{args, fs, out, re_static, text};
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
re_static!(NOT_REVIEWED, r"not\s+reviewed", flags::I);
re_static!(NOT_CHECKED, r"not\s+checked", flags::I);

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
    section_names: "summary, findings, traceability, questions, NOT CHECKED",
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
    if !heads.iter().any(|h| reviewed.is_match(h)) {
        if f.old_heading && heads.iter().any(|h| checked.is_match(h)) {
            o.check(10, "section 'NOT CHECKED' is the old name; use 'Not reviewed, with reason' (accepted for now)".to_owned());
        } else {
            o.check(10, "no section 'Not reviewed, with reason': list what was not reviewed and why, or write that nothing was left out".to_owned());
        }
    }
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
        assert_eq!(fails, 2, "{lines:?}"); // the short row and the missing summary table
        assert!(lines.iter().any(|l| l.starts_with("CHECK R11: R-01")));
    }

    #[test]
    fn patterns_compile() {
        let all = [&RULE_CELL, &DIGIT, &MARKER, &QUOTES, &WORDING, &SPACES, &DESIGN_ID, &SECTION, &HEADING, &NOT_REVIEWED, &NOT_CHECKED];
        assert!(qlib::re::force_all(&all).is_empty());
    }
}
