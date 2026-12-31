//! Port of plugins/q-write/skills/report/scripts/report_lint.py @e2ca20fd85dd.
//!
//! Machine checks for the wording and frame of a report draft (report skill). Rules R01…R10 as in the Python
//! script. Reads the one file, writes nothing, no network.
//! Exit code: 0 = no FAIL (CHECK lines may exist); 1 = at least one FAIL; 2 = usage error.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{obj, out, re_static, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};

re_static!(PLACEHOLDER, r"\bTODO\b|\bTBD\b|\bXXX\b|\?\?\?|○○|〇〇|\[\.\.\.\]|\[…\]");
re_static!(
    SUMMARY_HEAD,
    r"tóm tắt|tóm lược|kết luận|tình trạng chung|nội dung đề nghị|summary|conclusion|key findings|overall status|what is to be approved|要旨|要約|概要|結論|まとめ|全体状況|稟議事項|件名",
    I
);
re_static!(DECISION_HEAD, r"kết luận|quyết định|decisions?|決定事項|結論", I);
re_static!(DISCUSSION_HEAD, r"nội dung trao đổi|discussion|議事内容", I);
re_static!(HEADING, r"^(#{1,6})\s+(.*?)\s*#*\s*$");
re_static!(NUMBER, r"^(?:第\s*(\d+)|([IVXLC]+)[.)]|(\d+)[.)]?(?=\s)|(\d+(?:\.\d+)+)\.?(?=\s))");
re_static!(DATE_DMY, r"\b\d{1,2}/\d{1,2}/\d{4}\b");
re_static!(DATE_ISO, r"\b\d{4}-\d{2}-\d{2}\b");
re_static!(DATE_YMD, r"\b\d{4}/\d{1,2}/\d{1,2}\b");
re_static!(DATE_VI, r"ngày\s+\d{1,2}\s+tháng\s+\d{1,2}\s+năm\s+\d{4}", I);
re_static!(DATE_JA, r"\d{4}\s*年\s*\d{1,2}\s*月\s*\d{1,2}\s*日");
re_static!(
    DATE_EN,
    r"\b\d{1,2}\s+(January|February|March|April|May|June|July|August|September|October|November|December)\s+\d{4}\b"
);
re_static!(VI_EN_THOUSANDS, r"(?<![\d.,])\d{1,3}(?:,\d{3})+(?:\.\d+)?(?![\d.,])");
// `1.200 triệu` is right in Vietnamese: up to three digits, a point and exactly three digits are thousands
re_static!(
    VI_EN_DECIMAL,
    r"(?<![\d.,v])(?![1-9]\d{0,2}\.\d{3}(?!\d))\d+\.\d+\s?(?:%|triệu|tỷ|nghìn|giờ|ngày|phút|giây|kg|km|cm|mm|MB|GB|KB|TB|ms|đồng|USD|VND)(?![\w])"
);
re_static!(JA_CHAR, r"[぀-ヿ一-鿿]");
re_static!(VI_CHAR, "[ăâđêôơưạ-ỹ]", I);
re_static!(CAPTION, r"^\s*(?:\*\*|_)?\s*(?:Bảng|Hình|Table|Figure|表|図)\s*[0-9A-Z]+(?:[.:：　]|\s*$)", I);
re_static!(CHANGE, r"(?<![\w.\-/])[+\-−±]\d+(?:[.,]\d+)?\s?(%|％|pt|points?|điểm|件|個|人)?(?![\w/\-])");
re_static!(
    COMPARE,
    r"so với|vs\.?|versus|compared|than|from \S+ to|từ \S+ (?:lên|xuống)|比|前月|前週|前年|前回|tháng trước|tuần trước|năm trước|kỳ trước|last (?:month|week|year|quarter)|baseline",
    I
);
re_static!(ACRONYM, r"(?<![A-Za-z0-9_/.-])([A-Z]{2,6})(?![A-Za-z0-9_-])");
re_static!(INLINE_CODE, r"`[^`]*`");
re_static!(EN_SPLIT, r"(?<=[.!?])\s+");
re_static!(TABLE_SEP, r"^\s*\|?\s*:?-{3,}");
re_static!(SPACE, r"\s");
re_static!(LIST_LINE, r"^\s*(?:[-*+•・]|\d+[.)])\s");
// "(1) … (2) …", "1) … 2) …", "a) … đ) …", "(i) … (ii) …", "① … ② …" inside a line; not "3(a)", "điểm a)"
re_static!(
    INLINE_ITEM,
    r"(?<![\w)）])[(（](?:\d{1,2}|[a-hđ]|i{1,3}|iv|vi{0,3})[)）]|(?<![\w(（.,])(?:\d{1,2}|[a-hđ])[)）]|(?<=[、。，：:はがを])\d{1,2}[)）]|[①-⑨]",
    I
);
re_static!(REFERENCE, r"(?:điểm|khoản|mục|điều|hình|bảng|sections?|clauses?|items?|steps?|figures?|tables?)\s*$|[図表項条の]\s*$", I);
re_static!(ENTITY, r"&(?:#\d+|#x[0-9a-f]+|[a-z][a-z0-9]*);", I);
re_static!(IN_BRACKETS, r"[(（][^()（）]*[)）]");
re_static!(LINK_TARGET, r"\]\([^)]*\)|\]\[[^\]]*\]");
// parts of a sentence, and the figure of a part: its number and the word after it
re_static!(PART, r",\s+(?:và\s+|and\s+)?|\s+(?:và|and)\s+|、");
re_static!(FIGURE, r"(?<![A-Za-z0-9_.,])(\d+(?:[.,]\d+)*)\s?(%|％|[^\W\d_]+)");
re_static!(FIGURE_FIRST, r"^(?:(?:trong đó|gồm|bao gồm|có|of (?:whom|which|these)|including|with|うち)\s*(?:có\s+)?)?\d");
re_static!(NOT_A_COUNT, r"\d{1,2}[/:h.]\d{1,2}(?:[/.]\d{2,4})?|\d{4}-\d{2}-\d{2}|(?:ngày|tháng|năm|quý|tuần|january|february|march|april|may|june|july|august|september|october|november|december|in|since|version)\s+\d+|\d{1,2} (?:january|february|march|april|may|june|july|august|september|october|november|december)|\d+[年月日時]", I);

