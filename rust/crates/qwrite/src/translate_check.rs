//! Port of plugins/q-write/skills/translate/scripts/translate_check.py @c74bc0e03ca4.
//!
//! Compare a translated Markdown or plain-text file with its source: structure, code, links, left-over source
//! text. Read only; nothing is sent or written. Rules T01…T10 as in the Python script; T07b finds English
//! left in a Vietnamese or Japanese target; T11 paragraphs and T12 table cells that the target lost.
//! Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::StaticRe;
use qlib::{obj, out, re_static, text};
use std::collections::BTreeMap;

const LANGS: &[&str] = &["vi", "ja", "en"];

re_static!(FENCE, r"^\s{0,3}(```+|~~~+)");
re_static!(HEADING, r"^\s{0,3}(#{1,6})\s+\S");
re_static!(TABLE_ROW, r"^\s*\|.*\|\s*$");
re_static!(TABLE_SEP, r"^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$");
re_static!(LIST_ITEM, r"^\s*(?:[-*+]|\d+[.)])\s+\S");
re_static!(LINK, r#"\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)"#);
re_static!(URL, r"(?<![(<\w])https?://[^\s)>\]]+");
re_static!(INLINE, r"(`+)(.+?)\1");
re_static!(KANA_KANJI, "[\u{3040}-\u{30ff}\u{3400}-\u{4dbf}\u{4e00}-\u{9fff}]");
re_static!(VI_LETTER, "[ăâđêôơưĂÂĐÊÔƠƯ\u{1ea0}-\u{1ef9}]");
re_static!(
    JA_HALF_PUNCT,
    "[\u{3040}-\u{30ff}\u{4e00}-\u{9fff}][,.](?=\\s|$|[\u{3040}-\u{30ff}\u{4e00}-\u{9fff}])"
);
re_static!(ENGLISH_RUN, r"(?:[A-Za-z][A-Za-z'’-]*[,;:]?[ \t]+){4,}[A-Za-z][A-Za-z'’-]*");
re_static!(LOWER_WORD, r"(?<![A-Za-z'’-])[a-z]{2,}");
re_static!(COMMENT, r"<!--.*?-->|</?[A-Za-z][^<>]*>");
re_static!(LINE_MARK, r"^\s*(?:#{1,6}\s+|>\s*|(?:[-*+]|\d+[.)])\s+)*");
const OPEN_TERM: &str = "[??";

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &FENCE, &HEADING, &TABLE_ROW, &TABLE_SEP, &LIST_ITEM, &LINK, &URL, &INLINE, &KANA_KANJI, &VI_LETTER,
        &JA_HALF_PUNCT, &ENGLISH_RUN, &LOWER_WORD, &COMMENT, &LINE_MARK,
    ]
}

const SPEC: Spec = Spec::new(
    "q write translate-check",
    &[Opt::value("to").choices(LANGS), Opt::value("from").choices(LANGS), Opt::value("glossary").help("terms that may stay English"), Opt::flag("json")],
    &[Pos::one("source"), Pos::one("target")],
);

struct Finding {
    level: &'static str,
    rule: &'static str,
    line: usize,
    message: String,
}

struct Table {
    rows: usize,
    cols: usize,
    line: usize,
    cells: Vec<Vec<String>>,
}

/// The prose between two headings.
#[derive(Default)]
struct Section {
    title: String,
    line: usize,
    paragraphs: usize,
    /// Characters without spaces; a Japanese one counts as two, since it holds about two Latin letters.
    size: usize,
    /// The size of each paragraph; empty for `whole`.
    lengths: Vec<usize>,
    items: usize,
}

#[derive(Default)]
struct Parsed {
    headings: Vec<(usize, usize)>,
    code: Vec<String>,
    tables: Vec<Table>,
    links: Vec<String>,
    inline: Vec<String>,
    items: usize,
    prose: Vec<(usize, String)>,
    sections: Vec<Section>,
}

fn re(s: &StaticRe) -> Result<&qlib::re::Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

fn read(path: &str) -> Result<String, QErr> {
    let s = if crate::word::is_word(path) && std::path::Path::new(path).is_file() {
        crate::word::read(path).map_err(|e| QErr::failed(format!("{path}: {}", e.msg)))?
    } else {
        crate::source::read_named(path)?
    };
    Ok(text::nfc(&s).replace("\r\n", "\n").replace('\r', "\n"))
}

