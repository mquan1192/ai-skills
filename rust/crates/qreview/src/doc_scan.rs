//! Port of plugins/q-review/skills/doc/scripts/doc_scan.py @474198fe1526.
//! Scans one document (.md, .txt, .docx, .pptx, .xlsx) for mechanical problems; every line is a hint. New in 4.0.0:
//! `.xlsx`, `--text` (the content with its places, for a reader that cannot open Office files) and the hints DS10 to
//! DS12 (module `checks`). Then DS13 to DS15, the numbers of a document against each other (module `numbers`).

mod checks;
mod numbers;
mod office;
mod sheet;

use crate::design_report::{re, read_report};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::{flags, StaticRe};
use qlib::{args, fs, out, re_static, text};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

const OUTPUT_CAP: usize = 30000;
const SELF: &str = "q review doc-scan";

re_static!(JA_CHARS, "[\u{3040}-\u{30ff}\u{3400}-\u{4dbf}\u{4e00}-\u{9fff}]", 0);
re_static!(VI_MARKS, "[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]", flags::I);
re_static!(HEADING, r"^(#{1,6})\s+(.*?)\s*#*\s*$", 0);
re_static!(LIST_ITEM, r"^\s*(?:[-*+]|\d+[.)])\s+", 0);
re_static!(SPACES, r"\s+", 0);
re_static!(SPACE, r"\s", 0);
re_static!(HEAD_NUMBER, r"^(?:第)?(\d+(?:\.\d+)*)(?:[.)\s、章節]|$)", 0);
re_static!(LIST_NUMBER, r"^(\d+)[.)]\s", 0);
re_static!(LINK, r"!?\[[^\]]*\]\(([^)]*)\)", 0);
re_static!(OUTSIDE, r"^[A-Za-z][A-Za-z0-9+.-]*:|^#|^/", 0);
re_static!(SENTENCE_END, r"(?<=[。！？])|(?<=[.!?])\s+", 0);
re_static!(OPEN_MARKER, r"\b(?:TBD|TODO|FIXME)\b", 0);
re_static!(XXX, r"\bX{3,}\b", 0);
re_static!(SAMPLE, r"lorem\s+ipsum|dolor\s+sit\s+amet", flags::I);
re_static!(PROMPT, r"click\s+to\s+(?:add|edit)|nh[ấa]p\s+(?:v[àa]o\s+)?(?:đ|d)[ểe]\s+th[êe]m|クリックして(?:タイトル|テキスト)|ここに(?:テキスト|タイトル|内容)", flags::I);
re_static!(FIELD, r"\{\{[^}]*\}\}|<<[^>]+>>|\[(?:insert|your|tên|name|ここに)[^\]]*\]", flags::I);
re_static!(BLANK, r"[○△□●]{2,}|\?{3,}", 0);
re_static!(OPEN_ITEM, r"未定|要確認|chưa xác định|đang cập nhật|to be (?:decided|confirmed)", flags::I);
re_static!(NUM_COMMA, r"(?<![\d.,])\d{1,3}(?:,\d{3})+(?:\.\d+)?(?![\d,])", 0);
re_static!(NUM_DOT, r"(?<![\d.,])(?:\d{1,3}(?:\.\d{3}){2,}(?:,\d+)?|\d{1,3}(?:\.\d{3})+,\d+)(?![\d.])", 0);
re_static!(DATE_ISO, r"\b\d{4}-\d{2}-\d{2}\b", 0);
re_static!(DATE_DMY, r"\b\d{1,2}/\d{1,2}/\d{4}\b", 0);
re_static!(DATE_YMD, r"\b\d{4}/\d{1,2}/\d{1,2}\b", 0);
re_static!(DATE_JA, r"\d{4}年\s?\d{1,2}月\s?\d{1,2}日", 0);
re_static!(DATE_VI, r"ngày\s+\d{1,2}\s+tháng\s+\d{1,2}", flags::I);
re_static!(DATE_EN, r"\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\.?\s+\d{1,2},\s+\d{4}\b", 0);