const KNOWN_ACRONYMS: &[&str] = &[
    "OK", "PDF", "HTML", "CSS", "URL", "ID", "IT", "AI", "CPU", "GPU", "OS", "PC", "USB", "CSV", "JSON", "XML", "API",
    "UI", "QA", "TODO", "TBD", "XXX", "VN", "JP", "EN", "VI", "JA", "PM", "AM", "USD", "VND", "JPY", "GB", "MB", "KB",
    "TB", "IP", "SQL", "FAQ", "PR",
];

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &PLACEHOLDER, &SUMMARY_HEAD, &DECISION_HEAD, &DISCUSSION_HEAD, &HEADING, &NUMBER, &DATE_DMY, &DATE_ISO,
        &DATE_YMD, &DATE_VI, &DATE_JA, &DATE_EN, &VI_EN_THOUSANDS, &VI_EN_DECIMAL, &JA_CHAR,
        &VI_CHAR, &CAPTION, &CHANGE, &COMPARE, &ACRONYM, &INLINE_CODE, &EN_SPLIT, &TABLE_SEP, &SPACE,
        &LIST_LINE, &INLINE_ITEM, &REFERENCE, &ENTITY, &IN_BRACKETS, &LINK_TARGET, &PART, &FIGURE, &FIGURE_FIRST,
        &NOT_A_COUNT,
    ]
}