/// Split the file into prose lines (with line numbers) and the structures the rules compare. `word`: the text of a
/// Word file, where every line is a paragraph; elsewhere an empty line ends one.
fn parse(t: &str, word: bool) -> Result<Parsed, QErr> {
    let (fence_re, heading_re, row_re, sep_re, item_re) =
        (re(&FENCE)?, re(&HEADING)?, re(&TABLE_ROW)?, re(&TABLE_SEP)?, re(&LIST_ITEM)?);
    let (link_re, url_re, inline_re) = (re(&LINK)?, re(&URL)?, re(&INLINE)?);
    let mut out = Parsed { sections: vec![Section::default()], ..Parsed::default() };
    let mut fence: Option<char> = None;
    let mut block: Vec<&str> = Vec::new();
    let mut in_table = false;
    // the line belongs to the paragraph or list item before it
    let mut goes_on = false;
    let mut in_item = false;
    for (i, line) in t.split('\n').enumerate() {
        let no = i + 1;
        let m = fence_re.match_start(line);
        if let Some(f) = fence {
            if m.as_ref().is_some_and(|m| m.group_str(1).starts_with(f)) {
                out.code.push(block.join("\n"));
                fence = None;
                block.clear();
            } else {
                block.push(line);
            }
            continue;
        }
        if let Some(m) = m {
            fence = m.group_str(1).chars().next();
            block.clear();
            goes_on = false;
            continue;
        }
        let row = row_re.match_start(line).is_some();
        if row {
            if !in_table {
                let cols = text::strip(line).trim_matches('|').matches('|').count() + 1;
                out.tables.push(Table { rows: 0, cols, line: no, cells: Vec::new() });
                in_table = true;
            }
            if sep_re.match_start(line).is_none()
                && let Some(tb) = out.tables.last_mut()
            {
                tb.rows += 1;
                tb.cells.push(crate::glossary_check::split_row(line));
            }
        } else {
            in_table = false;
        }
        let head = heading_re.match_start(line);
        let item = item_re.match_start(line).is_some();
        if let Some(h) = &head {
            out.headings.push((h.group_str(1).len(), no));
            let title = text::strip(line.trim_matches([' ', '#'])).to_owned();
            out.sections.push(Section { title, line: no, ..Section::default() });
        }
        if item {
            out.items += 1;
        }
        if let Some(sec) = out.sections.last_mut() {
            let bare = text::strip(line);
            if row || head.is_some() || bare.is_empty() || bare.starts_with('<') {
                goes_on = false;
            } else if item {
                sec.items += 1;
                goes_on = !word;
                in_item = true;
            } else {
                if !goes_on {
                    sec.paragraphs += 1;
                    sec.lengths.push(0);
                    in_item = false;
                }
                goes_on = !word;
                let size = bare.chars().filter(|c| !c.is_whitespace()).map(|c| 1 + usize::from(c >= '\u{3000}')).sum::<usize>();
                sec.size += size;
                if let Some(last) = sec.lengths.last_mut().filter(|_| !in_item) {
                    *last += size;
                }
            }
        }
        out.inline.extend(inline_re.find_iter(line).iter().map(|s| text::strip(s.group_str(2)).to_owned()));
        out.links.extend(link_re.findall(line).into_iter().map(str::to_owned));
        out.links.extend(url_re.findall(line).into_iter().map(str::to_owned));
        let prose = inline_re.sub_fn(line, 0, |_| " ".to_owned());
        let prose = link_re.sub_fn(&prose, 0, |_| "]".to_owned());
        let prose = url_re.sub_fn(&prose, 0, |_| " ".to_owned());
        out.prose.push((no, prose));
    }
    if fence.is_some() {
        out.code.push(block.join("\n"));
    }
    Ok(out)
}

fn counted(values: &[String]) -> BTreeMap<&str, usize> {
    let mut result = BTreeMap::new();
    for v in values {
        *result.entry(v.as_str()).or_insert(0) += 1;
    }
    result
}

