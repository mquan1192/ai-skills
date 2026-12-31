//! Port of plugins/q-write/skills/glossary/scripts/glossary_check.py @769d0da50477.
//!
//! Check a glossary file, check a translation against it, list candidate terms. Read only; nothing is sent or
//! written. Sub-commands `lint` (G01…G07), `apply` (A01, A02; A03 is new), `extract`.
//! Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::{Re, StaticRe};
use qlib::{obj, out, re_static, text};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

mod candidates;

re_static!(LANG, r"^[a-z]{2}(-[a-z0-9]+)?$");
re_static!(TABLE_ROW, r"^\s*\|.*\|\s*$");
re_static!(TABLE_SEP, r"^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$");
re_static!(FENCE, r"^\s{0,3}(```+|~~~+)");
re_static!(INLINE, r"(`+)(.+?)\1");
re_static!(CJK, "[぀-ヿ㐀-䶿一-鿿]");
re_static!(KATAKANA, "[゠-ヿ][゠-ヿー]{2,}");
re_static!(ACRONYM, r"\b[A-Z][A-Z0-9]{1,9}\b");
re_static!(CAMEL, r"\b[A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+\b");
re_static!(CAPITAL_RUN, r"(?<![.!?]\s)(?<!^)\b[A-Z][a-z]+(?:\s+[A-Z][a-z]+)+\b");
const EXTRA: &[&str] = &["note", "avoid"];

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let mut all: Vec<&'static StaticRe> =
        vec![&LANG, &TABLE_ROW, &TABLE_SEP, &FENCE, &INLINE, &CJK, &KATAKANA, &ACRONYM, &CAMEL, &CAPITAL_RUN];
    all.extend(candidates::statics());
    all
}