const SPEC: Spec = Spec::new(
    "q write report-lint",
    &[
        Opt::value("lang").choices(&["auto", "vi", "ja", "en"]),
        Opt::value("type").choices(&["report", "brief", "status", "minutes", "approval"]),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

struct Item {
    level: &'static str,
    rule: &'static str,
    line: usize,
    message: String,
}

fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

fn detect_lang(t: &str) -> Result<&'static str, QErr> {
    if re(&JA_CHAR)?.findall(t).len() >= 20 {
        return Ok("ja");
    }
    let letters = t.chars().filter(|c| c.is_alphabetic()).count().max(1);
    let vi = re(&VI_CHAR)?.findall(t).len();
    #[allow(clippy::cast_precision_loss)]
    let ratio = vi as f64 / letters as f64;
    Ok(if ratio >= 0.03 { "vi" } else { "en" })
}

/// `[(line number, text)]` with code blocks, front matter and HTML comments removed; inline code blanked.
fn prose_lines(t: &str) -> Result<Vec<(usize, String)>, QErr> {
    let code = re(&INLINE_CODE)?;
    let lines = text::splitlines(t, false);
    let mut start = 0;
    if lines.first().is_some_and(|l| text::strip(l) == "---")
        && let Some(i) = lines.iter().skip(1).position(|l| text::strip(l) == "---")
    {
        start = i + 2;
    }
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    let mut in_comment = false;
    for (i, raw) in lines.iter().enumerate().skip(start) {
        let no = i + 1;
        let s = text::strip(raw);
        if let Some(f) = &fence {
            if s.starts_with(f.as_str()) {
                fence = None;
            }
            continue;
        }
        if s.starts_with("```") || s.starts_with("~~~") {
            fence = Some(text::slice(s, 0, Some(3)).to_owned());
            continue;
        }
        let mut line: String = (*raw).to_owned();
        if in_comment {
            if let Some((_, after)) = line.split_once("-->") {
                line = after.to_owned();
                in_comment = false;
            } else {
                continue;
            }
        }
        if let Some((before, after)) = line.split_once("<!--") {
            line = match after.split_once("-->") {
                Some((_, rest)) => format!("{before}{rest}"),
                None => {
                    in_comment = true;
                    before.to_owned()
                }
            };
        }
        out.push((no, code.sub_fn(&line, 0, |_| String::new())));
    }
    Ok(out)
}

fn sentences<'a>(line: &'a str, lang: &str) -> Result<Vec<&'a str>, QErr> {
    let parts: Vec<&str> = if lang == "ja" {
        let mut parts = Vec::new();
        let mut start = 0;
        for (b, c) in line.char_indices() {
            if matches!(c, '。' | '！' | '？') {
                let end = b + c.len_utf8();
                parts.push(line.get(start..end).unwrap_or(""));
                start = end;
            }
        }
        parts.push(line.get(start..).unwrap_or(""));
        parts
    } else {
        re(&EN_SPLIT)?.split(line, 0)
    };
    Ok(parts.into_iter().filter(|s| !text::strip(s).is_empty()).collect())
}

fn roman(value: &str) -> i64 {
    let val = |c: char| match c {
        'I' => 1,
        'V' => 5,
        'X' => 10,
        'L' => 50,
        'C' => 100,
        _ => 0,
    };
    let chars: Vec<char> = value.chars().collect();
    let mut total = 0;
    for (i, &ch) in chars.iter().enumerate() {
        let v = val(ch);
        let next = chars.get(i + 1).map_or(0, |&c| val(c));
        total += if next > v { -v } else { v };
    }
    total
}

/// Items that a sentence marks: "(1) … (2) …", "a) … b) …", "①…②…" with words after each mark, or parts between `;`.
fn marked_items(sent: &str) -> Result<usize, QErr> {
    let sent = re(&ENTITY)?.sub_fn(sent, 0, |_| " ".to_owned());
    let marks = re(&INLINE_ITEM)?.find_iter(&sent);
    let reference = re(&REFERENCE)?;
    let mut n = 0;
    for (i, m) in marks.iter().enumerate() {
        let before = sent.get(..m.start()).unwrap_or("");
        let end = marks.get(i + 1).map_or(sent.len(), |x| x.start());
        let words = sent.get(m.end()..end).unwrap_or("").chars().filter(|c| c.is_alphanumeric()).count();
        n += usize::from(words > 1 && !reference.is_match(before));
    }
    let outside = re(&IN_BRACKETS)?.sub_fn(&sent, 0, |_| String::new());
    let parts = outside.split([';', '；']).filter(|p| p.chars().any(char::is_alphanumeric)).count();
    Ok(n.max(parts))
}

/// Parts of a sentence that each give the figure of one more thing: "52 người đồng ý, 17 người lo về … và 11 người …".
/// They open with their number, or the word after the number is the same in all.
fn figures_of_a_kind(sent: &str) -> Result<usize, QErr> {
    let plain = re(&NOT_A_COUNT)?.sub_fn(&re(&IN_BRACKETS)?.sub_fn(sent, 0, |_| String::new()), 0, |_| String::new());
    let (figure, first) = (re(&FIGURE)?, re(&FIGURE_FIRST)?);
    let mut open = 0;
    let mut units: HashMap<String, usize> = HashMap::new();
    for part in re(&PART)?.split(&plain, 0) {
        let part = text::strip(part);
        let Some(m) = figure.search(part) else { continue };
        open += usize::from(first.is_match(part));
        let unit: String = m.group_str(2).to_lowercase();
        // no space stands after a Japanese counter: its first character is the unit
        let unit = if unit.chars().next().is_some_and(|c| c > '\u{2fff}') { unit.chars().take(1).collect() } else { unit };
        *units.entry(unit).or_default() += 1;
    }
    Ok(units.into_values().max().unwrap_or(0).max(open))
}