/// Items in a and not in b, by count; at most five, for the message.
fn diff_names(a: &[String], b: &[String]) -> String {
    let (ca, cb) = (counted(a), counted(b));
    let gone: Vec<&str> = ca.iter().filter(|(k, n)| **n > cb.get(*k).copied().unwrap_or(0)).map(|(k, _)| *k).collect();
    let head = gone.iter().take(5).copied().collect::<Vec<_>>().join(", ");
    if gone.len() > 5 { format!("{head} …") } else { head }
}

fn or_dash(s: String) -> String {
    if s.is_empty() { "-".to_owned() } else { s }
}

/// How badly `have` characters fit as the translation of `source` ones: the square of the difference in standard
/// deviations. Two translations of one paragraph differ in length by about 20%, short ones by more.
#[allow(clippy::cast_precision_loss)]
fn misfit(source: usize, have: usize, factor: f64) -> f64 {
    let expected = source.max(1) as f64 * factor;
    let off = (have.max(1) as f64 / expected).ln();
    off * off / (0.04 + 0.5 / expected)
}

/// The smallest misfit of the target as the source in the same order, one paragraph for one, with the paragraphs that
/// are too few left out (`lost`) or joined to their neighbours, where one may also be split in two at a price of 3.
fn fit(s: &[usize], t: &[usize], factor: f64, lost: bool) -> f64 {
    let room = s.len().saturating_sub(t.len()) + 2;
    // row i, column b: i paragraphs of the source are read, and i + b - room of the target
    let mut cost = vec![vec![f64::INFINITY; room + 3]; s.len() + 1];
    let put = |cost: &mut Vec<Vec<f64>>, i: usize, b: usize, value: f64| {
        if let Some(c) = cost.get_mut(i).and_then(|row| row.get_mut(b)) {
            *c = c.min(value);
        }
    };
    put(&mut cost, 0, room, 0.0);
    for i in 0..s.len() {
        for b in 0..room + 3 {
            let so_far = cost.get(i).and_then(|row| row.get(b)).copied().unwrap_or(f64::INFINITY);
            let Some(j) = (i + b).checked_sub(room).filter(|_| so_far.is_finite()) else { continue };
            if let Some(&have) = t.get(j) {
                let mut joined = 0;
                for (k, part) in s.iter().skip(i).take(if lost { 1 } else { b + 1 }).enumerate() {
                    joined += part;
                    put(&mut cost, i + k + 1, b - k, so_far + misfit(joined, have, factor));
                }
            }
            if lost && b > 0 {
                put(&mut cost, i + 1, b - 1, so_far);
            }
            if let (false, Some(&part), Some(&[x, y])) = (lost, s.get(i), t.get(j..j + 2)) {
                put(&mut cost, i + 1, b + 1, so_far + 3.0 + misfit(part, x + y, factor));
            }
        }
    }
    cost.last().and_then(|row| row.get(2)).copied().unwrap_or(f64::INFINITY)
}

/// Fewer paragraphs, and the lengths fit "left out" clearly better than "joined". Measured with one paragraph taken out
/// at a time, in runs of 2, 3 and 6 paragraphs of nine texts written in vi, ja and en: 1,133 of 1,512 noticed (68 to 85%
/// in each of the six directions), and 514 of 748 in the README pairs of this repository. No false alarm in 972 + 500
/// made merges. Unseen is above all a paragraph under half as long as its shorter neighbour (225 of 290).
fn unmerged(s: &Section, t: &Section, factor: f64) -> bool {
    let fewer = s.lengths.len().saturating_sub(t.lengths.len());
    // many gone and the length kept: the text was laid out anew; more than 60 would take too long to compare
    if fewer == 0 || t.lengths.is_empty() || fewer > 1 && fewer * 4 > s.lengths.len() || fewer > 60 {
        return false;
    }
    fit(&s.lengths, &t.lengths, factor, false) - fit(&s.lengths, &t.lengths, factor, true) > 4.0
}

/// How much longer a text gets from one language to the other, in the sizes of `Section`: Vietnamese is the shortest,
/// Japanese and English are alike. `from`: as given, else Vietnamese when 5% of the letters are of its own.
fn growth(source: &str, from: Option<&str>, to: &str) -> f64 {
    let own = || {
        let (mut letters, mut vi) = (0, 0);
        for c in source.chars().filter(|c| c.is_alphabetic()) {
            letters += 1;
            vi += usize::from("ăâđêôơưĂÂĐÊÔƠƯ".contains(c) || ('\u{1ea0}'..='\u{1ef9}').contains(&c));
        }
        vi * 20 > letters
    };
    match (from.map_or_else(own, |l| l == "vi"), to == "vi") {
        (true, false) => 1.15,
        (false, true) => 1.0 / 1.15,
        _ => 1.0,
    }
}

