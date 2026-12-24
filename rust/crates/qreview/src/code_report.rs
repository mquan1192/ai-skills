//! Port of plugins/q-review/skills/code/scripts/check_report.py @58407d6f38b2.
//!
//! New in 4.0.0: C06 every rule code of the language packs that a row cites exists, and a beta rule
//! stands only in the suggestions table (`SG-NN`); C07 with `--root` the quote is the text at its `file:line`; C08 the
//! form of a suggestion row; `--summary` prints the counts by axis and level. A report without rule codes gives the
//! output of the 3.x script, but for C04: the word "test" alone is no evidence there, and "Not met" may
//! rest on a search ("searched retry: 0 hits"). The packs belong to `q code rules`: they are read by running this program, not by a
//! dependency on that crate.

use crate::design_report::{is_rule_row, plain, re, read_report};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::flags;
use qlib::{args, enc, fs, out, proc, re_static, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

const SEVERITY: [&str; 3] = ["Critical", "Major", "Minor"];
const VERDICT: [&str; 4] = ["Met", "Partly", "Not met", "Not checked"];

re_static!(FID, r"^CR-(\d+)$", 0);
re_static!(LOCATION, r"[^\s:|]+:\d+", 0);
re_static!(TESTNAME, r"\w::\w|\w\(\)|\btest_\w|\w_test\b|\bTest[A-Z]\w", 0);
re_static!(SEARCHED, r"\bsearched\b\W*\w", flags::I);
re_static!(HEADING, r"^#{1,6}\s+(.+)$", flags::M);
re_static!(NOT_REVIEWED, r"not\s+reviewed", flags::I);
re_static!(NOT_CHECKED, r"not\s+checked", flags::I);
re_static!(SUGGESTION, r"^SG-(\d+)$", 0);
re_static!(CODE, r"\b(?:RUST|GO|CPP|PY|TS|JS|HTML|CSS|CS|JAVA|KT|SWIFT|PHP|SQL|ZIG)-[A-Z]+-\d{2,}\b", 0);
re_static!(PLACE, r"([^\s:|]+):(\d+)(?:\s*[-\u2013]\s*(\d+))?", 0);
re_static!(BREAK, r"<br\s*/?>", flags::I);
/// Code prefix -> the language word of `q code rules`.
const LANGS: [(&str, &str); 15] = [
    ("RUST-", "rust"),
    ("GO-", "go"),
    ("CPP-", "cpp"),
    ("PY-", "python"),
    ("TS-", "typescript"),
    ("JS-", "javascript"),
    ("HTML-", "html"),
    ("CSS-", "css"),
    ("CS-", "csharp"),
    ("JAVA-", "java"),
    ("KT-", "kotlin"),
    ("SWIFT-", "swift"),
    ("PHP-", "php"),
    ("SQL-", "sql"),
    ("ZIG-", "zig"),
];
/// Languages of q-code: every code with their prefix is ours. A project may number its own rules `SQL-NAME-01`.
const OURS: [&str; 3] = ["rust", "go", "cpp"];
/// Lines a quote may run on below its `file:line`.
const QUOTE_LINES: usize = 40;

/// What the checker needs of a pack rule.
#[derive(Clone)]
struct Rule {
    beta: bool,
    level: String,
}

type Pack = BTreeMap<String, Rule>;
/// Language word -> its rules; None when they cannot be read. A parameter, so that a unit test needs no program.
type Load<'a> = &'a dyn Fn(&str) -> Option<Pack>;

/// The rules of one language, from `q code rules <lang> --status all --json`.
fn load_pack(lang: &str) -> Option<Pack> {
    let opts = proc::Opts { timeout: Some(Duration::from_secs(20)), ..proc::Opts::default() };
    let exe = proc::self_exe().ok()?;
    let got = proc::run(&exe, &["code", "rules", lang, "--status", "all", "--json"], &opts).ok()?;
    if got.code != Some(0) {
        return None;
    }
    let data = pyjson::loads(&String::from_utf8_lossy(&got.stdout)).ok()?;
    let rows = data.get("rules")?.as_array()?;
    let field = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let rule = |r: &Value| (field(r, "code"), Rule { beta: field(r, "status") == "beta", level: field(r, "level") });
    Some(rows.iter().map(rule).collect())
}

/// `SQL-TXN` of `SQL-TXN-01`.
fn group(code: &str) -> &str {
    code.rsplit_once('-').map_or(code, |(g, _)| g)
}

fn cells(line: &str) -> Vec<String> {
    crate::design_report::cells(line).into_iter().map(plain).collect()
}

fn squeeze(s: &str) -> String {
    text::split_ws(s).join(" ")
}

/// Does `hay` hold the quote, starting before byte `limit`? "…" or "..." in the quote stands for text left out.
fn holds(hay: &str, quote: &str, limit: usize) -> bool {
    let starts = |s: &str| !s.is_empty() && hay.find(s).is_some_and(|at| at < limit);
    if starts(quote) {
        return true;
    }
    let dots = quote.replace('…', "...");
    let parts: Vec<&str> = dots.split("...").map(text::strip).filter(|p| !p.is_empty()).collect();
    let Some((first, rest)) = parts.split_first().filter(|_| dots.contains("...")) else { return false };
    let mut from = 0;
    // the first piece may stand several times on the line
    while let Some(at) = hay.get(from..).and_then(|h| h.find(first)).map(|i| i + from).filter(|at| *at < limit) {
        let mut tail = hay.get(at + first.len()..).unwrap_or_default();
        let all = rest.iter().all(|p| match tail.split_once(p) {
            Some((_, after)) => {
                tail = after;
                true
            }
            None => false,
        });
        if all {
            return true;
        }
        from = at + first.len();
    }
    false
}

/// Why the quote is not the text at its location; None = it is, or the location is no `file:line` (C03 says so).
fn quote_gap(root: &Path, location: &str, quote: &str) -> Result<Option<String>, QErr> {
    let clean = location.replace(['`', '[', '*'], " ");
    let Some(m) = re(&PLACE)?.search(&clean) else { return Ok(None) };
    let (file, line) = (m.group_str(1), text::py_int(m.group_str(2)).unwrap_or(0));
    let last = text::py_int(m.group_str(3)).unwrap_or(line).max(line);
    let (Ok(line), Ok(last)) = (usize::try_from(line), usize::try_from(last)) else { return Ok(None) };
    let rel = file.replace('\\', "/");
    let base = fs::realpath(root);
    let full = fs::realpath(&base.join(&rel));
    if !full.starts_with(&base) {
        return Ok(Some(format!("{rel} is outside the root")));
    }
    if !full.is_file() {
        return Ok(Some(format!("{rel} is not a file under the root")));
    }
    let Ok(body) = std::fs::read(&full) else { return Ok(Some(format!("{rel} cannot be read"))) };
    let body = enc::decode_any(&body).map_or_else(|| String::from_utf8_lossy(&body).into_owned(), |(s, _)| s);
    let lines: Vec<&str> = body.lines().collect();
    if line == 0 || line > lines.len() {
        return Ok(Some(format!("{rel} has {} line(s)", lines.len())));
    }
    let span = |n: usize| squeeze(&lines.iter().skip(line - 1).take(n).copied().collect::<Vec<_>>().join(" ").replace('`', ""));
    let cited = last - line + 1;
    let (hay, limit) = (span(cited.saturating_add(QUOTE_LINES)), span(cited).len());
    let joined = re(&BREAK)?.sub(" ", quote, 0)?;
    // backticks around the quote are Markdown; those of the code itself (a raw string of Go) go on both sides
    let plain = squeeze(&joined.replace('`', ""));
    let marks = ['"', '\'', '“', '”', '「', '」', ' '];
    let ok = [plain.as_str(), plain.trim_matches(marks)].iter().any(|q| holds(&hay, q, limit));
    Ok((!ok).then(|| format!("the quote is not the text at {rel}:{line}")))
}

/// The counts by axis and level. Axis L = the rule cell holds a rule code of a pack.
fn summary(findings: &[Vec<String>], axis_s: &[Vec<String>], suggestions: usize) -> Result<Vec<String>, QErr> {
    let code = re(&CODE)?;
    let mut lines = vec!["| Axis | Critical | Major | Minor | Total |".to_owned(), "|---|---|---|---|---|".to_owned()];
    for (axis, lang) in [("R (rules)", false), ("L (language rules)", true)] {
        let rows = || findings.iter().filter(|r| r.get(2).is_some_and(|c| code.is_match(c)) == lang);
        let of = |sev: &str| rows().filter(|r| r.get(1).is_some_and(|c| c == sev)).count().to_string();
        let counts = SEVERITY.map(of).join(" | ");
        lines.push(format!("| {axis} | {counts} | {} |", rows().count()));
    }
    let of = |v: &str| format!("{v} {}", axis_s.iter().filter(|r| r.get(1).is_some_and(|c| c == v)).count());
    lines.push(format!("axis S: {}", VERDICT.map(of).join(", ")));
    lines.push(format!("suggestions (beta rules): {suggestions}, not counted above"));
    Ok(lines)
}

/// (output lines, number of FAIL lines)
fn check(report: &str, root: Option<&Path>, with_summary: bool, load: Load<'_>) -> Result<(Vec<String>, usize), QErr> {
    let mut lines: Vec<String> = Vec::new();
    let mut fails = 0;
    let mut fail = |lines: &mut Vec<String>, rule: &str, message: String| {
        fails += 1;
        lines.push(format!("FAIL {rule}: {message}"));
    };
    let (fid_re, location) = (re(&FID)?, re(&LOCATION)?);
    let (mut findings, mut axis_s, mut outside) = (Vec::new(), Vec::new(), Vec::new());
    let mut suggestions: Vec<Vec<String>> = Vec::new();
    let sid_re = re(&SUGGESTION)?;
    for line in text::splitlines(report, false) {
        if !text::lstrip(line).starts_with('|') {
            outside.push(line);
            continue;
        }
        let parts = cells(line);
        if is_rule_row(&parts.iter().map(String::as_str).collect::<Vec<_>>())? {
            continue;
        }
        if parts.first().is_some_and(|c| fid_re.match_start(c).is_some()) {
            findings.push(parts);
        } else if parts.first().is_some_and(|c| sid_re.match_start(c).is_some()) {
            suggestions.push(parts);
        } else if parts.len() >= 3 && parts.get(1).is_some_and(|c| VERDICT.contains(&c.as_str())) {
            axis_s.push(parts);
        }
    }
    let mut seen = BTreeSet::new();
    for parts in &findings {
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        let fid = parts.first().copied().unwrap_or_default();
        if !seen.insert(fid) {
            fail(&mut lines, "C01", format!("{fid} appears twice"));
        }
        let &[_, sev, rule, loc, quote, fix] = parts.as_slice() else {
            let n = parts.len();
            fail(&mut lines, "C01", format!("{fid} has {n} cells, expected 6 (ID, severity, rule, location, quote, fix)"));
            continue;
        };
        if !SEVERITY.contains(&sev) {
            fail(&mut lines, "C02", format!("{fid}: severity {} is not Critical / Major / Minor", text::repr(sev)));
        }
        for (name, value) in [("rule", rule), ("quote", quote), ("fix", fix)] {
            if value.is_empty() || value == "-" || value == "—" {
                fail(&mut lines, "C02", format!("{fid}: {name} is empty"));
            }
        }
        if !location.is_match(loc) {
            fail(&mut lines, "C03", format!(
                "{fid}: location {} is not file:line: a finding without a source citation is dropped",
                text::repr(loc)
            ));
        }
    }
    let testname = re(&TESTNAME)?;
    for parts in &axis_s {
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        let &[item, verdict, evid, ..] = parts.as_slice() else { continue };
        let absent = verdict == "Not met";
        let proven = location.is_match(evid) || testname.is_match(evid) || absent && re(&SEARCHED)?.is_match(evid);
        if verdict != "Not checked" && !proven {
            let ways = if absent { "file:line, a test name, or 'searched <words>: <result>'" } else { "file:line or a test name" };
            fail(&mut lines, "C04", format!("axis S item {}: {verdict} without evidence ({ways})", text::repr(item)));
        }
    }
    let mut ids = BTreeSet::new();
    for parts in &suggestions {
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        let sid = parts.first().copied().unwrap_or_default();
        if !ids.insert(sid) {
            fail(&mut lines, "C08", format!("{sid} appears twice"));
        }
        let &[_, rule, loc, quote, text_cell] = parts.as_slice() else {
            let n = parts.len();
            fail(&mut lines, "C08", format!("{sid} has {n} cells, expected 5 (ID, rule code, location, quote, suggestion)"));
            continue;
        };
        if !re(&CODE)?.is_match(rule) {
            fail(&mut lines, "C08", format!("{sid}: {} is no rule code", text::repr(rule)));
        }
        if !location.is_match(loc) {
            fail(&mut lines, "C08", format!("{sid}: location {} is not file:line", text::repr(loc)));
        }
        if quote.is_empty() || text_cell.is_empty() {
            fail(&mut lines, "C08", format!("{sid}: the quote or the suggestion is empty"));
        }
    }
    let mut packs: BTreeMap<&str, Option<Pack>> = BTreeMap::new();
    // (row, cell of the rule, stands in the main table)
    let coded = findings.iter().filter(|r| r.len() == 6).map(|r| (r, 2, true));
    let coded: Vec<_> = coded.chain(suggestions.iter().filter(|r| r.len() == 5).map(|r| (r, 1, false))).collect();
    for &(parts, at, main) in &coded {
        let cell = |i: usize| parts.get(i).map(String::as_str).unwrap_or_default();
        let id = cell(0);
        for code in re(&CODE)?.findall(cell(at)) {
            let Some((_, lang)) = LANGS.iter().find(|(p, _)| code.starts_with(p)) else { continue };
            let Some(pack) = packs.entry(lang).or_insert_with(|| load(lang)) else { continue };
            match pack.get(code) {
                None if !OURS.contains(lang) && !pack.keys().any(|k| group(k) == group(code)) => lines.push(format!(
                    "CHECK C06: {id}: {code} is not in the pack (q code rules {lang}); a rule of the project needs its file as the source"
                )),
                None => fail(&mut lines, "C06", format!("{id}: rule code {code} is not in the pack (q code rules {lang})")),
                Some(r) if r.beta && main => fail(&mut lines, "C06", format!(
                    "{id}: {code} is a beta rule: it belongs in the table 'Suggestions (beta rules)' (SG-NN)"
                )),
                Some(r) if main => {
                    let most = match r.level.as_str() {
                        "critical" => 0,
                        "high" => 1,
                        _ => 2,
                    };
                    if SEVERITY.iter().position(|s| *s == cell(1)).is_some_and(|n| n < most) {
                        lines.push(format!("CHECK C06: {id}: {} is above the level of {code} in the pack ({})", cell(1), r.level));
                    }
                }
                Some(_) => {}
            }
        }
        if let Some(root) = root
            && let Some(why) = quote_gap(root, cell(at + 1), cell(at + 2))?
        {
            fail(&mut lines, "C07", format!("{id}: {why}"));
        }
    }
    for (lang, _) in packs.iter().filter(|(_, p)| p.is_none()) {
        lines.push(format!("CHECK C06: rule codes not checked: q code rules {lang} gave no list"));
    }
    let joined = outside.join("\n");
    let heads = re(&HEADING)?.findall(&joined);
    let (reviewed, checked) = (re(&NOT_REVIEWED)?, re(&NOT_CHECKED)?);
    if !heads.iter().any(|h| reviewed.is_match(h)) {
        lines.push(if heads.iter().any(|h| checked.is_match(h)) {
            "CHECK C05: heading 'NOT CHECKED' is the old name; use 'Not reviewed, with reason' (accepted for now)".to_owned()
        } else {
            "CHECK C05: no section 'Not reviewed, with reason': list what was not reviewed and why, or write that nothing was left out".to_owned()
        });
    }
    let extra = if suggestions.is_empty() { String::new() } else { format!("{} suggestion(s), ", suggestions.len()) };
    lines.push(format!("check_report: {} finding(s), {} axis S row(s), {extra}{fails} FAIL", findings.len(), axis_s.len()));
    if with_summary {
        lines.extend(summary(&findings, &axis_s, suggestions.len())?);
    }
    Ok((lines, fails))
}

const OPTS: &[args::Opt] = &[args::Opt::value("root"), args::Opt::flag("summary")];
const SPEC: args::Spec = args::Spec::new("q review code-check-report", OPTS, &[args::Pos::one("report")]);

/// `q review code-check-report …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let report = match read_report(a.pos("report").unwrap_or_default()) {
        Ok(r) => r,
        Err(why) => {
            out::line(&format!("check_report: {why}"));
            return Ok(2);
        }
    };
    let root = a.value("root").map(Path::new);
    if let Some(r) = root.filter(|r| !r.is_dir()) {
        return Err(QErr::usage(format!("no such folder: {}", r.display())));
    }
    let (lines, fails) = check(&report, root, a.flag("summary"), &load_pack)?;
    out::line(&lines.join("\n"));
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_pack(_: &str) -> Option<Pack> {
        None
    }

    fn pack(lang: &str) -> Option<Pack> {
        let rule = |beta, level: &str| Rule { beta, level: level.to_owned() };
        let rows = match lang {
            "go" => vec![("GO-CONC-01", rule(false, "high")), ("GO-GEN-01", rule(true, "medium"))],
            "sql" => vec![("SQL-TXN-01", rule(false, "high"))],
            _ => return None,
        };
        Some(rows.into_iter().map(|(c, r)| (c.to_owned(), r)).collect())
    }

    const TAIL: &str = "## Not reviewed, with reason\n";

    fn run(rows: &str, root: Option<&Path>) -> (Vec<String>, usize) {
        check(&format!("{rows}\n{TAIL}"), root, false, &pack).unwrap()
    }

    #[test]
    fn code_rows() {
        let report = format!("| CR-01 | Major | r | a.py:3 | q | f |\n| item | Met | trust me |\n{TAIL}");
        let (lines, fails) = check(&report, None, false, &no_pack).unwrap();
        assert_eq!(fails, 1, "{lines:?}");
        assert!(lines[0].starts_with("FAIL C04"));
        assert_eq!(lines[1], "check_report: 1 finding(s), 1 axis S row(s), 1 FAIL");
    }

    #[test]
    fn evidence_of_axis_s() {
        for (row, fails) in [
            ("| retry | Not met | no retry in src/ (searched retry, backoff: 0 hits) |", 0),
            ("| retry | Met | no retry in src/ (searched retry, backoff: 0 hits) |", 1),
            ("| pay | Met | not tested, see latest note |", 1),
            ("| pay | Met | Tested by hand, latest test passed |", 1),
            ("| pay | Met | src/a.py:10 |", 0),
            ("| pay | Met | test_total |", 0),
            ("| pay | Met | TestTotal/empty |", 0),
            ("| pay | Partly | orders::rejects_empty |", 0),
            ("| pay | Met | test_total() |", 0),
            ("| pay | Not checked | |", 0),
        ] {
            assert_eq!(run(row, None).1, fails, "{row}");
        }
        let row = r"| CR-01 | Major | CONTRIBUTING.md §2 | src/a.rs:3 | `let f = \|x\| x + 1;` | fix |";
        assert_eq!(run(row, None).1, 0);
        assert!(run("| CR-01 | Major | r | a.rs:3 | a | b | f |", None).0[0].contains("has 7 cells"));
    }

    /// Red proof: an unknown code and a beta code in the main table make the report fail.
    #[test]
    fn rule_codes_come_from_the_pack() {
        let good = "| CR-01 | Major | `GO-CONC-01` | a.go:3 | q | f |\n| SG-01 | GO-GEN-01 | a.go:3 | q | s |";
        let (lines, fails) = run(good, None);
        assert_eq!((fails, lines.len()), (0, 1), "{lines:?}");
        assert!(lines[0].contains("1 suggestion(s), 0 FAIL"));
        for (row, want) in [
            ("| CR-01 | Major | GO-CONC-99 | a.go:3 | q | f |", "FAIL C06: CR-01: rule code GO-CONC-99 is not in the pack"),
            ("| SG-01 | GO-CONC-99 | a.go:3 | q | s |", "FAIL C06: SG-01: rule code GO-CONC-99 is not in the pack"),
            ("| CR-01 | Minor | GO-GEN-01 | a.go:3 | q | f |", "FAIL C06: CR-01: GO-GEN-01 is a beta rule"),
            ("| CR-01 | Critical | GO-CONC-01 | a.go:3 | q | f |", "CHECK C06: CR-01: Critical is above"),
            ("| CR-01 | Minor | RUST-ERR-01 | a.rs:3 | q | f |", "CHECK C06: rule codes not checked: q code rules rust"),
            ("| CR-01 | Major | SQL-TXN-99 | a.sql:3 | q | f |", "FAIL C06: CR-01: rule code SQL-TXN-99 is not in the pack"),
            ("| CR-01 | Major | SQL-NAME-01 | a.sql:3 | q | f |", "CHECK C06: CR-01: SQL-NAME-01 is not in the pack"),
            ("| SG-01 | naming | a.go:3 | q | s |", "FAIL C08: SG-01: 'naming' is no rule code"),
            ("| SG-01 | GO-GEN-01 | a.go:3 | q |", "FAIL C08: SG-01 has 4 cells"),
            ("| SG-01 | GO-GEN-01 | a.go | q | s |", "FAIL C08: SG-01: location"),
        ] {
            let (lines, fails) = run(row, None);
            assert!(lines[0].starts_with(want), "{row}: {lines:?}");
            assert_eq!(fails, usize::from(want.starts_with("FAIL")), "{row}");
        }
    }

    #[test]
    fn a_quote_is_the_text_at_its_line() {
        let top = fs::temp_dir("qreview-code-").unwrap();
        let root = top.join("root");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(top.join("out.go"), "secret\n").unwrap();
        std::fs::write(root.join("src/a.go"), "package a\n\nfunc f(\n\tx int,\n) bool {\n\treturn a || b\n}\nvar s = `raw`\n").unwrap();
        let gap = |loc: &str, quote: &str| {
            let (lines, fails) = run(&format!("| CR-01 | Major | r | {loc} | {quote} | f |"), Some(&root));
            assert_eq!(fails, lines.len() - 1, "{lines:?}");
            (fails > 0).then(|| lines[0].clone())
        };
        for (loc, quote) in [
            ("src/a.go:6", r"`return a \|\| b`"),
            ("`src/a.go:6`", r"return  a \|\| b"),
            (r"src\a.go:3", "`func f( x int, ) bool {`"),
            ("src/a.go:3-5", "x int,<br>) bool"),
            ("src/a.go:3", "`func f(` … `bool {`"),
            ("src/a.go:8", "`` var s = `raw` ``"),
            ("src/a.go:8", "\"var s\""),
        ] {
            assert_eq!(gap(loc, quote), None, "{loc} {quote}");
        }
        for (loc, quote, want) in [
            ("src/a.go:5", "func f(", "the quote is not the text at src/a.go:5"),
            ("src/a.go:3", r"return a \|\| b", "the quote is not the text"),
            ("src/a.go:3", "`func f(` … `string`", "the quote is not the text"),
            ("src/a.go:6", "...", "the quote is not the text"),
            ("src/a.go:99", "x", "src/a.go has 8 line(s)"),
            ("src/b.go:1", "x", "src/b.go is not a file under the root"),
            ("../out.go:1", "secret", "../out.go is outside the root"),
        ] {
            assert!(gap(loc, quote).is_some_and(|l| l.starts_with("FAIL C07: CR-01: ") && l.contains(want)), "{loc} {quote}");
        }
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn summary_counts_by_axis_and_level() {
        let rows = "| CR-01 | Major | GO-CONC-01 | a.go:3 | q | f |\n| CR-02 | Minor | style.md § 2 | a.go:4 | q | f |\n\
                    | item | Partly | a.go:9 | |\n| SG-01 | GO-GEN-01 | a.go:3 | q | s |\n";
        let (lines, fails) = check(&format!("{rows}{TAIL}"), None, true, &pack).unwrap();
        assert_eq!(fails, 0, "{lines:?}");
        assert_eq!(lines[3..], [
            "| R (rules) | 0 | 0 | 1 | 1 |",
            "| L (language rules) | 0 | 1 | 0 | 1 |",
            "axis S: Met 0, Partly 1, Not met 0, Not checked 0",
            "suggestions (beta rules): 1, not counted above",
        ]);
    }

    #[test]
    fn patterns_compile() {
        let all = [&FID, &LOCATION, &TESTNAME, &SEARCHED, &HEADING, &NOT_REVIEWED, &NOT_CHECKED, &SUGGESTION, &CODE, &PLACE, &BREAK];
        assert!(qlib::re::force_all(&all).is_empty());
    }
}