const UNFINISHED: [(&StaticRe, &str); 6] = [
    (&OPEN_MARKER, "open-item marker"),
    (&XXX, "XXX filler"),
    (&SAMPLE, "sample text"),
    (&PROMPT, "template prompt"),
    (&FIELD, "unfilled field"),
    (&BLANK, "blank filler"),
];
const DATE_STYLES: [(&str, &StaticRe); 6] = [
    ("yyyy-mm-dd", &DATE_ISO),
    ("dd/mm/yyyy", &DATE_DMY),
    ("yyyy/mm/dd", &DATE_YMD),
    ("yyyy年m月d日", &DATE_JA),
    ("ngày d tháng m", &DATE_VI),
    ("Month d, yyyy", &DATE_EN),
];
const DEFAULT_TITLES: [&str; 6] =
    ["presentation1", "powerpoint presentation", "document1", "untitled", "bản trình bày powerpoint", "プレゼンテーション1"];
const FILLER_EN: &[&str] = &[
    "it is worth noting", "it should be noted", "it goes without saying", "needless to say", "here is the thing",
    "here's the thing", "in today's", "at the end of the day", "game-changer", "game changer", "plays a vital role",
    "plays a crucial role", "in this section we will", "as we will see", "let me explain", "the reality is",
    "when it comes to", "it turns out", "delve into", "a testament to",
];
const FILLER_VI: &[&str] = &[
    "điều đáng chú ý là", "cần lưu ý rằng", "đóng vai trò quan trọng", "đóng vai trò then chốt", "trong bối cảnh hiện nay",
    "không thể phủ nhận", "như chúng ta đã biết", "không chỉ mà còn", "nói một cách khác", "có thể nói rằng",
];
const FILLER_JA: &[&str] = &[
    "と言えるでしょう", "と言えます", "言うまでもなく", "重要な役割を果たし", "近年、", "ということができ", "と考えられるでしょう",
    "注目すべきは", "特筆すべき",
];

/// One heading, paragraph or cell, whatever the file format.
#[derive(Default)]
struct Item {
    heading: bool,
    level: i64,
    text: String,
    loc: String,
    table: bool,
    /// For `--text` only: the formula of a cell, "strikethrough", "hidden sheet".
    mark: String,
}

/// The rows of one table, for DS11.
type Grid = Vec<Row>;

struct Row {
    loc: String,
    cells: Vec<String>,
}