/// T11: the paragraphs that one section of the target lost. Paragraphs joined or split keep their length, so a lower
/// count alone says nothing: among 664 sections of the README pairs of this repository (vi, en) none that has fewer
/// paragraphs than the other language is below 0.66 of its length.
fn lost_paragraphs(s: &Section, t: &Section, factor: f64) -> Option<(&'static str, String)> {
    if t.paragraphs >= s.paragraphs {
        return None;
    }
    let below = |percent: usize| t.size * 100 < s.size * percent;
    let none = t.paragraphs == 0 && t.items <= s.items;
    let gone = below(35) && (none || s.paragraphs >= 4 && t.paragraphs * 4 <= s.paragraphs);
    let fewer = below(65) || s.paragraphs >= 5 && t.paragraphs * 10 <= s.paragraphs * 6 && below(80);
    // a list that grew may hold the text; T06 reports it
    let listed = t.items > s.items;
    if !gone && (listed || !fewer && !unmerged(s, t, factor)) {
        return None;
    }
    let name = text::slice(&t.title, 0, Some(40));
    let place = if name.is_empty() { "before the first heading".to_owned() } else { format!("section \"{name}\"") };
    let ask = if gone { "the text is missing" } else { "is a part missing?" };
    let level = if gone { "FAIL" } else { "CHECK" };
    Some((level, format!("{place}: paragraphs: source {}, target {}: {ask}", s.paragraphs, t.paragraphs)))
}

/// One section with all the prose, for two files whose headings do not pair up.
fn whole(sections: &[Section]) -> Section {
    let sum = |f: fn(&Section) -> usize| sections.iter().map(f).sum();
    Section { title: "(whole file)".to_owned(), line: 0, paragraphs: sum(|s| s.paragraphs), size: sum(|s| s.size), lengths: Vec::new(), items: sum(|s| s.items) }
}

/// T12: places of the cells that hold something in the source and nothing in the target; a dash is nothing.
fn emptied(s: &Table, t: &Table) -> Vec<String> {
    let filled = |c: &str| c.chars().any(|c| !c.is_whitespace() && !matches!(c, '-' | '–' | '—' | '―' | '‐' | 'ー' | '−' | '*' | '_'));
    let mut out = Vec::new();
    for (i, (a, b)) in s.cells.iter().zip(&t.cells).enumerate() {
        for (j, (x, y)) in a.iter().zip(b).enumerate() {
            if filled(x) && text::strip(y).is_empty() {
                out.push(format!("row {} column {}", i + 1, j + 1));
            }
        }
    }
    out
}

/// The text of a line without list, heading and emphasis marks, for the comparison with a glossary term.
fn bare(line: &str) -> Result<String, QErr> {
    let s = re(&LINE_MARK)?.sub_fn(line, 1, |_| String::new());
    Ok(text::strip(&s).trim_matches(|c| matches!(c, '*' | '_' | '|' | ' ' | '.' | ':')).to_lowercase())
}

/// T07b: five English words in a row on a line without any letter of the target language. A run of capitalised
/// words only is a name ("Azure Active Directory Domain Services").
fn english_left(prose: &str, glossary: &[String]) -> Result<bool, QErr> {
    let line = re(&COMMENT)?.sub_fn(prose, 0, |_| " ".to_owned());
    if line.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) {
        return Ok(false);
    }
    let lower = re(&LOWER_WORD)?;
    if !re(&ENGLISH_RUN)?.find_iter(&line).iter().any(|m| lower.is_match(m.as_str())) {
        return Ok(false);
    }
    let own = bare(&line)?;
    Ok(!glossary.iter().any(|t| t.to_lowercase() == own))
}