#[allow(clippy::too_many_lines)]
fn lint(t: &str, lang: &str, kind: &str) -> Result<(String, Vec<Item>), QErr> {
    let lang: &str = if lang == "auto" { detect_lang(t)? } else { lang };
    let lines = prose_lines(t)?;
    let mut items = Vec::new();
    let mut add = |level, rule, line, message: String| items.push(Item { level, rule, line, message });
    let (heading, number) = (re(&HEADING)?, re(&NUMBER)?);

    let mut headings: Vec<(usize, usize, String)> = Vec::new();
    for (no, line) in &lines {
        if let Some(m) = heading.match_start(line) {
            headings.push((*no, m.group_str(1).len(), m.group_str(2).to_owned()));
        }
        if let Some(hit) = re(&PLACEHOLDER)?.search(line) {
            add("FAIL", "R01", *no, format!("placeholder left: '{}'", hit.as_str()));
        }
    }

    // R02 conclusion first
    let top = headings.iter().map(|h| h.1).filter(|&l| l > 1).min().unwrap_or(0);
    let body: Vec<&(usize, usize, String)> = headings.iter().filter(|h| h.1 == top).collect();
    if kind == "minutes" {
        let (dec_re, disc_re) = (re(&DECISION_HEAD)?, re(&DISCUSSION_HEAD)?);
        let dec = body.iter().find(|h| dec_re.is_match(&h.2));
        let disc = body.iter().find(|h| disc_re.is_match(&h.2));
        match (dec, disc) {
            (None, _) => add("CHECK", "R02", 0, "no decisions section (Kết luận và quyết định / 決定事項 / Decisions)".to_owned()),
            (Some(d), Some(x)) if x.0 < d.0 => {
                add("CHECK", "R02", d.0, "decisions come after the discussion: put them first".to_owned());
            }
            _ => {}
        }
    } else if kind == "brief" {
        // the finding or the request stands before the parts, without a heading
        let start = headings.first().filter(|h| h.1 == 1).map_or(0, |h| h.0);
        let end = headings.iter().find(|h| h.0 > start).map_or(usize::MAX, |h| h.0);
        let least = if lang == "ja" { 20 } else { 8 };
        let says = |l: &str| if lang == "ja" { text::len(l) } else { text::split_ws(l).len() } >= least;
        if !lines.iter().any(|(no, l)| *no > start && *no < end && says(text::strip(l))) {
            add("CHECK", "R02", start, "no first paragraph: the finding or the request comes before the parts".to_owned());
        }
    } else if let Some(first) = body.first() {
        if !re(&SUMMARY_HEAD)?.is_match(&first.2) {
            add(
                "CHECK",
                "R02",
                first.0,
                format!("first section '{}' is not a summary: write the conclusion first", text::slice(&first.2, 0, Some(50))),
            );
        }
    } else {
        add("CHECK", "R02", 0, "no section headings: is the conclusion in the first paragraph?".to_owned());
    }

    // R03 numbering per level
    let mut last: HashMap<(usize, String), i64> = HashMap::new();
    for (no, level, title) in &headings {
        let Some(m) = number.match_start(title) else { continue };
        let (kind_n, value) = if let Some(g) = m.group(1).filter(|g| !g.is_empty()) {
            ("dai".to_owned(), text::py_int(g).unwrap_or(0))
        } else if let Some(g) = m.group(2).filter(|g| !g.is_empty()) {
            ("roman".to_owned(), roman(g))
        } else if let Some(g) = m.group(3).filter(|g| !g.is_empty()) {
            ("arabic".to_owned(), text::py_int(g).unwrap_or(0))
        } else {
            let parts: Vec<&str> = m.group_str(4).split('.').collect();
            let (lastp, init) = parts.split_last().map_or(("", &[][..]), |(l, i)| (*l, i));
            (format!("dotted:{}", init.join(".")), text::py_int(lastp).unwrap_or(0))
        };
        last.retain(|k, _| k.0 <= *level);
        let key = (*level, kind_n);
        match last.get(&key) {
            Some(&prev) if value != prev + 1 => {
                add("CHECK", "R03", *no, format!("section number {value} follows {prev} at the same level"));
            }
            None if value > 1 && !key.1.starts_with("dotted") => {
                add("CHECK", "R03", *no, format!("first section number at this level is {value}, not 1"));
            }
            _ => {}
        }
        last.insert(key, value);
    }

    // R04 date formats
    let forms: [(&str, &StaticRe); 6] = [
        ("dd/mm/yyyy", &DATE_DMY),
        ("yyyy-mm-dd", &DATE_ISO),
        ("yyyy/mm/dd", &DATE_YMD),
        ("ngày … tháng … năm …", &DATE_VI),
        ("yyyy年m月d日", &DATE_JA),
        ("d Month yyyy", &DATE_EN),
    ];
    let mut found: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (no, line) in &lines {
        for (name, rx) in forms {
            if re(rx)?.is_match(line) {
                found.entry(name).or_default().push(*no);
            }
        }
    }
    if found.len() > 1 {
        let parts: Vec<String> = found
            .iter()
            .map(|(k, v)| {
                let nums: Vec<String> = v.iter().take(3).map(ToString::to_string).collect();
                format!("{k} (line {})", nums.join(", "))
            })
            .collect();
        add("CHECK", "R04", 0, format!("date formats mixed: {}", parts.join("; ")));
    }

    // R05 Vietnamese number format
    if lang == "vi" {
        for (no, line) in &lines {
            let mut line: &str = line;
            if let Some(h) = heading.match_start(line)
                && let Some(n) = number.match_start(h.group_str(2))
            {
                line = h.group_str(2).get(n.end()..).unwrap_or("");
            }
            for rx in [&VI_EN_THOUSANDS, &VI_EN_DECIMAL] {
                if let Some(m) = re(rx)?.search(line) {
                    add(
                        "CHECK",
                        "R05",
                        *no,
                        format!("'{}' is written the English way; Vietnamese uses 1.234,5", m.as_str()),
                    );
                    break;
                }
            }
        }
    }

    // R06 Japanese style mix (body sentences only)
    if lang == "ja"
        && let Some(m) = crate::ja::mixed_style(&lines)?
    {
        add(
            "CHECK",
            "R06",
            m.first_desu.min(m.first_dearu),
            format!(
                "です・ます ({}) and である ({}) mixed in body sentences: use one style (lines {} / {})",
                m.desu, m.dearu, m.first_desu, m.first_dearu
            ),
        );
    }

    // R07 long sentences
    let limit = match lang {
        "ja" => 80,
        "vi" => 45,
        _ => 35,
    };
    let mut long_count = 0;
    for (no, line) in &lines {
        let s = text::strip(line);
        if s.is_empty() || s.starts_with('|') || heading.match_start(s).is_some() {
            continue;
        }
        for sent in sentences(s, lang)? {
            let n = if lang == "ja" {
                text::len(&re(&SPACE)?.sub_fn(sent, 0, |_| String::new()))
            } else {
                text::split_ws(sent).len()
            };
            if n > limit {
                long_count += 1;
                if long_count <= 10 {
                    add(
                        "CHECK",
                        "R07",
                        *no,
                        format!(
                            "sentence of {n} {} (limit {limit}): split it",
                            if lang == "ja" { "characters" } else { "words" }
                        ),
                    );
                }
            }
        }
    }

    // R08 tables without caption
    let (sep, caption) = (re(&TABLE_SEP)?, re(&CAPTION)?);
    let is_row = |k: usize| lines.get(k).is_some_and(|l| text::strip(&l.1).starts_with('|'));
    let mut i = 0;
    while i < lines.len() {
        if is_row(i) && lines.get(i + 1).is_some_and(|l| sep.match_start(&l.1).is_some()) {
            let mut j = i;
            while is_row(j) {
                j += 1;
            }
            let near = (i.saturating_sub(2)..i).chain(j..(j + 2).min(lines.len()));
            if !near.into_iter().any(|k| lines.get(k).is_some_and(|l| caption.match_start(&l.1).is_some())) {
                let no = lines.get(i).map_or(0, |l| l.0);
                add("CHECK", "R08", no, "table without a numbered caption (Bảng 1 / 表1 / Table 1)".to_owned());
            }
            i = j;
            continue;
        }
        i += 1;
    }

    // R09 abbreviations never expanded
    let whole = lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>().join("\n");
    let set: BTreeSet<&str> =
        re(&ACRONYM)?.findall(&whole).into_iter().filter(|a| !KNOWN_ACRONYMS.contains(a)).collect();
    let mut unexplained = Vec::new();
    for ab in set {
        let r = Re::new(&format!(r"\(\s*{ab}\s*[)）,;]|（\s*{ab}\s*[)）]|{ab}\s*[（(][^)）]{{4,}}[)）]"), 0)?;
        if !r.is_match(&whole) {
            unexplained.push(ab);
        }
    }
    if !unexplained.is_empty() {
        let shown: Vec<&str> = unexplained.iter().take(10).copied().collect();
        add("CHECK", "R09", 0, format!("abbreviation(s) never given with the full form: {}", shown.join(", ")));
    }

    // R10 change without a comparison point
    let (change, compare) = (re(&CHANGE)?, re(&COMPARE)?);
    for (no, line) in &lines {
        if text::lstrip(line).starts_with('|') || compare.is_match(line) {
            continue;
        }
        if let Some(hit) = change.search(line) {
            add(
                "CHECK",
                "R10",
                *no,
                format!("change '{}' without a comparison point: say what it is compared with", text::strip(hit.as_str())),
            );
        }
    }

    // R11 a heading is the gist, not a sentence (a first heading of level 1 is the title)
    let target = re(&LINK_TARGET)?;
    for (no, _, title) in headings.iter().skip(usize::from(headings.first().is_some_and(|h| h.1 == 1))) {
        let title = target.sub_fn(title, 0, |_| String::new()).replace(['[', ']'], "");
        let gist = text::strip(title.get(number.match_start(&title).map_or(0, |m| m.end())..).unwrap_or(&title));
        let (n, limit, unit) = if lang == "ja" {
            (text::len(gist), 25, "characters")
        } else {
            (text::split_ws(gist).len(), 10, "words")
        };
        if n > limit {
            add("CHECK", "R11", *no, format!("heading of {n} {unit} (limit {limit}): keep the gist, move the rest into the text"));
        }
    }

    // R12 an enumeration inside a sentence
    let listed = re(&LIST_LINE)?;
    for (no, line) in &lines {
        let s = text::strip(line);
        if s.starts_with('|') || heading.match_start(s).is_some() || listed.match_start(line).is_some() {
            continue;
        }
        for sent in sentences(s, lang)? {
            let n = marked_items(sent)?;
            if n > 2 {
                add("CHECK", "R12", *no, format!("{n} items in one sentence: a lead-in and one bullet each"));
                continue;
            }
            let n = figures_of_a_kind(sent)?;
            if n > 2 {
                add("CHECK", "R12", *no, format!("{n} figures side by side in one sentence: if they are items, a lead-in and one bullet each"));
            }
        }
    }

    items.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.rule.cmp(b.rule)));
    Ok((lang.to_owned(), items))
}