const LINT: Spec = Spec::new("q write glossary-check lint", &[Opt::flag("json")], &[Pos::one("glossary")]);
const APPLY: Spec = Spec::new(
    "q write glossary-check apply",
    &[Opt::value("from"), Opt::value("to"), Opt::flag("json")],
    &[Pos::one("glossary"), Pos::one("source"), Pos::one("target")],
);
const EXTRACT: Spec = Spec::new(
    "q write glossary-check extract",
    &[
        Opt::value("lang").choices(&["ja", "vi", "en"]),
        Opt::value("glossary"),
        Opt::value("min").int(),
        Opt::value("limit").int().help("candidates printed, the most frequent first (default 30; 0 = all)"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

struct Finding {
    level: &'static str,
    rule: &'static str,
    line: usize,
    message: String,
}

fn finding(level: &'static str, rule: &'static str, line: usize, message: String) -> Finding {
    Finding { level, rule, line, message }
}

struct Item {
    line: usize,
    terms: HashMap<String, String>,
    avoid_raw: String,
    cells: Vec<String>,
}

fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

fn read(path: &str) -> Result<String, QErr> {
    let s = crate::source::read_named(path)?;
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

/// `csv.reader(io.StringIO(text), delimiter=d)` (default dialect, not strict). qlib `csv` is not built yet.
fn csv_rows(t: &str, delim: char) -> Vec<Vec<String>> {
    #[derive(PartialEq)]
    enum St {
        Start,
        Field,
        Unquoted,
        Quoted,
        QuoteInQuoted,
    }
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut st = St::Start;
    for c in t.chars() {
        match st {
            St::Start | St::Field => {
                if c == '\n' {
                    if st == St::Field {
                        row.push(std::mem::take(&mut field));
                    }
                    rows.push(std::mem::take(&mut row));
                    st = St::Start;
                } else if c == '"' {
                    st = St::Quoted;
                } else if c == delim {
                    row.push(String::new());
                    st = St::Field;
                } else {
                    field.push(c);
                    st = St::Unquoted;
                }
            }
            St::Unquoted => {
                if c == '\n' {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    st = St::Start;
                } else if c == delim {
                    row.push(std::mem::take(&mut field));
                    st = St::Field;
                } else {
                    field.push(c);
                }
            }
            St::Quoted => {
                if c == '"' {
                    st = St::QuoteInQuoted;
                } else {
                    field.push(c);
                }
            }
            St::QuoteInQuoted => {
                if c == '"' {
                    field.push('"');
                    st = St::Quoted;
                } else if c == delim {
                    row.push(std::mem::take(&mut field));
                    st = St::Field;
                } else if c == '\n' {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    st = St::Start;
                } else {
                    field.push(c);
                    st = St::Unquoted;
                }
            }
        }
    }
    if st != St::Start {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// `re.split(r"(?<!\\)\|", cells)` after one leading and one trailing `|` are removed.
pub(crate) fn split_row(line: &str) -> Vec<String> {
    let mut cells = text::strip(line);
    cells = cells.strip_prefix('|').unwrap_or(cells);
    cells = cells.strip_suffix('|').unwrap_or(cells);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev = '\0';
    for c in cells.chars() {
        if c == '|' && prev != '\\' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        prev = c;
    }
    out.push(cur);
    out
}

fn is_lang(h: &str) -> Result<bool, QErr> {
    Ok(re(&LANG)?.match_start(h).is_some())
}

/// `fence = None if fence == c else (fence or c)` on a fence line; returns true when the line is a fence.
fn fence_step(fence: &mut Option<char>, line: &str) -> Result<bool, QErr> {
    if let Some(m) = re(&FENCE)?.match_start(line) {
        let c = m.group_str(1).chars().next();
        *fence = if *fence == c { None } else { fence.or(c) };
        return Ok(true);
    }
    Ok(false)
}

type Rows = Vec<(usize, Vec<String>)>;

/// (header, rows) where rows are (line number, cells); cells keep their raw spacing for G07.
fn load(path: &str) -> Result<(Vec<String>, Rows), QErr> {
    let t = read(path)?;
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    if ext == "csv" || ext == "tsv" {
        let delim = if ext == "tsv" { '\t' } else { ',' };
        let data: Rows = csv_rows(&t, delim)
            .into_iter()
            .enumerate()
            .map(|(i, r)| (i + 1, r))
            .filter(|(_, r)| r.iter().any(|c| !text::strip(c).is_empty()))
            .collect();
        let mut it = data.into_iter();
        let Some((_, head)) = it.next() else {
            return Ok((Vec::new(), Vec::new()));
        };
        return Ok((head.iter().map(|c| text::strip(c).to_lowercase()).collect(), it.collect()));
    }
    let (row_re, sep_re) = (re(&TABLE_ROW)?, re(&TABLE_SEP)?);
    let mut header: Option<Vec<String>> = None;
    let mut rows = Vec::new();
    let mut fence = None;
    for (i, line) in t.split('\n').enumerate() {
        if fence_step(&mut fence, line)? || fence.is_some() {
            continue;
        }
        if row_re.match_start(line).is_some() {
            if sep_re.match_start(line).is_some() {
                continue;
            }
            if header.is_none() {
                header = Some(split_row(line).iter().map(|c| text::strip(c).to_lowercase()).collect());
            } else {
                rows.push((i + 1, split_row(line)));
            }
        } else if header.is_some() {
            break;
        }
    }
    Ok((header.unwrap_or_default(), rows))
}

/// Language columns and one item per row.
fn entries(header: &[String], rows: Rows) -> Result<(Vec<String>, Vec<Item>), QErr> {
    let mut langs = Vec::new();
    for h in header {
        if is_lang(h)? {
            langs.push(h.clone());
        }
    }
    let mut out = Vec::new();
    for (no, mut cells) in rows {
        if cells.len() < header.len() {
            cells.resize(header.len(), String::new());
        }
        let mut item = Item { line: no, terms: HashMap::new(), avoid_raw: String::new(), cells: Vec::new() };
        for (name, cell) in header.iter().zip(&cells) {
            let value = text::strip(cell).to_owned();
            if langs.contains(name) {
                item.terms.insert(name.clone(), value);
            } else if name == "avoid" {
                item.avoid_raw = value;
            }
        }
        item.cells = cells;
        out.push(item);
    }
    Ok((langs, out))
}

/// The terms of one language in a glossary file, for `translate-check --glossary`.
pub(crate) fn terms(path: &str, lang: &str) -> Result<Vec<String>, QErr> {
    let (header, rows) = load(path)?;
    let items = entries(&header, rows)?.1;
    // "=" keeps the word of another column, so every written form of such a row counts
    let forms = |i: &Item| -> Vec<String> {
        match i.terms.get(lang).map(String::as_str) {
            Some("=") => i.terms.values().filter(|t| *t != "=").cloned().collect(),
            Some(t) if !t.is_empty() => vec![t.to_owned()],
            _ => Vec::new(),
        }
    };
    Ok(items.iter().flat_map(forms).collect())
}

/// Every term of every language column, for the names that `transcript-check` listens for.
pub(crate) fn all_terms(path: &str) -> Result<Vec<String>, QErr> {
    let (header, rows) = load(path)?;
    let items = entries(&header, rows)?.1;
    Ok(items.into_iter().flat_map(|i| i.terms.into_values()).filter(|t| !t.is_empty() && t != "=").collect())
}

fn parse_avoid(raw: &str) -> (Vec<(String, String)>, Vec<String>) {
    let (mut pairs, mut bad) = (Vec::new(), Vec::new());
    for part in raw.split(';').map(text::strip).filter(|p| !p.is_empty()) {
        match part.split_once(':') {
            Some((lang, word)) if !text::strip(word).is_empty() => {
                pairs.push((text::strip(lang).to_lowercase(), text::strip(word).to_owned()));
            }
            _ => bad.push(part.to_owned()),
        }
    }
    (pairs, bad)
}

fn fold(t: &str) -> String {
    text::casefold(&text::nfkc(t))
}

fn lint(path: &str) -> Result<Vec<Finding>, QErr> {
    let (header, rows) = load(path)?;
    let mut found = Vec::new();
    let mut langs = Vec::new();
    let mut unknown = Vec::new();
    for h in &header {
        if is_lang(h)? {
            langs.push(h.as_str());
        } else if !h.is_empty() && !EXTRA.contains(&h.as_str()) {
            unknown.push(h.as_str());
        }
    }
    if langs.len() < 2 {
        found.push(finding(
            "FAIL",
            "G01",
            0,
            format!("header needs at least two language columns (ja, vi, en, ...); found {}", langs.len()),
        ));
        return Ok(found);
    }
    if !unknown.is_empty() {
        found.push(finding(
            "FAIL",
            "G01",
            0,
            format!("unknown column(s): {}; allowed: language codes, note, avoid", unknown.join(", ")),
        ));
    }
    let (langs, items) = entries(&header, rows)?;
    let mut seen: HashMap<&str, HashMap<String, usize>> = langs.iter().map(|l| (l.as_str(), HashMap::new())).collect();
    for item in &items {
        if item.cells.iter().any(|c| text::nfc(c) != *c) {
            found.push(finding("FAIL", "G05", item.line, "text not in Unicode NFC".to_owned()));
        }
        for cell in &item.cells {
            let value = cell.strip_prefix(' ').unwrap_or(cell);
            let value = value.strip_suffix(' ').unwrap_or(value);
            let st = text::strip(value);
            if !st.is_empty() && (value != st || value.contains('\u{3000}')) {
                found.push(finding(
                    "CHECK",
                    "G07",
                    item.line,
                    "space at the start or end of a cell, or a full-width space".to_owned(),
                ));
                break;
            }
        }
        for (li, lang) in langs.iter().enumerate() {
            let term = item.terms.get(lang).map_or("", String::as_str);
            if term.is_empty() {
                found.push(finding("CHECK", "G04", item.line, format!("empty {lang} cell")));
                continue;
            }
            if term == "=" {
                continue;
            }
            let key = fold(term);
            let Some(map) = seen.get_mut(lang.as_str()) else { continue };
            match map.get(&key) {
                Some(&at) if li == 0 => found.push(finding(
                    "FAIL",
                    "G02",
                    item.line,
                    format!("{lang} term \"{term}\" is also in the row at line {at}: one term, one row"),
                )),
                Some(&at) => found.push(finding(
                    "CHECK",
                    "G03",
                    item.line,
                    format!("{lang} term \"{term}\" is also in the row at line {at}: synonyms intended?"),
                )),
                None => {
                    map.insert(key, item.line);
                }
            }
        }
        let (pairs, bad) = parse_avoid(&item.avoid_raw);
        for part in bad {
            found.push(finding("FAIL", "G06", item.line, format!("avoid entry \"{part}\": write <lang>:<word>")));
        }
        for (lang, word) in pairs {
            if !langs.contains(&lang) {
                found.push(finding(
                    "FAIL",
                    "G06",
                    item.line,
                    format!("avoid entry for language \"{lang}\", which has no column"),
                ));
            } else if fold(&word) == fold(item.terms.get(&lang).map_or("", String::as_str)) {
                found.push(finding(
                    "FAIL",
                    "G06",
                    item.line,
                    format!("avoid entry \"{word}\" equals the preferred {lang} term"),
                ));
            }
        }
    }
    Ok(found)
}

/// Text outside fenced code blocks and inline code.
fn prose(t: &str) -> Result<String, QErr> {
    let inline = re(&INLINE)?;
    let mut out = Vec::new();
    let mut fence = None;
    for line in t.split('\n') {
        if fence_step(&mut fence, line)? {
            continue;
        }
        if fence.is_none() {
            out.push(inline.sub_fn(line, 0, |_| " ".to_owned()));
        }
    }
    Ok(out.join("\n"))
}

/// Term in text: substring for CJK terms, whole word (case folded) for others.
fn contains(t: &str, term: &str) -> Result<bool, QErr> {
    let (t, w) = (fold(t), fold(term));
    if re(&CJK)?.is_match(&w) {
        return Ok(t.contains(&w));
    }
    let r = Re::new(&format!(r"(?<!\w){}(?!\w)", qlib::re::escape(&w)), 0)?;
    Ok(r.is_match(&t))
}

/// The folded text without the terms of the list that hold `word` as a part: サーバ in サーバー, "làm thêm" in
/// "làm thêm giờ". What is left of `word` stands on its own.
fn without_longer(t: &str, word: &str, terms: &[&str]) -> Result<String, QErr> {
    let word = fold(word);
    let mut text = fold(t);
    let mut longer: Vec<String> = terms.iter().map(|x| fold(x)).filter(|x| *x != word && x.contains(&word)).collect();
    longer.sort_by_key(|x| std::cmp::Reverse(x.len()));
    for x in &longer {
        text = if re(&CJK)?.is_match(x) {
            text.replace(x.as_str(), " ")
        } else {
            let r = Re::new(&format!(r"(?<!\w){}(?:e?s)?(?!\w)", qlib::re::escape(x)), 0)?;
            r.sub_fn(&text, 0, |_| " ".to_owned())
        };
    }
    Ok(text)
}

/// How often `term` occurs, by the rules of `contains`; an English plural counts too.
fn count(folded: &str, term: &str) -> Result<usize, QErr> {
    let w = fold(term);
    if re(&CJK)?.is_match(&w) {
        return Ok(folded.matches(w.as_str()).count());
    }
    let r = Re::new(&format!(r"(?<!\w){}(?:e?s)?(?!\w)", qlib::re::escape(&w)), 0)?;
    Ok(r.findall(folded).len())
}

/// A03: the term is in the source at least this often ...
const MANY: usize = 3;

/// ... and the target has fewer than half as many. A first guess, not measured on real texts. `None`: no gap.
/// Uses inside a longer term of the glossary (テスト in テストケース) belong to that term.
fn count_gap(source: &str, target: &str, term: &str, want: &str, all: &[&str]) -> Result<Option<(usize, usize)>, QErr> {
    let (mut s, t) = (fold(source), fold(target));
    let word = fold(term);
    let mut longer: Vec<String> = all.iter().map(|x| fold(x)).filter(|x| *x != word && x.contains(&word)).collect();
    longer.sort_by_key(|x| std::cmp::Reverse(x.len()));
    for x in &longer {
        s = s.replace(x.as_str(), " ");
    }
    let (n, m) = (count(&s, term)?, count(&t, want)?);
    Ok((n >= MANY && m > 0 && m * 2 < n).then_some((n, m)))
}

fn apply(path: &str, source_path: &str, target_path: &str, src: &str, dst: &str) -> Result<Vec<Finding>, QErr> {
    let (header, rows) = load(path)?;
    let (langs, items) = entries(&header, rows)?;
    let has = |l: &str| langs.iter().any(|x| x == l);
    if !has(src) || !has(dst) {
        let missing = if has(src) { dst } else { src };
        return Ok(vec![finding("FAIL", "G01", 0, format!("the glossary has no {missing} column"))]);
    }
    let (source, target) = (prose(&read(source_path)?)?, prose(&read(target_path)?)?);
    let mut found = Vec::new();
    let all: Vec<&str> = items.iter().filter_map(|i| i.terms.get(src)).map(String::as_str).collect();
    // the target terms, those of a "=" row in the form of the other columns
    let allowed: Vec<&str> = items
        .iter()
        .flat_map(|i| match i.terms.get(dst).map(String::as_str) {
            Some("=") => i.terms.values().map(String::as_str).filter(|t| *t != "=").collect(),
            Some(t) if !t.is_empty() => vec![t],
            _ => Vec::new(),
        })
        .collect();
    // the target terms of the rows that the source uses
    let mut others: Vec<&str> = Vec::new();
    for item in &items {
        if let (Some(term), Some(want)) = (item.terms.get(src), item.terms.get(dst))
            && !term.is_empty()
            && term != "="
            && contains(&source, term)?
        {
            others.push(want);
        }
    }
    for item in &items {
        let term = item.terms.get(src).map_or("", String::as_str);
        let want = item.terms.get(dst).map_or("", String::as_str);
        if term.is_empty() || term == "=" {
            continue;
        }
        let want = if want == "=" { term } else { want };
        if !want.is_empty() && contains(&without_longer(&source, term, &all)?, term)? {
            if !contains(&target, want)? {
                found.push(finding(
                    "FAIL",
                    "A01",
                    item.line,
                    format!("\"{term}\" is in the source; the target lacks \"{want}\""),
                ));
            } else if !contains(&without_longer(&target, want, &others)?, want)? {
                // the sentence may name the thing by another word: a person looks
                found.push(finding(
                    "CHECK",
                    "A01",
                    item.line,
                    format!("\"{term}\" is in the source; the target has \"{want}\" only inside a longer term"),
                ));
            }
        }
        if !want.is_empty()
            && let Some((n, m)) = count_gap(&source, &target, term, want, &all)?
        {
            found.push(finding(
                "CHECK",
                "A03",
                item.line,
                format!("\"{term}\" is {n} times in the source, \"{want}\" {m} time(s) in the target: another word used?"),
            ));
        }
        let (pairs, _) = parse_avoid(&item.avoid_raw);
        for (lang, word) in pairs {
            if lang == dst && contains(&without_longer(&target, &word, &allowed)?, &word)? {
                let use_ = if want.is_empty() { term } else { want };
                found.push(finding("FAIL", "A02", item.line, format!("avoid \"{word}\" in {dst}; use \"{use_}\"")));
            }
        }
    }
    Ok(found)
}

fn extract(path: &str, lang: &str, glossary: Option<&str>, minimum: i64) -> Result<Vec<(usize, String)>, QErr> {
    let t = prose(&read(path)?)?;
    let mut known = HashSet::new();
    if let Some(g) = glossary {
        let (header, rows) = load(g)?;
        for item in entries(&header, rows)?.1 {
            known.extend(item.terms.values().filter(|t| !t.is_empty() && *t != "=").map(|t| fold(t)));
        }
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let last = if lang == "ja" { &KATAKANA } else { &CAPITAL_RUN };
    for p in [&ACRONYM, &CAMEL, last] {
        for m in re(p)?.find_iter(&t) {
            *counts.entry(m.as_str().to_owned()).or_insert(0) += 1;
        }
    }
    let least = usize::try_from(minimum).unwrap_or(0);
    counts.extend(match lang {
        "ja" => candidates::japanese(&t)?,
        "vi" => candidates::vietnamese(&t, least)?,
        _ => HashMap::new(),
    });
    let mut result: Vec<(usize, String)> = counts
        .into_iter()
        .filter(|(t, n)| i64::try_from(*n).unwrap_or(i64::MAX) >= minimum && !known.contains(&fold(t)))
        .map(|(t, n)| (n, t))
        .collect();
    let words = |t: &str| t.split_whitespace().count();
    result.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| words(&b.1).cmp(&words(&a.1))).then_with(|| a.1.cmp(&b.1)));
    Ok(result)
}

fn report(name: &str, found: &[Finding], as_json: bool) -> i32 {
    let fails = found.iter().filter(|f| f.level == "FAIL").count();
    let checks = found.len() - fails;
    if as_json {
        let list: Vec<Value> = found
            .iter()
            .map(|f| obj! {"level" => f.level, "rule" => f.rule, "line" => f.line, "message" => f.message.as_str()})
            .collect();
        let v = obj! {"fail" => fails, "check" => checks, "findings" => Value::Array(list)};
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&format!(
            "glossary_check {name}: {}, {fails} FAIL, {checks} CHECK",
            if fails > 0 { "FAIL" } else { "OK" }
        ));
        for f in found {
            let at = if f.line > 0 { format!(" line {}", f.line) } else { String::new() };
            out::line(&format!("{} {}{at}: {}", f.level, f.rule, f.message));
        }
    }
    i32::from(fails > 0)
}

fn cannot_read(e: &QErr) -> i32 {
    out::err_line(&format!("glossary_check: cannot read: {}", e.msg));
    2
}

/// `q write glossary-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some((cmd, rest)) = argv.split_first() else {
        return Err(QErr::usage("q write glossary-check: the following arguments are required: command"));
    };
    match cmd.as_str() {
        "lint" => {
            let Some(a) = args::parse(&LINT, rest)? else { return Ok(0) };
            match lint(a.pos("glossary").unwrap_or("")) {
                Ok(found) => Ok(report("lint", &found, a.flag("json"))),
                Err(e) => Ok(cannot_read(&e)),
            }
        }
        "apply" => {
            let Some(a) = args::parse(&APPLY, rest)? else { return Ok(0) };
            let missing: Vec<&str> =
                ["from", "to"].into_iter().filter(|k| a.value(k).is_none()).map(|k| if k == "from" { "--from" } else { "--to" }).collect();
            if !missing.is_empty() {
                return Err(QErr::usage(format!(
                    "q write glossary-check apply: the following arguments are required: {}",
                    missing.join(", ")
                )));
            }
            let src = a.value("from").unwrap_or("").to_lowercase();
            let dst = a.value("to").unwrap_or("").to_lowercase();
            let (g, s, t) = (a.pos("glossary").unwrap_or(""), a.pos("source").unwrap_or(""), a.pos("target").unwrap_or(""));
            match apply(g, s, t, &src, &dst) {
                Ok(found) => Ok(report("apply", &found, a.flag("json"))),
                Err(e) => Ok(cannot_read(&e)),
            }
        }
        "extract" => {
            let Some(a) = args::parse(&EXTRACT, rest)? else { return Ok(0) };
            let Some(lang) = a.value("lang") else {
                return Err(QErr::usage("q write glossary-check extract: the following arguments are required: --lang"));
            };
            let found = match extract(a.pos("file").unwrap_or(""), lang, a.value("glossary"), a.int("min").unwrap_or(2)) {
                Ok(f) => f,
                Err(e) => return Ok(cannot_read(&e)),
            };
            let total = found.len();
            let limit = usize::try_from(a.int("limit").unwrap_or(30)).ok().filter(|n| *n > 0).unwrap_or(usize::MAX);
            let found: Vec<_> = found.into_iter().take(limit).collect();
            if a.flag("json") {
                let list: Vec<Value> =
                    found.iter().map(|(n, t)| obj! {"count" => *n, "term" => t.as_str()}).collect();
                out::line(&pyjson::dumps(&Value::Array(list), Opts::utf8().indent(1)));
            } else {
                let cut = if found.len() < total { format!(", the {} most frequent shown (all: --limit 0)", found.len()) } else { String::new() };
                out::line(&format!("glossary_check extract: {total} candidate(s){cut}"));
                for (n, t) in &found {
                    out::line(&format!("CANDIDATE {n} {t}"));
                }
            }
            Ok(0)
        }
        "-h" | "--help" => {
            out::line("usage: q write glossary-check [-h] {lint,apply,extract} ...");
            Ok(0)
        }
        other => Err(QErr::usage(format!(
            "q write glossary-check: argument command: invalid choice: '{other}' (choose from 'lint', 'apply', 'extract')"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn csv_and_row_split() {
        assert_eq!(csv_rows("a,\"b,c\"\n\nd", ','), vec![vec!["a", "b,c"], vec![], vec!["d"]]);
        assert_eq!(split_row("| a | b\\|c |"), vec![" a ", " b\\|c "]);
    }
}