fn check(
    source: &str,
    target: &str,
    to: &str,
    src_lang: Option<&str>,
    glossary: &[String],
    word: (bool, bool),
) -> Result<Vec<Finding>, QErr> {
    let (mut s, mut t) = (parse(source, word.0)?, parse(target, word.1)?);
    if word.0 != word.1 {
        // the text of a Word file has no marks for code and links
        for p in [&mut s, &mut t] {
            p.code.clear();
            p.links.clear();
            p.inline.clear();
        }
    }
    let mut found = Vec::new();
    let mut add = |level, rule, line, message: String| found.push(Finding { level, rule, line, message });

    let sl: Vec<usize> = s.headings.iter().map(|h| h.0).collect();
    let tl: Vec<usize> = t.headings.iter().map(|h| h.0).collect();
    if sl != tl {
        let n = sl.len().min(tl.len());
        let at = sl.iter().zip(&tl).position(|(x, y)| x != y).unwrap_or(n);
        let line = t.headings.get(at).map_or(0, |h| h.1);
        add(
            "FAIL",
            "T01",
            line,
            format!(
                "headings differ: source {}, target {}; first difference at heading {}",
                sl.len(),
                tl.len(),
                at + 1
            ),
        );
    }
    if s.code.len() == t.code.len() {
        for (i, (a, b)) in s.code.iter().zip(&t.code).enumerate() {
            if a != b {
                add("FAIL", "T02", 0, format!("code block {} differs from the source (code is never translated)", i + 1));
            }
        }
    } else {
        add("FAIL", "T02", 0, format!("code blocks: source {}, target {}", s.code.len(), t.code.len()));
    }
    if s.tables.len() == t.tables.len() {
        for (i, (a, b)) in s.tables.iter().zip(&t.tables).enumerate() {
            if (a.rows, a.cols) != (b.rows, b.cols) {
                add(
                    "FAIL",
                    "T03",
                    b.line,
                    format!(
                        "table {}: source {} rows x {} columns, target {} x {}",
                        i + 1,
                        a.rows,
                        a.cols,
                        b.rows,
                        b.cols
                    ),
                );
                continue;
            }
            let places = emptied(a, b);
            if !places.is_empty() {
                let more = if places.len() > 5 { format!(" and {} more", places.len() - 5) } else { String::new() };
                let shown = places.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
                add("CHECK", "T12", b.line, format!("table {}: empty in the target, filled in the source: {shown}{more}", i + 1));
            }
        }
    } else {
        add("FAIL", "T03", 0, format!("tables: source {}, target {}", s.tables.len(), t.tables.len()));
    }
    if counted(&s.links) != counted(&t.links) {
        add(
            "FAIL",
            "T04",
            0,
            format!(
                "link targets differ; missing in target: {}; extra: {}",
                or_dash(diff_names(&s.links, &t.links)),
                or_dash(diff_names(&t.links, &s.links))
            ),
        );
    }
    if counted(&s.inline) != counted(&t.inline) {
        add(
            "FAIL",
            "T05",
            0,
            format!(
                "inline code differs; missing in target: {}; extra: {}",
                or_dash(diff_names(&s.inline, &t.inline)),
                or_dash(diff_names(&t.inline, &s.inline))
            ),
        );
    }
    if s.items != t.items {
        add("CHECK", "T06", 0, format!("list items: source {}, target {}", s.items, t.items));
    }
    let factor = growth(source, src_lang, to);
    if sl.len() == tl.len() {
        for (a, b) in s.sections.iter().zip(&t.sections) {
            if let Some((level, message)) = lost_paragraphs(a, b, factor) {
                add(level, "T11", b.line, message);
            }
        }
    } else if let Some((level, message)) = lost_paragraphs(&whole(&s.sections), &whole(&t.sections), factor) {
        add(level, "T11", 0, message);
    }
    let mut leftover: Option<(&StaticRe, &str)> = None;
    if matches!(to, "vi" | "en") && matches!(src_lang, None | Some("ja")) {
        leftover = Some((&KANA_KANJI, "Japanese"));
    } else if matches!(to, "ja" | "en") && matches!(src_lang, None | Some("vi")) {
        leftover = Some((&VI_LETTER, "Vietnamese"));
    }
    if let Some((r, _)) = leftover
        && src_lang.is_none()
        && !re(r)?.is_match(source)
    {
        leftover = None;
    }
    let from_english = match src_lang {
        None => !re(&KANA_KANJI)?.is_match(source) && !re(&VI_LETTER)?.is_match(source),
        Some(l) => l == "en",
    };
    let half = re(&JA_HALF_PUNCT)?;
    // a fence deep in a list or in a quote is prose for `parse` (as in Python); its lines are still code for T07b
    let raw_lines: Vec<&str> = target.split('\n').collect();
    let mut deep_code = false;
    for (no, prose) in &t.prose {
        if let Some((r, name)) = leftover
            && re(r)?.is_match(prose)
        {
            add(
                "CHECK",
                "T07",
                *no,
                format!("{name} text left in the target; keep it only for a label or term you name in the report"),
            );
        }
        let raw = raw_lines.get(*no - 1).copied().unwrap_or("");
        let mark = raw.trim_start_matches(|c: char| c == '>' || c.is_whitespace());
        if mark.starts_with("```") || mark.starts_with("~~~") {
            deep_code = !deep_code;
        } else if from_english && to != "en" && !deep_code && english_left(prose, glossary)? {
            add(
                "CHECK",
                "T07b",
                *no,
                "English text left in the target; keep it only for a name or term you name in the report".to_owned(),
            );
        }
        if prose.contains(OPEN_TERM) {
            add("CHECK", "T08", *no, "open term \"[??\" left: list it in the report".to_owned());
        }
        if to == "ja" && half.is_match(prose) {
            add("CHECK", "T09", *no, "half-width \",\" or \".\" after Japanese text: use 、 or 。".to_owned());
        }
    }
    let (a, b) = (text::len(text::strip(source)), text::len(text::strip(target)));
    if a > 0 && b * 3 < a {
        add("CHECK", "T10", 0, format!("target is {b} characters, source {a}: is a part missing?"));
    }
    Ok(found)
}

