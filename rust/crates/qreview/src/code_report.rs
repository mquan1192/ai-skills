//! Port of plugins/q-review/skills/code/scripts/check_report.py @58407d6f38b2.
//!
//! New in 4.0.0: C06 every rule code of the language packs that a row cites exists, and a beta rule
//! stands only in the suggestions table (`SG-NN`); C07 with `--root` the quote is the text at its `file:line`; C08 the
//! form of a suggestion row; `--summary` prints the counts by axis and level. A report without rule codes gives the
//! output of the 3.x script, but for C04: the word "test" alone is no evidence there, and "Not met" may
//! rest on a search ("searched retry: 0 hits"). C09 the verdict line fits the tables, C10 a row of the requirements table
//! has one of the four status words, C11 a report without a requirement row says why. The packs belong to `q code rules`: they are read by running this program, not by a
//! dependency on that crate.

use crate::design_report::{HEAD_WORDS, NOT_CHECKED, NOT_REVIEWED, is_rule_row, plain, re, read_report, uncounted, uncounted_why, verdict_gap};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::flags;
use qlib::{args, enc, fs, out, proc, re_static, text, verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SEVERITY: [&str; 3] = ["Critical", "Major", "Minor"];
const VERDICT: [&str; 4] = ["Met", "Partly", "Not met", "Not checked"];

re_static!(FID, r"^CR-(\d+)$", 0);
re_static!(LOCATION, r"[^\s:|]+:\d+", 0);
re_static!(TESTNAME, r"\w::\w|\w\(\)|\btest_\w|\w_test\b|\bTest[A-Z]\w", 0);
re_static!(SEARCHED, r"\bsearched\b\W*\w", flags::I);
re_static!(HEADING, r"^#{1,6}\s+(.+)$", flags::M);
re_static!(HEAD_LINE, r"^(#{1,6})\s+(.+)$", 0);
// The name of axis S; and the words for its source, in the section "Not reviewed, with reason".
re_static!(AXIS_S, r"axis\s*S\b|trục\s*S\b|S\s*軸|軸\s*S", flags::I);
re_static!(NO_SOURCE, r"requirement|ticket|\bcard\b|yêu\s+cầu|要件|要求|チケット|カード", flags::I);
// Column 2 of the requirements table: a name that stands for itself, and one that needs an item column before it.
re_static!(STATUS_HEAD, r"^(?:verdict|kết luận|判定)$", flags::I);
re_static!(STATUS_HEAD_ITEM, r"^(?:status|result|trạng thái|kết quả|đánh giá|mức đạt|状態|結果|評価)$", flags::I);
re_static!(ITEM_HEAD, r"requirement|acceptance|yêu cầu|tiêu chí|要件|条件|基準", flags::I);
// Heads that other tables have too (`| Item | Result | Evidence |` of the project checks).
re_static!(ITEM_WEAK, r"^(?:(?:hạng )?mục|điều kiện|項目|ac|id|no\.?|#|)$|\bitems?\b", flags::I);
re_static!(PROOF_HEAD, r"evidence|proof|bằng chứng|căn cứ|根拠|証拠|証跡", flags::I);
re_static!(COUNT_HEAD, r"count|total|number|^số|tổng|件数|合計", flags::I);
re_static!(OTHER_PART, r"\b(?:checks?|tests?|commands?|tools?|summary|counts?)\b|lệnh|công cụ|kiểm thử|kiểm tra|tóm tắt|số đếm|チェック|テスト|コマンド|集計|概要", flags::I);
// A row that is one of the requirements table whatever its head says: an acceptance ID, or a status in another language.
re_static!(ITEM_ID, r"^(?:AC|REQ|FR|NFR|US)[-_ ]?\d", 0);
re_static!(STATUS_LIKE, r"^(?:đạt|không đạt|chưa đạt|đạt một phần|chưa kiểm(?: tra)?|unmet|partially met|satisfied|not satisfied|未達|達成|一部達成|部分的|未確認|未検証)$", flags::I);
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

/// The file of a place found in `clean`: `(path, name)`, or why there is none. A name may hold blanks, which the pattern
/// does not take: `from` = where the words before the match may start.
fn file_at(root: &Path, clean: &str, from: usize, name: (usize, usize)) -> Result<(PathBuf, String), String> {
    let base = fs::realpath(root);
    let try_one = |start: usize| {
        let rel = clean.get(start..name.1).unwrap_or_default().replace('\\', "/");
        let full = fs::realpath(&base.join(&rel));
        match (full.starts_with(&base), full.is_file()) {
            (true, true) => Ok((full, rel)),
            (true, false) => Err(format!("{rel} is not a file under the root")),
            _ => Err(format!("{rel} is outside the root")),
        }
    };
    let short = try_one(name.0);
    if short.is_ok() {
        return short;
    }
    let before = clean.get(from..name.0).unwrap_or_default();
    // each word before the match may belong to the name, the nearest first; `;` and `,` end the place before
    let head = before.rfind([';', ',', '、']).map_or(0, |i| i + before.get(i..).and_then(|s| s.chars().next()).map_or(1, char::len_utf8));
    let words: Vec<usize> = before
        .char_indices()
        .filter(|(i, c)| *i >= head && !c.is_whitespace() && before.get(..*i).is_none_or(|b| b.is_empty() || b.ends_with(char::is_whitespace)))
        .map(|(i, _)| from + i)
        .collect();
    words.into_iter().rev().map(try_one).find(Result::is_ok).unwrap_or(short)
}

/// The text of a file, as lines.
fn body(full: &Path, rel: &str) -> Result<Vec<String>, String> {
    let Ok(data) = std::fs::read(full) else { return Err(format!("{rel} cannot be read")) };
    let data = enc::decode_any(&data).map_or_else(|| String::from_utf8_lossy(&data).into_owned(), |(s, _)| s);
    Ok(data.lines().map(str::to_owned).collect())
}

/// The places `file:line` in the evidence of axis S that do not exist, and whether one does. A word without a dot or a
/// slash (`localhost:80`) is a place only when the file is there.
fn missing_places(root: &Path, evidence: &str) -> Result<(Vec<String>, bool), QErr> {
    let clean = evidence.replace(['`', '[', '*'], " ");
    let (mut gone, mut found, mut from) = (Vec::new(), false, 0);
    for m in re(&PLACE)?.find_iter(&clean) {
        let Some(name) = m.group_span(1) else { continue };
        let line = text::py_int(m.group_str(2)).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        let gap = match file_at(root, &clean, from, name) {
            Ok((full, rel)) => match body(&full, &rel) {
                Ok(l) if line == 0 || line > l.len() => Some(format!("{rel} has {} line(s), not {line}", l.len())),
                Ok(_) => None,
                Err(why) => Some(why),
            },
            Err(_) if !m.group_str(1).contains(['.', '/', '\\']) => {
                from = m.end();
                continue;
            }
            Err(why) => Some(why),
        };
        found |= gap.is_none();
        gone.extend(gap);
        from = m.end();
    }
    Ok((gone, found))
}

/// Why the quote is not the text at its location; None = it is, or the location is no `file:line` (C03 says so).
fn quote_gap(root: &Path, location: &str, quote: &str) -> Result<Option<String>, QErr> {
    let clean = location.replace(['`', '[', '*'], " ");
    let Some(m) = re(&PLACE)?.search(&clean) else { return Ok(None) };
    let line = text::py_int(m.group_str(2)).unwrap_or(0);
    let last = text::py_int(m.group_str(3)).unwrap_or(line).max(line);
    let (Ok(line), Ok(last)) = (usize::try_from(line), usize::try_from(last)) else { return Ok(None) };
    let lines = file_at(root, &clean, 0, m.group_span(1).unwrap_or_default())
        .and_then(|(full, rel)| body(&full, &rel).map(|l| (l, rel)));
    let (lines, rel) = match lines {
        Ok(l) => l,
        Err(why) => return Ok(Some(why)),
    };
    if line == 0 || line > lines.len() {
        return Ok(Some(format!("{rel} has {} line(s)", lines.len())));
    }
    let span = |n: usize| squeeze(&lines.iter().skip(line - 1).take(n).map(String::as_str).collect::<Vec<_>>().join(" ").replace('`', ""));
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

/// Rows that stand together under one heading, without the row of dashes.
#[derive(Default)]
struct Table {
    heading: String,
    /// The first table under its heading.
    first: bool,
    header: Option<Vec<String>>,
    rows: Vec<Vec<String>>,
}

impl Table {
    /// The requirements table: a row with a status word in column 2, or the head that such a table has. A summary
    /// (`| Axis | Verdict | Count |`) and the results of the project checks are none.
    fn is_axis_s(&self) -> Result<bool, QErr> {
        let head = self.header.as_ref();
        let cell = |i: usize| text::nfc(&head.and_then(|h| h.get(i)).map(|c| verdict::bare(c)).unwrap_or_default());
        if re(&COUNT_HEAD)?.is_match(&cell(2)) {
            return Ok(false);
        }
        if self.rows.iter().any(|r| r.len() >= 3 && status(r).is_some()) {
            return Ok(true);
        }
        if head.is_none_or(|h| h.len() < 3) {
            return Ok(false);
        }
        let s_part = re(&AXIS_S)?.is_match(&self.heading);
        if self.first && s_part {
            return Ok(true);
        }
        let (own, wide) = (re(&STATUS_HEAD)?.is_match(&cell(1)), re(&STATUS_HEAD_ITEM)?.is_match(&cell(1)));
        if !own && !wide {
            return Ok(false);
        }
        let (item, like) = (re(&ITEM_ID)?, re(&STATUS_LIKE)?);
        let of_s = |r: &Vec<String>| {
            r.first().is_some_and(|c| item.is_match(&verdict::bare(c)))
                || r.get(1).is_some_and(|c| like.is_match(&text::nfc(&verdict::bare(c))))
        };
        if self.rows.iter().any(of_s) {
            return Ok(true);
        }
        let strong = re(&ITEM_HEAD)?.is_match(&cell(0));
        let weak = own && (re(&ITEM_WEAK)?.is_match(&cell(0)) || re(&PROOF_HEAD)?.is_match(&cell(2)));
        Ok((strong || weak) && (s_part || !re(&OTHER_PART)?.is_match(&self.heading)))
    }
}

/// The status word of a row of axis S, written as the format has it.
fn status(row: &[String]) -> Option<&'static str> {
    let cell = verdict::bare(row.get(1)?);
    VERDICT.into_iter().find(|v| v.eq_ignore_ascii_case(&cell))
}

/// The tables of a report, and the lines outside them.
fn tables(report: &str) -> Result<(Vec<Table>, Vec<&str>), QErr> {
    let head = re(&HEAD_LINE)?;
    let (mut all, mut outside, mut now) = (Vec::new(), Vec::new(), Table { first: true, ..Table::default() });
    for line in text::splitlines(report, false) {
        if text::lstrip(line).starts_with('|') {
            let parts = cells(line);
            if !is_rule_row(&parts.iter().map(String::as_str).collect::<Vec<_>>())? {
                now.rows.push(parts);
            } else if now.header.is_none() {
                now.header = now.rows.pop();
            }
            continue;
        }
        outside.push(line);
        let used = !now.rows.is_empty() || now.header.is_some();
        let (heading, first) = match head.search(line) {
            Some(m) => (text::nfc(m.group_str(2)), true),
            None if used => (now.heading.clone(), false),
            None => continue,
        };
        let done = std::mem::replace(&mut now, Table { heading, first, ..Table::default() });
        all.extend(used.then_some(done));
    }
    all.push(now);
    Ok((all, outside))
}

/// The text under the heading "Not reviewed, with reason", up to the next heading of its level.
fn not_reviewed(outside: &[&str]) -> Result<Option<String>, QErr> {
    let (head, known) = (re(&HEAD_LINE)?, re(&NOT_REVIEWED)?);
    let level = |l: &str| head.search(l).map(|m| m.group_str(1).len());
    let is_it = |l: &&str| head.search(l).is_some_and(|m| known.is_match(&text::nfc(m.group_str(2))));
    let Some(at) = outside.iter().position(is_it) else { return Ok(None) };
    let own = outside.get(at).and_then(|l| level(l)).unwrap_or(1);
    let rest = outside.iter().skip(at + 1).take_while(|l| level(l).is_none_or(|n| n > own));
    Ok(Some(text::nfc(&rest.copied().collect::<Vec<_>>().join("\n"))))
}

/// The verdicts that the tables allow, and why (section "Verdict" of the report format).
fn verdict_of(findings: &[Vec<String>], axis_s: &[Vec<String>]) -> (&'static [&'static str], String) {
    let of = |rows: &[Vec<String>], words: &[&str]| {
        rows.iter().filter(|r| r.get(1).is_some_and(|c| words.contains(&c.as_str()))).count()
    };
    let (high, unmet) = (of(findings, &["Critical", "Major"]), of(axis_s, &["Not met", "Partly"]));
    let (open, minor) = (of(axis_s, &["Not checked"]), of(findings, &["Minor"]));
    if high + unmet > 0 {
        let why = format!("the tables have {high} Critical or Major finding(s) and {unmet} item(s) Not met or Partly");
        (&["FAIL"], why)
    } else if open > 0 {
        (&["NOT JUDGED"], format!("{open} item(s) of axis S are Not checked"))
    } else if minor > 0 {
        (&["PASS WITH COMMENTS", "NOT JUDGED"], format!("the tables have only Minor findings ({minor})"))
    } else {
        (&["PASS", "NOT JUDGED"], "the tables have no finding".to_owned())
    }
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
    let (mut findings, mut axis_s) = (Vec::new(), Vec::new());
    let mut suggestions: Vec<Vec<String>> = Vec::new();
    // rows of axis S without a status word, and rows with a severity but without an ID of a finding
    let (mut no_status, mut no_id) = (Vec::new(), Vec::new());
    let sid_re = re(&SUGGESTION)?;
    let (all, outside) = tables(report)?;
    for table in all {
        let is_s = table.is_axis_s()?;
        for mut parts in table.rows {
            let first = |id: &qlib::re::Re| parts.first().is_some_and(|c| id.match_start(c).is_some());
            if first(fid_re) {
                findings.push(parts);
            } else if first(sid_re) {
                suggestions.push(parts);
            } else if is_s {
                match status(&parts) {
                    Some(word) if parts.len() >= 3 => {
                        parts.iter_mut().skip(1).take(1).for_each(|c| word.clone_into(c));
                        axis_s.push(parts);
                    }
                    _ if parts.iter().all(|c| verdict::bare(c).is_empty()) => {}
                    _ => no_status.push(parts),
                }
            } else if parts.get(1).is_some_and(|c| SEVERITY.iter().any(|s| s.eq_ignore_ascii_case(&verdict::bare(c)))) {
                no_id.push(parts);
            }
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
        let Some(root) = root.filter(|_| verdict != "Not checked") else { continue };
        let (gone, found) = missing_places(root, evid)?;
        // a test name or a search next to the place carries the row; a wrong place is then only named
        let other = found || testname.is_match(evid) || absent && re(&SEARCHED)?.is_match(evid);
        for why in gone {
            let line = format!("axis S item {}: {why}", text::repr(item));
            if other { lines.push(format!("CHECK C07: {line}")) } else { fail(&mut lines, "C07", line) }
        }
    }
    for parts in &no_status {
        let item = text::repr(parts.first().map(String::as_str).unwrap_or_default());
        fail(&mut lines, "C10", match parts.as_slice() {
            [_, said, _, ..] => format!(
                "axis S item {item}: status {} is not Met / Partly / Not met / Not checked (the words stay in English)",
                text::repr(said)
            ),
            _ => format!("axis S item {item}: {} cell(s), expected item, verdict, evidence", parts.len()),
        });
    }
    for parts in &no_id {
        lines.push(format!(
            "CHECK C01: row {} has a severity but no ID CR-NN: it is not counted as a finding",
            text::repr(parts.first().map(String::as_str).unwrap_or_default())
        ));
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
    let left_out = not_reviewed(&outside)?;
    if left_out.is_none() {
        let old = re(&NOT_CHECKED)?;
        lines.push(if re(&HEADING)?.findall(&outside.join("\n")).iter().any(|h| old.is_match(h)) {
            "CHECK C05: heading 'NOT CHECKED' is the old name; use 'Not reviewed, with reason' (accepted for now)".to_owned()
        } else {
            format!("CHECK C05: no section {HEAD_WORDS}: list what was not reviewed and why, or write that nothing was left out")
        });
    }
    let (says_s, says_source) = (re(&AXIS_S)?, re(&NO_SOURCE)?);
    if axis_s.is_empty() && no_status.is_empty() && !left_out.is_some_and(|t| says_s.is_match(&t) || says_source.is_match(&t)) {
        let line = "no axis S row: give one row for each requirement, or write 'axis S: not reviewed, <why>' under 'Not reviewed, with reason'";
        if findings.is_empty() {
            fail(&mut lines, "C11", format!("no finding and {line}"));
        } else {
            lines.push(format!("CHECK C11: {line}"));
        }
    }
    let (mut fits, mut why) = verdict_of(&findings, &axis_s);
    let loose = if fits == ["FAIL"] { Vec::new() } else { uncounted(report, true)? };
    if let Some(more) = uncounted_why(&loose, "CR-NN, or its line in the table of axis S") {
        (fits, why) = (&["FAIL"], more);
    }
    for h in loose.iter().filter(|h| !h.text.trim_start().starts_with('|')) {
        lines.push(format!("CHECK C01: {} is not a row of a table: it is not counted", h.shown()));
    }
    // a row that nobody can count allows every verdict but a word that is none; C02 and C10 name that row
    let unclear = fits != ["FAIL"] && (!no_status.is_empty() || findings.iter().any(|r| !r.get(1).is_some_and(|c| SEVERITY.contains(&c.as_str()))));
    let (wrong, doubts) = verdict_gap(report, if unclear { &verdict::WORDS } else { fits }, &why)?;
    wrong.into_iter().for_each(|m| fail(&mut lines, "C09", m));
    lines.extend(doubts.into_iter().map(|m| format!("CHECK C09: {m}")));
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

    const TAIL: &str = "## Not reviewed, with reason\n- axis S: no requirement source\n";

    /// The verdict that belongs to the rows.
    fn verdict_for(rows: &str) -> &'static str {
        let has = |words: &[&str]| words.iter().any(|w| rows.contains(&format!("| {w} |")));
        match () {
            () if has(&["Critical", "Major", "Not met", "Partly"]) => "FAIL",
            () if has(&["Not checked"]) => "NOT JUDGED",
            () if has(&["Minor"]) => "PASS WITH COMMENTS",
            () => "PASS",
        }
    }

    fn run(rows: &str, root: Option<&Path>) -> (Vec<String>, usize) {
        check(&format!("Verdict: {}\n\n{rows}\n{TAIL}", verdict_for(rows)), root, false, &pack).unwrap()
    }

    #[test]
    fn code_rows() {
        let report = format!("Verdict: FAIL\n| CR-01 | Major | r | a.py:3 | q | f |\n| item | Met | trust me |\n{TAIL}");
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
        let (lines, fails) = check(&format!("Verdict: FAIL\n{rows}{TAIL}"), None, true, &pack).unwrap();
        assert_eq!(fails, 0, "{lines:?}");
        assert_eq!(lines[3..], [
            "| R (rules) | 0 | 0 | 1 | 1 |",
            "| L (language rules) | 0 | 1 | 0 | 1 |",
            "axis S: Met 0, Partly 1, Not met 0, Not checked 0",
            "suggestions (beta rules): 1, not counted above",
        ]);
    }

    /// A whole report in three languages, right as it stands; the tests below break one thing in it.
    const REPORTS: [&str; 3] = [
        "# Code review: ORD-7\n\nVerdict: FAIL. One item is missing.\n\n- Change set: 2 files\n\n\
         ## 1. Requirements (axis S)\n| Item | Verdict | Evidence | Note |\n|---|---|---|---|\n\
         | AC-1 retry | Met | src/a.py:1 | |\n| AC-2 alert | Not met | searched alert in src/: 0 hits | |\n\n\
         ## 2. Findings (axes R and L)\n| ID | Severity | Rule | Location | Quote | Fix |\n|---|---|---|---|---|---|\n\
         | CR-01 | Major | CONTRIBUTING.md § 2 | src/a.py:2 | `except:` | name the error |\n\n\
         ## 6. Not reviewed, with reason\n- nothing left out\n",
        "# Review code: ORD-7\n\nVerdict: FAIL. Thiếu một mục.\n\n\
         ## 1. Yêu cầu (trục S)\n| Hạng mục | Kết luận | Bằng chứng | Ghi chú |\n|---|---|---|---|\n\
         | AC-1 thử lại | Met | src/a.py:1 | |\n| AC-2 cảnh báo | Not met | searched alert trong src/: 0 kết quả | |\n\n\
         ## 2. Lỗi (trục R và L)\n| ID | Mức | Quy tắc | Vị trí | Trích dẫn | Cách sửa |\n|---|---|---|---|---|---|\n\
         | CR-01 | Major | CONTRIBUTING.md § 2 | src/a.py:2 | `except:` | nêu tên lỗi |\n\n\
         ## 6. Chưa review, kèm lý do\n- không bỏ gì\n",
        "# コードレビュー: ORD-7\n\nVerdict: FAIL。1 項目が未対応。\n\n\
         ## 1. 要件 (S 軸)\n| 項目 | 判定 | 根拠 | 備考 |\n|---|---|---|---|\n\
         | AC-1 再試行 | Met | src/a.py:1 | |\n| AC-2 通知 | Not met | searched alert (src/): 0 件 | |\n\n\
         ## 2. 指摘 (R 軸と L 軸)\n| ID | 重大度 | 規則 | 箇所 | 引用 | 対応 |\n|---|---|---|---|---|---|\n\
         | CR-01 | Major | CONTRIBUTING.md § 2 | src/a.py:2 | `except:` | 例外名を書く |\n\n\
         ## 6. レビュー対象外と理由\n- なし\n",
    ];

    fn whole(report: &str) -> (Vec<String>, usize) {
        check(report, None, false, &no_pack).unwrap()
    }

    #[test]
    fn a_right_report_is_clean_in_three_languages() {
        for report in REPORTS {
            assert_eq!(whole(report), (vec!["check_report: 1 finding(s), 2 axis S row(s), 0 FAIL".to_owned()], 0));
        }
    }

    #[test]
    fn the_verdict_line_follows_from_the_tables() {
        for report in REPORTS {
            for (to, want) in [
                ("PASS", "the verdict says PASS, but the tables have 1 Critical or Major finding(s) and 1 item(s) Not met or Partly: FAIL"),
                ("NOT JUDGED", "the verdict says NOT JUDGED, but"),
                ("APPROVED", "verdict 'APPROVED"),
            ] {
                let (lines, fails) = whole(&report.replace("Verdict: FAIL", &format!("Verdict: {to}")));
                assert!(fails == 1 && lines[0].starts_with(&format!("FAIL C09: {want}")), "{to}: {lines:?}");
            }
            let (lines, fails) = whole(&report.replace("Verdict: FAIL", "Result"));
            assert!(fails == 1 && lines[0].starts_with("FAIL C09: no verdict line"), "{lines:?}");
        }
        for (rows, verdict, good) in [
            ("| a | Not checked | |", "NOT JUDGED", true),
            ("| a | Not checked | |", "PASS", false),
            ("| a | Partly | a.py:1 |", "PASS WITH COMMENTS", false),
            ("| a | Met | a.py:1 |", "PASS", true),
            ("| a | Met | a.py:1 |", "NOT JUDGED", true), // a changed file was not read
            ("| a | Met | a.py:1 |", "FAIL", false),
            ("| CR-01 | Minor | r | a.py:3 | q | f |", "PASS WITH COMMENTS", true),
            ("| CR-01 | Minor | r | a.py:3 | q | f |", "PASS", false),
            ("| 1 | CR-01 | Not fixed | a.py:3 |", "FAIL", true), // a re-review
        ] {
            let (lines, fails) = whole(&format!("Verdict: {verdict}\n{rows}\n{TAIL}"));
            assert_eq!(fails, usize::from(!good), "{verdict} {rows}: {lines:?}");
        }
        let (lines, fails) = whole(&format!("Verdict: PASS\n| 1 | CR-01 | Not fixed | a.py:3 |\n{TAIL}"));
        assert!(fails == 0 && lines[0].starts_with("CHECK C09: the verdict says PASS, but an earlier"), "{lines:?}");
    }

    /// A PASS over a finding that no table counts; and what looks like one.
    #[test]
    fn a_pass_with_an_open_finding_outside_the_rows() {
        let base = |body: &str| {
            format!("# Code review\n\nVerdict: PASS. x\n\n## 1. Requirements (axis S)\n| Item | Verdict | Evidence | Note |\n|---|---|---|---|\n| AC-1 | Met | src/a.py:1 | |\n\n## 2. Findings\n{body}\n\n## 6. Not reviewed, with reason\n- nothing left out\n")
        };
        for body in [
            "- Critical: src/a.txt:1 wrong sign",
            "**Major** src/a.txt:1 wrong sign",
            "- Severity: Critical\n- Place: src/a.txt:1",
            "- Nghiêm trọng: src/a.txt:1 sai dấu",
            "・重大: src/a.txt:1 符号が逆",
            "| ID | Severity | Rule | Location | Quote | Fix |\n|---|---|---|---|---|---|\n| F-1 | Critical | r | src/a.txt:1 | q | f |",
            "| ID | Severity | Rule | Location | Quote | Fix |\n|---|---|---|---|---|---|\n| CR01 | critical | r | src/a.txt:1 | q | f |",
            "ID | Severity | Location\n---|---|---\nF-1 | Major | src/a.txt:1",
            "- AC-2: Not met, src/a.txt:1",
        ] {
            let (lines, fails) = whole(&base(body));
            assert!(fails == 1 && lines.iter().any(|l| l.starts_with("FAIL C09: the verdict says PASS, but 1 open")), "{body}: {lines:?}");
            // the FAIL that belongs to it is right, but the finding is not counted
            let (lines, fails) = whole(&base(body).replace("Verdict: PASS", "Verdict: FAIL"));
            assert!(fails == 0 && lines[0].starts_with("CHECK C01"), "{body}: {lines:?}");
        }
        for body in [
            "No findings.",
            "- Critical: none\n- Major: 0件",
            "Critical: 特になし\nKhông còn lỗi Critical nào.",
            "Severity: Critical = wrong behaviour; Major = a likely fault.\n\nNo findings.",
            "| Axis | Critical | Major | Minor | Total |\n|---|---|---|---|---|\n| R (rules) | 0 | 0 | 0 | 0 |",
            "No findings.\n\n## 4. Pre-existing\n- Major: src/old.py:9 was there before\n\n## 5. Dropped at merge\n- Critical: src/a.txt:1 wrong sign; the caller turns it",
            "No findings.\n\n```\n- Critical: output of a tool\nFAIL\n```",
        ] {
            let (lines, fails) = whole(&base(body));
            assert_eq!((fails, lines.len()), (0, 1), "{body}: {lines:?}");
        }
    }

    #[test]
    fn an_unknown_status_word_is_reported() {
        for (report, word) in REPORTS.into_iter().zip(["Unmet", "Chưa đạt", "未達"]) {
            let (lines, fails) = whole(&report.replace("| Not met |", &format!("| {word} |")));
            assert_eq!(fails, 1, "{lines:?}");
            assert!(lines[0].starts_with("FAIL C10: axis S item 'AC-2") && lines[0].contains(word), "{lines:?}");
        }
        // marks around the word and the case do not matter, and the row counts
        let (lines, fails) = whole(&REPORTS[0].replace("| Not met |", "| ❌ **Not Met** |"));
        assert_eq!((fails, lines.len()), (0, 1), "{lines:?}");
        // a table of other results is no requirements table
        let other = "## Project checks\n| Command | Result | Note |\n|---|---|---|\n| cargo test | PASS | 12 tests |\n";
        assert_eq!(whole(&REPORTS[0].replace("## 6.", &format!("{other}\n## 6."))).0.len(), 1);
        for other in [
            "## Project checks\n| Item | Result | Evidence |\n|---|---|---|\n| cargo test | 12 passed | log.txt:3 |\n",
            "## Project checks\n| Item | Verdict | Evidence |\n|---|---|---|\n| cargo test | PASS | log.txt:3 |\n",
            "## 7. Counts\n| Axis | Verdict | Count |\n|---|---|---|\n| R | FAIL | 1 |\n| S | Met | 1 |\n",
            "## Kiểm tra của dự án\n| Hạng mục | Kết quả | Bằng chứng |\n|---|---|---|\n| cargo test | 12 test qua | log.txt:3 |\n",
            "## 集計\n| 軸 | 判定 | 件数 |\n|---|---|---|\n| R | FAIL | 1 |\n",
            "## プロジェクトのチェック\n| 項目 | 結果 | 根拠 |\n|---|---|---|\n| cargo test | 12 件成功 | log.txt:3 |\n",
        ] {
            for report in REPORTS {
                assert_eq!(whole(&report.replace("## 6.", &format!("{other}\n## 6."))).0.len(), 1, "{other}");
            }
        }
        // the head of another table does not hide a requirement
        for (head, row) in [("Hạng mục | Kết quả | Bằng chứng", "thử lại | Chưa đạt | a.py:1"), ("Item | Result | Evidence", "AC-3 | done | a.py:1"),
            ("要件 | 結果 | 根拠", "再試行 | OK | a.py:1"), ("Item | Verdict | Evidence", "retry | Done | a.py:1")] {
            let (lines, fails) = whole(&format!("Verdict: FAIL\n| {head} |\n|---|---|---|\n| {row} |\n{TAIL}"));
            assert!(fails == 1 && lines[0].starts_with("FAIL C10"), "{row}: {lines:?}");
        }
        let (lines, _) = whole(&REPORTS[0].replace("| CR-01 |", "| F-1 |"));
        assert!(lines[0].starts_with("CHECK C01: row 'F-1' has a severity but no ID"), "{lines:?}");
    }

    #[test]
    fn a_report_without_a_row_says_why() {
        for empty in ["", "Verdict: PASS\n", "Verdict: PASS\n\n## Not reviewed, with reason\n- nothing\n"] {
            let (lines, fails) = whole(empty);
            assert!(fails > 0 && lines.iter().any(|l| l.starts_with("FAIL C11: no finding and no axis S row")), "{lines:?}");
        }
        for reason in [
            "Not reviewed, with reason\n- axis S: not reviewed, no requirement source",
            "Chưa review, kèm lý do\n- Trục S: chưa review, không có ticket",
            "レビュー対象外と理由\n- S 軸: 要件の資料なし",
        ] {
            let (lines, fails) = whole(&format!("Verdict: PASS\n\nNo finding.\n\n## 6. {reason}\n"));
            assert_eq!((fails, lines.len()), (0, 1), "{lines:?}");
        }
        let (lines, fails) = whole("Verdict: FAIL\n| CR-01 | Major | r | a.py:3 | q | f |\n## Not reviewed, with reason\n- no\n");
        assert!(fails == 0 && lines[0].starts_with("CHECK C11"), "{lines:?}");
    }

    #[test]
    fn evidence_names_a_place_that_exists() {
        let root = fs::temp_dir("qreview-evid-").unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/休暇 一覧.md"), "表\n").unwrap();
        std::fs::write(root.join("docs/đơn hàng mới.md"), "a\nb\n").unwrap();
        std::fs::write(root.join("a.py"), "x = 1\n").unwrap();
        for (row, want) in [
            ("| a | Met | a.py:1 |", ""),
            ("| a | Met | `docs/休暇 一覧.md:1` |", ""),
            ("| a | Met | xem docs/đơn hàng mới.md:2; a.py:1 |", ""),
            ("| a | Met | a.py:1, run on localhost:80 at 10:30 |", ""),
            ("| a | Met | a.py:1; b.py:7 |", "CHECK C07: axis S item 'a': b.py is not a file under the root"),
            ("| a | Met | b.py:7, test_total |", "CHECK C07: axis S item 'a': b.py is not a file"),
            ("| a | Not met | b.py:7; searched x: 0 hits |", "CHECK C07: axis S item 'a': b.py is not a file"),
            ("| a | Met | src/none.py:999 |", "FAIL C07: axis S item 'a': src/none.py is not a file under the root"),
            ("| a | Met | a.py:9 |", "FAIL C07: axis S item 'a': a.py has 1 line(s), not 9"),
            ("| a | Not met | ../x.py:9 |", "FAIL C07: axis S item 'a': ../x.py is outside the root"),
            ("| CR-01 | Minor | r | docs/休暇 一覧.md:1 | 表 | f |", ""),
            ("| CR-01 | Minor | r | a.py:1; `docs/休暇 一覧.md:1` | x = 1 | f |", ""),
            ("| CR-01 | Minor | r | docs/休暇 一覧.md:1 | 図 | f |", "FAIL C07: CR-01: the quote is not the text at docs/休暇 一覧.md:1"),
        ] {
            let (lines, fails) = run(row, Some(&root));
            assert_eq!(fails, usize::from(want.starts_with("FAIL")), "{row}: {lines:?}");
            assert!(if want.is_empty() { lines.len() == 1 } else { lines[0].starts_with(want) }, "{row}: {lines:?}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn patterns_compile() {
        let all = [&FID, &LOCATION, &TESTNAME, &SEARCHED, &HEADING, &HEAD_LINE, &AXIS_S, &NO_SOURCE, &STATUS_HEAD, &STATUS_HEAD_ITEM, &ITEM_HEAD, &ITEM_WEAK, &PROOF_HEAD, &COUNT_HEAD, &OTHER_PART, &ITEM_ID, &STATUS_LIKE, &SUGGESTION, &CODE, &PLACE, &BREAK];
        assert!(qlib::re::force_all(&all).is_empty());
    }
}