/// What an Office holds besides its text.
#[derive(Default)]
struct Extra {
    /// A Markdown / text file (links are checked).
    text: bool,
    /// Slides or sheets: the headings are page titles, not the outline of one text.
    deck: bool,
    tables: Vec<Grid>,
    hidden_sheets: usize,
    comments: usize,
    inserted: usize,
    deleted: usize,
    hidden_runs: usize,
    hidden_slides: usize,
    title: String,
    /// `(name, value)` of author, last modified by, company.
    meta: Vec<(&'static str, String)>,
}

fn read_text_document(path: &str) -> Result<(Vec<Item>, Extra), String> {
    let japanese = || qlib::enc::decode_any(&std::fs::read(path).ok()?).map(|(s, _)| s);
    let body = read_report(path)
        .or_else(|why| japanese().ok_or(why))
        .map_err(|why| format!("{path}: cannot read as UTF-8 text ({why})"))?;
    let lines = text::splitlines(&body, false);
    let mut start = 0;
    if lines.first().is_some_and(|l| text::strip(l) == "---")
        && let Some(end) = lines.iter().skip(1).position(|l| text::strip(l) == "---")
    {
        start = end + 2;
    }
    let heading_re = re(&HEADING).map_err(|e| e.msg)?;
    let list_re = re(&LIST_ITEM).map_err(|e| e.msg)?;
    let mut items: Vec<Item> = Vec::new();
    let mut block: Vec<(usize, &str)> = Vec::new();
    let mut fence = false;
    let flush = |block: &mut Vec<(usize, &str)>, items: &mut Vec<Item>| {
        if let Some(&(first, _)) = block.first() {
            let joined = block.iter().map(|b| b.1).collect::<Vec<_>>().join(" ");
            items.push(Item { heading: false, level: 0, text: joined, loc: format!("L{first}"), table: false, ..Item::default() });
            block.clear();
        }
    };
    for (number, raw) in lines.iter().enumerate().skip(start).map(|(i, l)| (i + 1, *l)) {
        let line = text::rstrip(raw);
        if text::lstrip(line).starts_with("```") || text::lstrip(line).starts_with("~~~") {
            flush(&mut block, &mut items);
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if let Some(m) = heading_re.match_start(line) {
            flush(&mut block, &mut items);
            let level = m.group_str(1).len() as i64;
            items.push(Item { heading: true, level, text: m.group_str(2).to_owned(), loc: format!("L{number}"), table: false, ..Item::default() });
        } else if text::strip(line).is_empty() {
            flush(&mut block, &mut items);
        } else if text::lstrip(line).starts_with('|') {
            flush(&mut block, &mut items);
            items.push(Item { heading: false, level: 0, text: text::strip(line).to_owned(), loc: format!("L{number}"), table: true, ..Item::default() });
        } else if list_re.match_start(line).is_some() {
            flush(&mut block, &mut items);
            block.push((number, text::strip(line)));
            flush(&mut block, &mut items);
        } else {
            block.push((number, text::strip(line)));
        }
    }
    flush(&mut block, &mut items);
    let tables = checks::markdown_tables(&items);
    Ok((items, Extra { text: true, tables, ..Extra::default() }))
}

fn load(path: &str) -> Result<(Vec<Item>, Extra), String> {
    let ext = Path::new(path).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    match ext.as_str() {
        ".md" | ".markdown" | ".txt" | "" => read_text_document(path),
        ".docx" => office::docx(path),
        ".pptx" => office::pptx(path),
        ".xlsx" | ".xlsm" => sheet::xlsx(path),
        _ => Err(format!("{path}: unsupported file type {ext} (use .md, .txt, .docx, .pptx or .xlsx)")),
    }
}

fn guess_lang(items: &[Item]) -> Result<&'static str, QErr> {
    let joined = items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>().join(" ");
    let body = text::slice(&joined, 0, Some(20000));
    let total = text::len(body).max(1) as f64;
    Ok(if re(&JA_CHARS)?.find_iter(body).len() as f64 > 0.15 * total {
        "ja"
    } else if re(&VI_MARKS)?.find_iter(body).len() as f64 > 0.02 * total {
        "vi"
    } else {
        "en"
    })
}

fn clip(s: &str, size: usize) -> Result<String, QErr> {
    let s = re(&SPACES)?.sub(" ", s, 0)?;
    let s = text::strip(&s);
    Ok(if text::len(s) <= size { s.to_owned() } else { format!("{}…", text::slice(s, 0, Some(size as isize - 1))) })
}

struct Hint {
    code: &'static str,
    loc: String,
    message: String,
}

#[derive(Default)]
struct Hints(Vec<Hint>);

impl Hints {
    fn add(&mut self, code: &'static str, loc: &str, message: String) {
        self.0.push(Hint { code, loc: loc.to_owned(), message });
    }
}

struct Limits {
    sentence: f64,
    paragraph: f64,
}

fn headings_and_numbers(items: &[Item], extra: &Extra, paras: &[&Item], hints: &mut Hints) -> Result<(), QErr> {
    let headings: Vec<&Item> = items.iter().filter(|i| i.heading).collect();
    let mut last = 0;
    for h in &headings {
        if last != 0 && h.level > last + 1 {
            hints.add("DS02", &h.loc, format!("heading level skipped (level {} after {last}): {}", h.level, clip(&h.text, 70)?));
        }
        last = h.level;
    }
    if !extra.deck {
        let tops: Vec<&&Item> = headings.iter().filter(|h| h.level == 1).collect();
        if let Some(second) = tops.get(1) {
            let n = tops.len();
            hints.add("DS02", &second.loc, format!("{n} top-level headings; a document has one title: {}", clip(&second.text, 70)?));
        }
        for (pos, h) in items.iter().enumerate() {
            if h.heading && !h.text.is_empty() && items.get(pos + 1).is_none_or(|next| next.heading && next.level <= h.level) {
                hints.add("DS02", &h.loc, format!("empty section: {}", clip(&h.text, 70)?));
            }
        }
    }
    let mut seen: HashMap<(i64, String), &str> = HashMap::new();
    for h in &headings {
        let key = (h.level, text::casefold(&re(&SPACES)?.sub(" ", &h.text, 0)?));
        if let Some(at) = seen.get(&key) {
            if !key.1.is_empty() && !extra.deck {
                hints.add("DS02", &h.loc, format!("same heading as {at}: {}", clip(&h.text, 70)?));
            }
            continue;
        }
        seen.insert(key, &h.loc);
    }
    if let Some(first) = paras.first()
        && headings.is_empty()
        && paras.len() > 60
        && !extra.deck
    {
        hints.add("DS02", &first.loc, format!("{} paragraphs and no heading", paras.len()));
    }
    // DS03 numbering of headings and list items
    let mut counters: BTreeMap<usize, i64> = BTreeMap::new();
    for h in &headings {
        let Some(m) = re(&HEAD_NUMBER)?.match_start(&h.text) else { continue };
        let number = m.group_str(1);
        let parts: Vec<i64> = number.split('.').map(|p| text::py_int(p).unwrap_or(i64::MAX)).collect();
        let depth = parts.len();
        counters.retain(|d, _| *d <= depth);
        let Some(&end) = parts.last() else { continue };
        match counters.get(&depth) {
            Some(&prev) if end != prev.saturating_add(1) => {
                hints.add("DS03", &h.loc, format!("heading number {number} after {prev} at the same level: {}", clip(&h.text, 70)?));
            }
            None if end != 0 && end != 1 && depth == 1 => {
                hints.add("DS03", &h.loc, format!("first numbered heading is {number}, not 1: {}", clip(&h.text, 70)?));
            }
            _ => {}
        }
        counters.insert(depth, end);
    }
    let mut run: Option<i64> = None;
    for item in items {
        let numbered = if !item.heading && !item.table && item.loc.starts_with('L') {
            re(&LIST_NUMBER)?.match_start(&item.text)
        } else {
            None
        };
        let Some(m) = numbered else {
            if item.heading || item.table || item.text.is_empty() {
                run = None;
            }
            continue;
        };
        let number = text::py_int(m.group_str(1)).unwrap_or(i64::MAX);
        if let Some(before) = run
            && number != before.saturating_add(1)
            && number != 1
        {
            hints.add("DS03", &item.loc, format!("list item {number} after {before}"));
        }
        run = Some(number);
    }
    Ok(())
}

fn links_and_formats(items: &[Item], extra: &Extra, base: &Path, hints: &mut Hints) -> Result<(), QErr> {
    if extra.text {
        for item in items.iter().filter(|i| i.loc.starts_with('L')) {
            for m in re(&LINK)?.find_iter(&item.text) {
                let inner = text::strip(m.group_str(1));
                let target = inner.split(' ').next().unwrap_or_default().trim_matches(['<', '>']);
                if target.is_empty() {
                    hints.add("DS04", &item.loc, format!("link with an empty target: {}", clip(m.as_str(), 70)?));
                } else if re(&OUTSIDE)?.match_start(target).is_none() {
                    let file = target.split('#').next().unwrap_or_default();
                    // `join(base, "")` is "base/": a folder, so it exists
                    if !file.is_empty() && !base.join(file).exists() {
                        hints.add("DS04", &item.loc, format!("local target not found: {}", clip(target, 70)?));
                    }
                }
            }
        }
    }
    // a date cell is written by this program in one style, whatever the sheet shows
    let written = items.iter().filter(|i| !i.mark.starts_with(sheet::DATE_CELL));
    let all = written.map(|i| i.text.as_str()).collect::<Vec<_>>().join("\n");
    let (comma, dot) = (re(&NUM_COMMA)?.findall(&all), re(&NUM_DOT)?.findall(&all));
    if let (Some(c), Some(d)) = (comma.first(), dot.first()) {
        let message = format!("two number styles: {} like {c} and {} like {d}", comma.len(), dot.len());
        hints.add("DS05", "document", message);
    }
    let mut styles = Vec::new();
    for (name, pattern) in DATE_STYLES {
        let found = re(pattern)?.findall(&all);
        if let Some(first) = found.first() {
            styles.push(format!("{name} ({}, e.g. {first})", found.len()));
        }
    }
    if styles.len() > 1 {
        hints.add("DS05", "document", format!("dates in {} styles: {}", styles.len(), styles.join("; ")));
    }
    Ok(())
}

fn lengths(paras: &[&Item], ja: bool, limits: &Limits, hints: &mut Hints) -> Result<(), QErr> {
    let unit = if ja { "characters" } else { "words" };
    let size = |s: &str| -> Result<usize, QErr> {
        Ok(if ja { text::len(&re(&SPACE)?.sub("", s, 0)?) } else { text::split_ws(s).len() })
    };
    let paragraph = limits.paragraph * if ja { 300.0 / 180.0 } else { 1.0 };
    let sentence = limits.sentence * if ja { 100.0 / 60.0 } else { 1.0 };
    for item in paras.iter().filter(|i| !i.table) {
        let n = size(&item.text)?;
        if n as f64 > paragraph {
            hints.add("DS06", &item.loc, format!("paragraph of {n} {unit}: {}", clip(&item.text, 50)?));
        }
        for part in re(&SENTENCE_END)?.split(&item.text, 0) {
            let n = size(part)?;
            if n as f64 > sentence {
                hints.add("DS06", &item.loc, format!("sentence of {n} {unit}: {}", clip(part, 50)?));
            }
        }
    }
    Ok(())
}

/// The hints, and what was too large to compare.
fn scan(items: &[Item], extra: &Extra, lang: &str, limits: &Limits, base: &Path) -> Result<(Vec<Hint>, Vec<String>), QErr> {
    let mut hints = Hints::default();
    let paras: Vec<&Item> = items.iter().filter(|i| !i.heading).collect();
    // DS01 unfinished text
    for item in items {
        for (pattern, what) in UNFINISHED.iter().copied().chain([(&OPEN_ITEM, "open item")]) {
            if re(pattern)?.is_match(&item.text) {
                hints.add("DS01", &item.loc, format!("{what}: {}", clip(&item.text, 70)?));
                break;
            }
        }
    }
    headings_and_numbers(items, extra, &paras, &mut hints)?;
    links_and_formats(items, extra, base, &mut hints)?;
    lengths(&paras, lang == "ja", limits, &mut hints)?;
    // DS07 filler
    let folded = |s: &str| text::casefold(&text::nfkc(s));
    let lowered: Vec<(&Item, String)> = items.iter().map(|i| (i, folded(&i.text))).collect();
    let phrases = match lang {
        "vi" => FILLER_VI,
        "ja" => FILLER_JA,
        _ => FILLER_EN,
    };
    for phrase in phrases {
        let key = folded(phrase);
        let mut hits = lowered.iter().filter(|(_, t)| t.contains(&key));
        if let Some((first, _)) = hits.next() {
            let n = 1 + hits.count();
            let plural = if n == 1 { "" } else { "s" };
            hints.add("DS07", &first.loc, format!("filler \"{phrase}\" ({n} time{plural})"));
        }
    }
    // DS08 duplicate paragraphs
    let mut first: HashMap<String, &str> = HashMap::new();
    for item in &paras {
        let key = text::casefold(&re(&SPACES)?.sub(" ", &text::nfkc(&item.text), 0)?);
        if text::len(&key) < 40 || item.table {
            continue;
        }
        match first.get(&key) {
            Some(at) => hints.add("DS08", &item.loc, format!("same paragraph as {at}: {}", clip(&item.text, 50)?)),
            None => {
                first.insert(key, &item.loc);
            }
        }
    }
    // DS09 Office leftovers
    if extra.comments > 0 {
        hints.add("DS09", "file", format!("{} comment(s) in the file", extra.comments));
    }
    if extra.inserted > 0 || extra.deleted > 0 {
        let message = format!("tracked changes: {} insertion(s), {} deletion(s)", extra.inserted, extra.deleted);
        hints.add("DS09", "file", message);
    }
    if extra.hidden_runs > 0 {
        hints.add("DS09", "file", format!("{} run(s) of hidden text", extra.hidden_runs));
    }
    if extra.hidden_slides > 0 {
        hints.add("DS09", "file", format!("{} hidden slide(s)", extra.hidden_slides));
    }
    if extra.hidden_sheets > 0 {
        hints.add("DS09", "file", format!("{} hidden sheet(s)", extra.hidden_sheets));
    }
    for (key, value) in extra.meta.iter().filter(|m| !m.1.is_empty()) {
        hints.add("DS09", "docProps", format!("{key} is set ({}): check before the file goes out", clip(value, 40)?));
    }
    if DEFAULT_TITLES.contains(&text::casefold(&extra.title).as_str()) {
        hints.add("DS09", "docProps", format!("file title is the default: {}", extra.title));
    }
    checks::dates(items, &mut hints)?;
    checks::totals(&extra.tables, &mut hints)?;
    checks::characters(items, &mut hints);
    let skipped = numbers::check(items, &extra.tables, lang, &mut hints)?;
    Ok((hints.0, skipped))
}

/// `[para 12] text {mark}`; a heading starts with `#`.
fn text_line(item: &Item) -> String {
    let head = if item.heading { "# " } else { "" };
    let body = text::splitlines(&item.text, false).join(" / ");
    let mark = if item.mark.is_empty() { String::new() } else { format!(" {{{}}}", item.mark) };
    format!("[{}] {head}{body}{mark}", item.loc)
}

/// `--text`: every item with its place; the rest goes to the `--full` file.
fn print_text(items: &[Item], name: &str, full: Option<&str>, limit: i64, rest: &str) -> Result<i32, QErr> {
    let lines: Vec<String> = items.iter().map(text_line).collect();
    if let Some(path) = full {
        fs::write_text_native(Path::new(path), &(lines.join("\n") + "\n"))?;
    }
    out::line(&format!("doc_scan: {name}: {} item(s) of text", lines.len()));
    let take = usize::try_from(limit).ok().filter(|n| *n > 0).unwrap_or(usize::MAX);
    let (mut size, mut shown) = (200, 0);
    for line in lines.iter().take(take) {
        let n = text::len(line);
        if size + n + 200 > OUTPUT_CAP {
            break;
        }
        out::line(line);
        size += n + 1;
        shown += 1;
    }
    if shown < lines.len() {
        out::line(&format!("... {} more line(s). All of them: {rest}", lines.len() - shown));
    }
    Ok(0)
}

const SPEC: args::Spec = args::Spec::new(
    SELF,
    &[
        args::Opt::value("lang").choices(&["vi", "ja", "en"]),
        args::Opt::value("max-sentence").int(),
        args::Opt::value("max-paragraph").int(),
        args::Opt::value("limit").int(),
        args::Opt::value("full"),
        args::Opt::flag("json"),
        args::Opt::flag("text").help("print the text with its places instead of the hints"),
    ],
    &[args::Pos::one("document")],
);

/// `q review doc-scan …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let document = a.pos("document").unwrap_or_default();
    let full_path = a.value("full").filter(|p| !p.is_empty());
    if let Some(path) = full_path.filter(|p| Path::new(p).exists()) {
        out::line(&format!("doc_scan: --full {path} already exists; nothing was written. Fix: give a new file name"));
        return Ok(2);
    }
    let (items, extra) = match load(document) {
        Ok(found) => found,
        Err(why) => {
            out::line(&format!("doc_scan: cannot read - {why}"));
            return Ok(2);
        }
    };
    let name = document.rsplit(|c| c == '/' || (cfg!(windows) && c == '\\')).next().unwrap_or_default();
    if a.flag("text") {
        if a.flag("json") {
            return Err(QErr::usage(format!("{SELF}: --text prints lines, not --json")));
        }
        let rest = full_path.map_or_else(|| format!("{SELF} \"{document}\" --text --full doc_text.txt"), str::to_owned);
        return print_text(&items, name, full_path, a.int("limit").unwrap_or(0), &rest);
    }
    let lang = match a.value("lang") {
        Some(lang) => lang,
        None => guess_lang(&items)?,
    };
    let limits = Limits {
        sentence: a.int("max-sentence").unwrap_or(60) as f64,
        paragraph: a.int("max-paragraph").unwrap_or(180) as f64,
    };
    let base = fs::abspath(Path::new(document));
    let (hints, skipped) = scan(&items, &extra, lang, &limits, base.parent().unwrap_or(&base))?;
    let headings = items.iter().filter(|i| i.heading).count();
    let paragraphs = items.len() - headings;
    let list: Vec<Value> = hints
        .iter()
        .map(|h| qlib::obj! {"code" => h.code, "where" => h.loc.clone(), "message" => h.message.clone()})
        .collect();
    let mut data = qlib::obj! {
        "summary" => qlib::obj! {"file" => name, "lang" => lang, "headings" => headings, "paragraphs" => paragraphs, "hints" => hints.len()},
        "hints" => list.clone(),
    };
    if let Some(map) = data.as_object_mut().filter(|_| !skipped.is_empty()) {
        map.insert("not_compared".into(), Value::from(skipped.clone()));
    }
    let pretty = pyjson::Opts::utf8().indent(1);
    if let Some(path) = full_path {
        fs::write_text_native(Path::new(path), &pyjson::dumps(&data, pretty))?;
    }
    let rest = full_path.map_or_else(|| format!("{SELF} \"{document}\" --full doc_scan.json"), str::to_owned);
    if a.flag("json") {
        let mut kept = list.len();
        let mut truncated = false;
        loop {
            if let Some(map) = data.as_object_mut() {
                map.insert("hints".into(), Value::from(list.get(..kept).unwrap_or_default().to_vec()));
                map.insert("truncated".into(), Value::from(truncated));
                map.insert("next".into(), if truncated { Value::from(rest.clone()) } else { Value::Null });
            }
            let s = pyjson::dumps(&data, pretty);
            if text::len(&s) <= OUTPUT_CAP || kept == 0 {
                out::line(&s);
                return Ok(0);
            }
            kept /= 2;
            truncated = true;
        }
    }
    out::line(&format!("doc_scan: {name}: {} hint(s) (language {lang}, {headings} heading(s), {paragraphs} paragraph(s))", hints.len()));
    for what in &skipped {
        out::line(&format!("doc_scan: not compared: {what}"));
    }
    let limit = a.int("limit").unwrap_or(40);
    let take = if limit <= 0 { hints.len() } else { usize::try_from(limit).unwrap_or(usize::MAX) };
    let (mut size, mut shown) = (200, 0);
    for h in hints.iter().take(take) {
        let line = format!("HINT {} {}: {}", h.code, h.loc, h.message);
        let n = text::len(&line);
        if size + n + 200 > OUTPUT_CAP {
            break;
        }
        out::line(&line);
        size += n + 1;
        shown += 1;
    }
    if shown < hints.len() {
        out::line(&format!("... {} more line(s). All of them: {rest}", hints.len() - shown));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_lines() {
        let item = Item { heading: true, text: "a\nb".into(), loc: "Plan!B2".into(), mark: "=A1".into(), ..Item::default() };
        assert_eq!(text_line(&item), "[Plan!B2] # a / b {=A1}");
    }

    #[test]
    fn sentences_split_as_python_does() {
        let parts = re(&SENTENCE_END).map(|r| r.split("A b. C d! 日本。次", 0)).unwrap_or_default();
        assert_eq!(parts, ["A b.", "C d!", "日本。", "次"]);
    }

    #[test]
    fn patterns_compile() {
        let all = [
            &JA_CHARS, &VI_MARKS, &HEADING, &LIST_ITEM, &SPACES, &SPACE, &HEAD_NUMBER, &LIST_NUMBER, &LINK, &OUTSIDE,
            &SENTENCE_END, &OPEN_MARKER, &XXX, &SAMPLE, &PROMPT, &FIELD, &BLANK, &OPEN_ITEM, &NUM_COMMA, &NUM_DOT,
            &DATE_ISO, &DATE_DMY, &DATE_YMD, &DATE_JA, &DATE_VI, &DATE_EN,
        ];
        assert!(qlib::re::force_all(&all).is_empty());
    }
}