/// `q write translate-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let Some(to) = a.value("to") else {
        return Err(QErr::usage("q write translate-check: the following arguments are required: --to"));
    };
    let src_lang = a.value("from");
    let (source, target) = (a.pos("source").unwrap_or(""), a.pos("target").unwrap_or(""));
    let terms = |path: &str| crate::glossary_check::terms(path, to);
    let glossary = match a.value("glossary").map(terms).transpose() {
        Ok(g) => g.unwrap_or_default(),
        Err(e) => {
            out::err_line(&format!("translate_check: cannot read the glossary: {}", e.msg));
            return Ok(2);
        }
    };
    let texts = read(source).and_then(|s| Ok((s, read(target)?)));
    let word = (crate::word::is_word(source), crate::word::is_word(target));
    let found = match texts.and_then(|(s, t)| check(&s, &t, to, src_lang, &glossary, word)) {
        Ok(f) => f,
        Err(e) => {
            out::err_line(&format!("translate_check: cannot read: {}", e.msg));
            return Ok(2);
        }
    };
    let fails = found.iter().filter(|f| f.level == "FAIL").count();
    let checks = found.len() - fails;
    if a.flag("json") {
        let list: Vec<Value> = found
            .iter()
            .map(|f| obj! {"level" => f.level, "rule" => f.rule, "line" => f.line, "message" => f.message.as_str()})
            .collect();
        let v = obj! {"fail" => fails, "check" => checks, "findings" => Value::Array(list)};
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&format!(
            "translate_check: {}, {fails} FAIL, {checks} CHECK",
            if fails > 0 { "FAIL" } else { "OK" }
        ));
        for f in &found {
            let at = if f.line > 0 { format!(" line {}", f.line) } else { String::new() };
            out::line(&format!("{} {}{at}: {}", f.level, f.rule, f.message));
        }
        if word.0 || word.1 {
            let half = if word.0 == word.1 { "" } else { "; code and links are not compared with a Word file" };
            out::line(&format!(
                "Word file: a line is one paragraph or table row; headers, footers and comments are not compared{half}"
            ));
        }
    }
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn code_and_link_differences_fail() {
        let src = "# A\n\n```\nx = 1\n```\n\nSee [a](http://a/b) and `cmd`.\n";
        let tgt = "# A\n\n```\nx = 2\n```\n\nXem [a](http://a/c) và `cmd`.\n";
        let f = check(src, tgt, "vi", Some("en"), &[], (false, false)).unwrap();
        let rules: Vec<&str> = f.iter().map(|x| x.rule).collect();
        assert_eq!(rules, vec!["T02", "T04"]);
    }
}