fn read(path: &str) -> Result<String, QErr> {
    Ok(qlib::fs::universal_newlines(&crate::source::read(path)?.0))
}

/// `q write report-lint …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let lang = a.value("lang").unwrap_or("auto");
    let kind = a.value("type").unwrap_or("report");
    let file = a.pos("file").unwrap_or("");
    let t = match read(file) {
        Ok(t) => t,
        Err(e) => {
            out::err_line(&format!("report_lint: cannot read {file}: {}", e.msg));
            return Ok(2);
        }
    };
    let (lang, items) = lint(&t, lang, kind)?;
    let fails = items.iter().filter(|i| i.level == "FAIL").count();
    let checks = items.iter().filter(|i| i.level == "CHECK").count();
    if a.flag("json") {
        let list: Vec<Value> = items
            .iter()
            .map(|i| obj! {"level" => i.level, "rule" => i.rule, "line" => i.line, "message" => i.message.as_str()})
            .collect();
        let v = obj! {"lang" => lang.as_str(), "type" => kind, "fail" => fails, "check" => checks, "items" => Value::Array(list)};
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&format!("report_lint: {fails} FAIL, {checks} CHECK (lang {lang}, type {kind})"));
        for i in &items {
            let at = if i.line == 0 { "file".to_owned() } else { format!("line {}", i.line) };
            out::line(&format!("{} {} {at}: {}", i.level, i.rule, i.message));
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
    fn placeholder_and_numbering() {
        let (_, items) = lint("# T\n\n## 1. Summary\nTODO\n\n## 3. Next\n", "en", "report").unwrap();
        let rules: Vec<&str> = items.iter().map(|x| x.rule).collect();
        assert_eq!(rules, vec!["R01", "R03"]);
        assert_eq!(roman("IV"), 4);
    }
}
