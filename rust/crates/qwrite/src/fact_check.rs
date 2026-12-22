//! Port of plugins/q-write/skills/edit/scripts/fact_check.py (RS-11).
//!
//! Compare the numbers, dates, times and IDs of a source text with its edited or translated version. Read only:
//! writes a file only with `--full`. Exit code: 0 = no error; 1 = error (or hint with --strict); 2 = unusable input.

use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Match, Re, StaticRe};
use qlib::{num, obj, out, re_static, text};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::ErrorKind;
use std::path::Path;

const OUTPUT_CAP: usize = 30000;
const BINARY: &[&str] = &["docx", "xlsx", "pptx", "pdf", "doc", "xls", "ppt", "zip"];

struct Msg {
    summary: &'static str,
    missing: &'static str,
    added: &'static str,
    hint_missing: &'static str,
    hint_added: &'static str,
    why_small: &'static str,
    why_summary: &'static str,
    why_rounded: &'static str,
    more_lines: &'static str,
    rest: &'static str,
    err_read: &'static str,
    err_binary: &'static str,
    err_exists: &'static str,
    err_regex: &'static str,
    full_written: &'static str,
}

static EN: Msg = Msg {
    summary: "fact_check: {result}; {missing} missing, {added} added, {hints} hint(s); facts: source {src}, output {out}; languages {sl} -> {ol}; mode {mode}",
    missing: "MISSING {kind} \"{text}\" (source line {line}{more}): not in the output. Fix: copy it from the source, or tell the approver it was changed on purpose",
    added: "ADDED {kind} \"{text}\" (output line {line}{more}): not in the source. Fix: remove it, or name its source",
    hint_missing: "hint MISSING {kind} \"{text}\" (source line {line}{more}): {why}",
    hint_added: "hint ADDED {kind} \"{text}\" (output line {line}{more}): {why}",
    why_small: "small number, may be written as a word or a list number; check by eye",
    why_summary: "mode summary: a summary may drop it; check that it is not important",
    why_rounded: "near source number {near} (rounded or unit changed?); check that the value is right",
    more_lines: ", {n} times",
    rest: "... {n} more line(s). All of them: {cmd}",
    err_read: "fact_check: cannot read {path}: {why}. Fix: give a UTF-8 text file (.md, .txt, .csv)",
    err_binary: "fact_check: {path} is a {ext} file, not text. Fix: save it as text first; for a translated .pptx use pptx_check.py",
    err_exists: "fact_check: --full {path} already exists; nothing was written. Fix: give a new file name",
    err_regex: "fact_check: --ignore {pattern} is not a valid regular expression: {why}",
    full_written: "full report: {path}",
};

static VI: Msg = Msg {
    summary: "fact_check: {result}; thiếu {missing}, thêm {added}, gợi ý {hints}; dữ kiện: nguồn {src}, bản ra {out}; ngôn ngữ {sl} -> {ol}; chế độ {mode}",
    missing: "THIẾU {kind} \"{text}\" (nguồn dòng {line}{more}): bản ra không có. Sửa: chép đúng từ nguồn, hoặc ghi cho người duyệt là cố ý đổi",
    added: "THÊM {kind} \"{text}\" (bản ra dòng {line}{more}): nguồn không có. Sửa: bỏ đi, hoặc ghi rõ nguồn",
    hint_missing: "gợi ý THIẾU {kind} \"{text}\" (nguồn dòng {line}{more}): {why}",
    hint_added: "gợi ý THÊM {kind} \"{text}\" (bản ra dòng {line}{more}): {why}",
    why_small: "số nhỏ, có thể viết bằng chữ hoặc là số thứ tự; xem bằng mắt",
    why_summary: "chế độ summary: bản tóm tắt được bỏ; kiểm xem có quan trọng không",
    why_rounded: "gần số nguồn {near} (làm tròn hay đổi đơn vị?); kiểm lại giá trị",
    more_lines: ", {n} lần",
    rest: "... còn {n} dòng. Xem hết: {cmd}",
    err_read: "fact_check: không đọc được {path}: {why}. Sửa: dùng file văn bản UTF-8 (.md, .txt, .csv)",
    err_binary: "fact_check: {path} là file {ext}, không phải văn bản. Sửa: lưu thành văn bản trước; bản dịch .pptx thì dùng pptx_check.py",
    err_exists: "fact_check: --full {path} đã có; chưa ghi gì. Sửa: đặt tên file mới",
    err_regex: "fact_check: --ignore {pattern} không phải biểu thức chính quy hợp lệ: {why}",
    full_written: "báo cáo đầy đủ: {path}",
};

const SCALE_VI: &[(&str, f64)] = &[("nghìn", 1e3), ("ngàn", 1e3), ("triệu", 1e6), ("tỷ", 1e9), ("tỉ", 1e9)];
const SCALE_EN: &[(&str, f64)] = &[("thousand", 1e3), ("million", 1e6), ("billion", 1e9)];
const SCALE_JA: &[(&str, f64)] = &[("千万", 1e7), ("百万", 1e6), ("千", 1e3), ("万", 1e4), ("億", 1e8)];
re_static!(SCALE_RX_VI, r"\s*(nghìn|ngàn|triệu|tỷ|tỉ)(?![A-Za-zÀ-ỹĐđ])");
re_static!(SCALE_RX_EN, r"\s*(thousand|million|billion)(?![A-Za-z])", I);
re_static!(SCALE_RX_JA, r"(千万|百万|千|万|億)");

// Left edge B = (?<![0-9A-Za-z]), right edge E = (?![0-9A-Za-z]).
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
macro_rules! mon {
    () => {
        r"(Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)\.?"
    };
}
re_static!(D_YMD, r"(?<![0-9A-Za-z])(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})(?![0-9A-Za-z])");
re_static!(D_JA_MD, r"(?:(\d{4})\s*年\s*)?(\d{1,2})\s*月\s*(\d{1,2})\s*日");
re_static!(D_JA_YM, r"(?<![0-9A-Za-z])(\d{4})\s*年\s*(\d{1,2})\s*月(?!\s*\d)");
re_static!(D_VI_WORDS, r"ngày\s+(\d{1,2})\s+tháng\s+(\d{1,2})(?:\s+năm\s+(\d{4}))?(?![0-9A-Za-z])", I);
re_static!(D_VI_YM, r"tháng\s+(\d{1,2})\s*(?:/|năm)\s*(\d{4})(?![0-9A-Za-z])", I);
re_static!(
    D_EN_DM,
    concat!(
        r"(?<![0-9A-Za-z])(\d{1,2})(?:st|nd|rd|th)?\s+(?:of\s+)?",
        mon!(),
        r"(?:,?\s+(\d{4}))?(?![0-9A-Za-z])"
    ),
    I
);
re_static!(
    D_EN_MD,
    concat!(
        r"(?<![0-9A-Za-z])",
        mon!(),
        r"\s+(\d{1,2})(?:st|nd|rd|th)?(?:,?\s+(\d{4}))?(?![0-9A-Za-z])"
    ),
    I
);
re_static!(D_EN_MY, concat!(r"(?<![0-9A-Za-z])", mon!(), r"\s+(\d{4})(?![0-9A-Za-z])"), I);
re_static!(D_XY_Y, r"(?<![0-9A-Za-z])(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})(?![0-9A-Za-z])");
re_static!(D_XY, r"(?<![0-9A-Za-z])(\d{1,2})/(\d{1,2})(?![/\d])(?![0-9A-Za-z])");

#[derive(Clone, Copy)]
enum DateKind {
    Ymd,
    JaMd,
    JaYm,
    ViWords,
    ViYm,
    EnDm,
    EnMd,
    EnMy,
    XyY,
    Xy,
}
static DATES: [(&StaticRe, DateKind); 10] = [
    (&D_YMD, DateKind::Ymd),
    (&D_JA_MD, DateKind::JaMd),
    (&D_JA_YM, DateKind::JaYm),
    (&D_VI_WORDS, DateKind::ViWords),
    (&D_VI_YM, DateKind::ViYm),
    (&D_EN_DM, DateKind::EnDm),
    (&D_EN_MD, DateKind::EnMd),
    (&D_EN_MY, DateKind::EnMy),
    (&D_XY_Y, DateKind::XyY),
    (&D_XY, DateKind::Xy),
];

re_static!(T_COLON, r"(?<![0-9A-Za-z])(\d{1,2}):(\d{2})(?::(\d{2}))?(?![0-9A-Za-z])");
re_static!(T_H, r"(?<![0-9A-Za-z])(\d{1,2})h(\d{2})(?![0-9A-Za-z])");
re_static!(T_JA, r"(\d{1,2})時(?!間)(?:(\d{1,2})分)?");
re_static!(ID_LETTER, r"(?<![0-9A-Za-z])[A-Za-z][A-Za-z0-9]*(?:[-_.][A-Za-z0-9]+)*(?![0-9A-Za-z])");
re_static!(ID_HASH, r"(?<![0-9A-Za-z])\d+[A-Za-z]+\d[A-Za-z0-9]*(?![0-9A-Za-z])");
re_static!(NUMBER, r"(?<![0-9])\d+(?:[.,]\d+)*");
re_static!(JA_CHAR, r"[぀-ヿ一-鿿]");
re_static!(
    VI_CHAR,
    r"[ăâđêôơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹĂÂĐÊÔƠƯ]"
);
re_static!(LETTER, r"[^\W\d_]");
re_static!(
    FILE_RX,
    r"(?<![\w./\\-])(?:[\w.-]+[/\\])*[\w][\w.-]*\.(?:md|txt|csv|tsv|json|jsonl|yaml|yml|xml|html|htm|css|js|ts|py|ps1|psm1|sh|bat|cmd|ini|cfg|toml|sql|log|docx|doc|xlsx|xls|xlsm|pptx|ppt|pdf|zip|png|jpg|jpeg|gif|svg|drawio|c|cpp|h|hpp|cs|java|go|rs)(?![\w])",
    I
);
re_static!(
    QUOTE_RX,
    r#""([^"\n]{8,}?)"|“([^”\n]{8,}?)”|「([^」\n]{8,}?)」|『([^』\n]{8,}?)』|`([^`\n]{2,}?)`"#
);
re_static!(SPACES, r"\s+");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &SCALE_RX_VI, &SCALE_RX_EN, &SCALE_RX_JA, &D_YMD, &D_JA_MD, &D_JA_YM, &D_VI_WORDS, &D_VI_YM, &D_EN_DM,
        &D_EN_MD, &D_EN_MY, &D_XY_Y, &D_XY, &T_COLON, &T_H, &T_JA, &ID_LETTER, &ID_HASH, &NUMBER, &JA_CHAR,
        &VI_CHAR, &LETTER, &FILE_RX, &QUOTE_RX, &SPACES,
    ]
}

const SPEC: Spec = Spec::new(
    "fact_check.py",
    &[
        Opt::value("from").choices(&["auto", "vi", "ja", "en"]).help("language of the source (default: detected)"),
        Opt::value("to").choices(&["auto", "vi", "ja", "en"]).help("language of the output (default: detected)"),
        Opt::value("mode").choices(&["keep", "summary"]).help("keep: every fact must stay; summary: facts may be dropped, none added"),
        Opt::flag("strict").help("hints fail too"),
        Opt::append("ignore").help("skip facts whose text matches (repeatable)"),
        Opt::value("limit").int().help("item lines printed (default 30; 0 = all, still capped)"),
        Opt::flag("json").help("machine-readable output"),
        Opt::value("full").help("also write the complete report as JSON to a new FILE"),
        Opt::value("ui").choices(&["en", "vi"]).help("message language (default en)"),
    ],
    &[Pos::one("source"), Pos::one("output")],
);

fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// `template.format(**vars)`: one pass, so a value that holds `{name}` stays as written.
fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((name, tail)) = after.split_once('}') else { break };
        out.push_str(vars.iter().find(|(k, _)| *k == name).map_or("", |(_, v)| v));
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[derive(Clone)]
struct Fact {
    kind: &'static str,
    text: String,
    keys: Vec<String>,
    line: usize,
    small: bool,
}

struct Item {
    fact: Fact,
    added: bool,
    error: bool,
    why: Option<&'static str>,
    near: String,
    count: usize,
}

/// One match on a line: character offsets (the line is masked and re-read, so byte offsets would drift).
struct Span {
    start: usize,
    end: usize,
    kind: &'static str,
    keys: BTreeSet<String>,
}

fn ok_md(m: i64, d: i64) -> bool {
    (1..=12).contains(&m) && (1..=31).contains(&d)
}

fn date_key(y: Option<i64>, m: i64, d: i64) -> String {
    match y {
        Some(y) if y != 0 => format!("date:{y:04}-{m:02}-{d:02}"),
        _ => format!("date:--{m:02}-{d:02}"),
    }
}

fn month(name: &str) -> i64 {
    let head = text::slice(name, 0, Some(3)).to_lowercase();
    MONTHS.iter().zip(1..).find(|(m, _)| **m == head).map_or(0, |(_, n)| n)
}

/// Keys for one date match; empty when the numbers are not a date.
fn read_date(kind: DateKind, m: &Match<'_>, lang: &str) -> BTreeSet<String> {
    let opt = |i: usize| m.group(i).and_then(text::py_int);
    let n = |i: usize| opt(i).unwrap_or(0);
    let full = |y: Option<i64>, mo: i64, d: i64| ok_md(mo, d).then(|| date_key(y, mo, d));
    let year_month = |y: i64, mo: i64| (1..=12).contains(&mo).then(|| format!("date:{y:04}-{mo:02}"));
    let one = match kind {
        DateKind::Ymd | DateKind::JaMd => full(opt(1), n(2), n(3)),
        DateKind::JaYm => year_month(n(1), n(2)),
        DateKind::ViYm => year_month(n(2), n(1)),
        DateKind::ViWords => full(opt(3), n(2), n(1)),
        DateKind::EnDm => full(opt(3), month(m.group_str(2)), n(1)),
        DateKind::EnMd => full(opt(3), month(m.group_str(1)), n(2)),
        DateKind::EnMy => year_month(n(2), month(m.group_str(1))),
        DateKind::XyY | DateKind::Xy => {
            let (a, b) = (n(1), n(2));
            let y = if matches!(kind, DateKind::XyY) { opt(3) } else { None };
            // day first (vi; also en / ja when it is the only reading), then month first (en, ja)
            let month_first = if lang == "vi" { None } else { full(y, a, b) };
            return full(y, b, a).into_iter().chain(month_first).collect();
        }
    };
    one.into_iter().collect()
}

enum Num {
    Values(Vec<f64>),
    Id,
}

/// A digit token as number(s), or an ID (a version such as 2.2.0: as written).
fn parse_number(tok: &str, lang: &str) -> Num {
    let (thousands, decimal) = if lang == "vi" { ('.', ',') } else { (',', '.') };
    let f = |s: &str| text::py_float(s).unwrap_or(0.0);
    let seps: Vec<char> = tok.chars().filter(|c| matches!(c, '.' | ',')).collect();
    let groups: Vec<&str> = tok.split(['.', ',']).collect();
    let threes = |g: &[&str]| g.iter().skip(1).all(|x| text::len(x) == 3);
    let Some(&first) = seps.first() else {
        return Num::Values(vec![f(tok)]);
    };
    if let (1, [head, tail]) = (seps.len(), groups.as_slice()) {
        if first == thousands && text::len(tail) == 3 {
            return Num::Values(vec![f(&format!("{head}{tail}"))]);
        }
        if first == decimal || lang == "vi" {
            return Num::Values(vec![f(&format!("{head}.{tail}"))]);
        }
        return Num::Values(vec![f(head), f(tail)]);
    }
    if seps.iter().all(|c| *c == first) {
        if first == thousands && threes(&groups) {
            return Num::Values(vec![f(&groups.concat())]);
        }
        if first == ',' {
            return Num::Values(groups.iter().map(|x| f(x)).collect());
        }
        return Num::Id;
    }
    // both separators: 1.234,5 (vi) or 1,234.5 (en / ja)
    if tok.matches(decimal).count() == 1
        && tok.rfind(decimal) > tok.rfind(thousands)
        && let Some((whole, frac)) = tok.rsplit_once(decimal)
        && threes(&whole.split(thousands).collect::<Vec<_>>())
    {
        return Num::Values(vec![f(&format!("{}.{frac}", whole.replace(thousands, "")))]);
    }
    Num::Id
}

fn fmt(value: f64) -> String {
    if value.abs() < 1e15 {
        format!("{value:.6}").trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text::py_str_f64(value)
    }
}

fn detect(t: &str) -> Result<&'static str, QErr> {
    let count = |s: &StaticRe| -> Result<usize, QErr> { Ok(re(s)?.findall(t).len()) };
    let (ja, vi, letters) = (count(&JA_CHAR)?, count(&VI_CHAR)?, count(&LETTER)?.max(1));
    #[allow(clippy::cast_precision_loss)]
    let share = |n: usize| n as f64 / letters as f64;
    Ok(if ja > 0 && share(ja) >= 0.10 {
        "ja"
    } else if vi > 0 && share(vi) >= 0.03 {
        "vi"
    } else {
        "en"
    })
}

fn mask(line: &str, spans: &[Span]) -> String {
    line.chars()
        .enumerate()
        .map(|(i, c)| if spans.iter().any(|s| s.start <= i && i < s.end) { ' ' } else { c })
        .collect()
}

/// Choose non-overlapping matches: earliest start, then longest.
fn take(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|s| (s.start, std::cmp::Reverse(s.end - s.start)));
    let mut end = 0;
    spans.retain(|s| {
        let free = s.start >= end;
        if free {
            end = s.end;
        }
        free
    });
    spans
}

fn span(line: &str, m: &Match<'_>, kind: &'static str, keys: BTreeSet<String>) -> Span {
    Span { start: text::char_col(line, m.start()), end: text::char_col(line, m.end()), kind, keys }
}

fn after_colon(key: &str) -> &str {
    key.split_once(':').map_or("", |x| x.1)
}

fn extract(t: &str, lang: &str, ignore: &[Re]) -> Result<Vec<Fact>, QErr> {
    let (scale_rx, scale) = match lang {
        "vi" => (re(&SCALE_RX_VI)?, SCALE_VI),
        "ja" => (re(&SCALE_RX_JA)?, SCALE_JA),
        _ => (re(&SCALE_RX_EN)?, SCALE_EN),
    };
    let mut facts = Vec::new();
    for (i, raw) in text::splitlines(t, false).iter().enumerate() {
        let shown_line = text::nfkc(raw);
        let line = shown_line.replace('−', "-");
        let mut cands = Vec::new();
        for (rx, kind) in &DATES {
            for m in re(rx)?.find_iter(&line) {
                let keys = read_date(*kind, &m, lang);
                if !keys.is_empty() {
                    cands.push(span(&line, &m, "date", keys));
                }
            }
        }
        let mut found = take(cands);
        let line = mask(&line, &found);

        let mut cands = Vec::new();
        for rx in [&T_COLON, &T_H, &T_JA] {
            for m in re(rx)?.find_iter(&line) {
                let h = text::py_int(m.group_str(1)).unwrap_or(0);
                let mi = m.group(2).and_then(text::py_int).unwrap_or(0);
                if h <= 24 && mi < 60 {
                    let sec = m.group(3).map(|s| format!(":{s}")).unwrap_or_default();
                    cands.push(span(&line, &m, "time", BTreeSet::from([format!("time:{h:02}:{mi:02}{sec}")])));
                }
            }
        }
        let chosen = take(cands);
        let line = mask(&line, &chosen);
        found.extend(chosen);

        let mut cands = Vec::new();
        for rx in [&ID_LETTER, &ID_HASH] {
            for m in re(rx)?.find_iter(&line) {
                if m.as_str().chars().any(char::is_numeric) {
                    cands.push(span(&line, &m, "id", BTreeSet::from([format!("id:{}", m.as_str())])));
                }
            }
        }
        let chosen = take(cands);
        let line = mask(&line, &chosen);
        found.extend(chosen);

        for m in re(&NUMBER)?.find_iter(&line) {
            let Num::Values(values) = parse_number(m.as_str(), lang) else {
                found.push(span(&line, &m, "id", BTreeSet::from([format!("id:{}", m.as_str())])));
                continue;
            };
            let mut factor = 1.0;
            let mut end = m.end();
            // `SCALE_RX.match(line, m.end())`: the leftmost search hit counts only when it starts right there
            if values.len() == 1
                && let Some(s) = scale_rx.search_at(&line, m.end())
                && s.start() == m.end()
            {
                let word = s.group_str(1).to_lowercase();
                if let Some((_, f)) = scale.iter().find(|(w, _)| *w == word) {
                    factor = *f;
                    end = s.end();
                }
            }
            let (start, end) = (text::char_col(&line, m.start()), text::char_col(&line, end));
            for v in values {
                let keys = BTreeSet::from([format!("number:{}", fmt(v * factor))]);
                found.push(Span { start, end, kind: "number", keys });
            }
        }
        found.sort_by_key(|s| s.start);
        for s in found {
            let first = s.keys.first().map_or("", |k| after_colon(k));
            let to = isize::try_from(s.end).unwrap_or(isize::MAX);
            let shown = text::strip(text::slice(&shown_line, isize::try_from(s.start).unwrap_or(0), Some(to)));
            let shown = if shown.is_empty() { first } else { shown };
            if ignore.iter().any(|rx| rx.is_match(shown)) {
                continue;
            }
            let small = s.kind == "number" && (0..=10).any(|n: i32| n.to_string() == first);
            facts.push(Fact {
                kind: s.kind,
                text: shown.to_owned(),
                line: i + 1,
                small,
                keys: s.keys.into_iter().collect(),
            });
        }
    }
    Ok(facts)
}

fn flat(t: &str) -> Result<String, QErr> {
    Ok(re(&SPACES)?.sub_fn(&text::nfkc(t), 0, |_| String::new()).to_lowercase())
}

/// ADDED items for file names / quotes of the output that the source text lacks (mode summary).
fn claims(out_text: &str, src_text: &str, quotes: bool, ignore: &[Re]) -> Result<Vec<Item>, QErr> {
    let src = flat(src_text)?;
    let mut items: Vec<Item> = Vec::new();
    for (i, raw) in text::splitlines(out_text, false).iter().enumerate() {
        let line = text::nfkc(raw);
        let mut found: Vec<(&'static str, &str)> =
            re(&FILE_RX)?.find_iter(&line).iter().map(|m| ("file", m.as_str())).collect();
        if quotes {
            for m in re(&QUOTE_RX)?.find_iter(&line) {
                found.push(("quote", (1..=5).find_map(|g| m.group(g)).unwrap_or("")));
            }
        }
        for (kind, t) in found {
            let t = text::strip(t);
            if t.is_empty() || src.contains(&flat(t)?) || ignore.iter().any(|rx| rx.is_match(t)) {
                continue;
            }
            if let Some(it) = items.iter_mut().find(|x| x.fact.kind == kind && x.fact.text == t) {
                it.count += 1;
                continue;
            }
            let fact =
                Fact { kind, text: t.to_owned(), keys: vec![format!("{kind}:{t}")], line: i + 1, small: false };
            items.push(Item { fact, added: true, error: true, why: None, near: String::new(), count: 1 });
        }
    }
    Ok(items)
}

/// A source number this value may be a rounded or unit-changed form of (a hint, not an error).
fn near_number(value: f64, src_values: &[f64]) -> Option<f64> {
    let same = |x: f64, y: f64| (x - y).abs() <= 1e-9 * 1.0_f64.max(x.abs()).max(y.abs());
    // `float("%.*g" % (n, x))`
    let signif = |x: f64, n: usize| format!("{x:.*e}", n - 1).parse::<f64>().unwrap_or(x);
    src_values.iter().copied().filter(|&src| src != 0.0 && !same(value, src)).find(|&src| {
        [value, value * 100.0, value / 100.0, value * 1000.0, value / 1000.0].into_iter().any(|v| {
            same(v, src)
                || (0..4).any(|k| same(v, num::round_n(src, k)))
                || (2..7).any(|n| same(v, signif(src, n)))
        })
    })
}

fn group(facts: &[Fact], other: &HashSet<&str>, added: bool, summary: bool, strict: bool, src_numbers: &[f64]) -> Vec<Item> {
    let mut seen: HashMap<(&str, &[String]), usize> = HashMap::new();
    let mut items: Vec<Item> = Vec::new();
    for f in facts {
        if f.keys.iter().any(|k| other.contains(k.as_str())) {
            continue;
        }
        if let Some(it) = seen.get(&(f.kind, f.keys.as_slice())).and_then(|&at| items.get_mut(at)) {
            it.count += 1;
            continue;
        }
        let mut near = String::new();
        let why = if f.small {
            Some("why_small")
        } else if summary && !added {
            Some("why_summary")
        } else if summary && f.kind == "number" {
            let value = f.keys.first().and_then(|k| text::py_float(after_colon(k))).unwrap_or(0.0);
            near_number(value, src_numbers).map(|x| {
                near = fmt(x);
                "why_rounded"
            })
        } else {
            None
        };
        seen.insert((f.kind, f.keys.as_slice()), items.len());
        items.push(Item { fact: f.clone(), added, error: why.is_none() || strict, why, near, count: 1 });
    }
    items
}

fn compare(src: &[Fact], out: &[Fact], summary: bool, strict: bool) -> Vec<Item> {
    let keys = |fs: &'_ [Fact]| -> Vec<String> { fs.iter().flat_map(|f| f.keys.iter().cloned()).collect() };
    let (src_list, out_list) = (keys(src), keys(out));
    let src_keys: HashSet<&str> = src_list.iter().map(String::as_str).collect();
    let out_keys: HashSet<&str> = out_list.iter().map(String::as_str).collect();
    let mut numbers: Vec<f64> =
        src_keys.iter().filter_map(|k| k.strip_prefix("number:")).filter_map(text::py_float).collect();
    numbers.sort_by(f64::total_cmp);
    let mut items = group(src, &out_keys, false, summary, strict, &numbers);
    items.extend(group(out, &src_keys, true, summary, strict, &numbers));
    items
}

fn kind_name(kind: &str, vi: bool) -> &str {
    match (kind, vi) {
        ("id", false) => "ID",
        ("number", true) => "số",
        ("date", true) => "ngày",
        ("time", true) => "giờ",
        ("id", true) => "mã",
        ("file", true) => "tên file",
        ("quote", true) => "trích dẫn",
        _ => kind,
    }
}

fn render(item: &Item, vi: bool) -> String {
    let t = if vi { &VI } else { &EN };
    let more = if item.count > 1 { fill(t.more_lines, &[("n", &item.count.to_string())]) } else { String::new() };
    let hint = !item.error && item.why.is_some();
    let why = match item.why {
        Some("why_small") => t.why_small.to_owned(),
        Some("why_summary") => t.why_summary.to_owned(),
        Some(_) => fill(t.why_rounded, &[("near", &item.near)]),
        None => String::new(),
    };
    let template = match (hint, item.added) {
        (true, true) => t.hint_added,
        (true, false) => t.hint_missing,
        (false, true) => t.added,
        (false, false) => t.missing,
    };
    let line = item.fact.line.to_string();
    let kind = kind_name(item.fact.kind, vi);
    fill(template, &[("kind", kind), ("text", &item.fact.text), ("line", &line), ("more", &more), ("why", &why)])
}

fn read_text(path: &str, t: &Msg) -> Result<String, String> {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    if BINARY.contains(&ext.as_str()) {
        return Err(fill(t.err_binary, &[("path", path), ("ext", &format!(".{ext}"))]));
    }
    // the message names the Python exception class
    let bad = |why: &str| fill(t.err_read, &[("path", path), ("why", why)]);
    let data = std::fs::read(path).map_err(|e| {
        bad(match e.kind() {
            ErrorKind::NotFound => "FileNotFoundError",
            ErrorKind::PermissionDenied => "PermissionError",
            ErrorKind::IsADirectory => "IsADirectoryError",
            ErrorKind::NotADirectory => "NotADirectoryError",
            _ => "OSError",
        })
    })?;
    let s = String::from_utf8(data).map_err(|_| bad("UnicodeDecodeError"))?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s))
}

fn command_line(a: &Args, extra: &[&str]) -> String {
    let mut parts = vec!["python", "-I", "-B", "fact_check.py"];
    parts.extend(a.pos("source"));
    parts.extend(a.pos("output"));
    for (flag, name) in [("--from", "from"), ("--to", "to"), ("--mode", "mode"), ("--ui", "ui")] {
        if let Some(v) = a.value(name)
            && !matches!(v, "" | "auto" | "keep" | "en")
        {
            parts.extend([flag, v]);
        }
    }
    if a.flag("strict") {
        parts.push("--strict");
    }
    for p in a.values("ignore") {
        parts.extend(["--ignore", p]);
    }
    parts.extend(extra);
    let quoted: Vec<String> =
        parts.iter().map(|p| if p.contains(' ') { format!("\"{p}\"") } else { (*p).to_owned() }).collect();
    quoted.join(" ")
}

struct Report<'a> {
    result: &'a str,
    mode: &'a str,
    langs: (&'a str, &'a str),
    /// missing, added, hints, source facts, output facts
    counts: [usize; 5],
    items: &'a [Item],
}

impl Report<'_> {
    /// `next`: `None` = no `truncated` / `next` fields (the `--full` file); `Some(v)` = the printed form.
    fn json(&self, keep: usize, next: Option<Option<&str>>) -> String {
        let list: Vec<Value> = self
            .items
            .iter()
            .take(keep)
            .map(|i| {
                let keys: Vec<Value> = i.fact.keys.iter().map(|k| Value::from(k.as_str())).collect();
                obj! {
                    "type" => if i.added { "added" } else { "missing" },
                    "level" => if i.error { "error" } else { "hint" },
                    "kind" => i.fact.kind,
                    "text" => i.fact.text.as_str(),
                    "line" => i.fact.line,
                    "count" => i.count,
                    "keys" => Value::Array(keys)
                }
            })
            .collect();
        let [missing, added, hints, source_facts, output_facts] = self.counts;
        let counts = obj! {
            "missing" => missing, "added" => added, "hints" => hints, "source_facts" => source_facts,
            "output_facts" => output_facts
        };
        let mut v = obj! {
            "result" => self.result, "mode" => self.mode, "source_lang" => self.langs.0,
            "output_lang" => self.langs.1, "counts" => counts, "items" => Value::Array(list)
        };
        if let (Some(next), Value::Object(m)) = (next, &mut v) {
            m.insert("truncated".to_owned(), Value::from(next.is_some()));
            m.insert("next".to_owned(), next.map_or(Value::Null, Value::from));
        }
        pyjson::dumps(&v, Opts::utf8().indent(1))
    }
}

/// `q write fact-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let vi = a.value("ui") == Some("vi");
    let t = if vi { &VI } else { &EN };
    let mode = a.value("mode").unwrap_or("keep");
    let (summary, strict) = (mode == "summary", a.flag("strict"));
    let mut ignore = Vec::new();
    for p in a.values("ignore") {
        match Re::new(p, 0) {
            Ok(r) => ignore.push(r),
            Err(e) => {
                out::err_line(&fill(t.err_regex, &[("pattern", p), ("why", &e.msg)]));
                return Ok(2);
            }
        }
    }
    let read = |name: &str| read_text(a.pos(name).unwrap_or(""), t);
    let (src_text, out_text) = match read("source").and_then(|s| Ok((s, read("output")?))) {
        Ok(x) => x,
        Err(msg) => {
            out::err_line(&msg);
            return Ok(2);
        }
    };
    let full = a.value("full").filter(|f| !f.is_empty());
    if let Some(f) = full
        && Path::new(f).exists()
    {
        out::err_line(&fill(t.err_exists, &[("path", f)]));
        return Ok(2);
    }
    let lang = |name: &str, body: &str| -> Result<String, QErr> {
        Ok(match a.value(name) {
            Some(l) if l != "auto" => l.to_owned(),
            _ => detect(body)?.to_owned(),
        })
    };
    let (sl, ol) = (lang("from", &src_text)?, lang("to", &out_text)?);
    let (src_facts, out_facts) = (extract(&src_text, &sl, &ignore)?, extract(&out_text, &ol, &ignore)?);
    let mut items = compare(&src_facts, &out_facts, summary, strict);
    if summary {
        let reported: HashSet<String> = items.iter().filter(|i| i.added).map(|i| i.fact.text.clone()).collect();
        let extra = claims(&out_text, &src_text, sl == ol, &ignore)?;
        items.extend(extra.into_iter().filter(|i| !reported.contains(&i.fact.text)));
    }
    // errors first, then "added" before "missing", then by line
    items.sort_by_key(|i| (!i.error, !i.added, i.fact.line));
    let count = |f: &dyn Fn(&Item) -> bool| items.iter().filter(|i| f(i)).count();
    let missing = count(&|i| i.error && !i.added);
    let added = count(&|i| i.error && i.added);
    let hints = count(&|i| !i.error);
    let failed = missing + added > 0;
    let report = Report {
        result: if failed { "FAIL" } else { "PASS" },
        mode,
        langs: (&sl, &ol),
        counts: [missing, added, hints, src_facts.len(), out_facts.len()],
        items: &items,
    };
    if let Some(f) = full {
        qlib::fs::write_text_native(Path::new(f), &report.json(usize::MAX, None))?;
    }
    let rest = full.map_or_else(|| command_line(&a, &["--full", "facts.json"]), str::to_owned);
    if a.flag("json") {
        let mut keep = items.len();
        let mut s = report.json(keep, Some(None));
        while text::len(&s) > OUTPUT_CAP && keep > 0 {
            keep /= 2;
            s = report.json(keep, Some(Some(&rest)));
        }
        out::line(&s);
        return Ok(i32::from(failed));
    }
    let n = |x: usize| x.to_string();
    let mut body = fill(
        t.summary,
        &[
            ("result", report.result),
            ("missing", &n(missing)),
            ("added", &n(added)),
            ("hints", &n(hints)),
            ("src", &n(src_facts.len())),
            ("out", &n(out_facts.len())),
            ("sl", &sl),
            ("ol", &ol),
            ("mode", mode),
        ],
    );
    let limit = usize::try_from(a.int("limit").unwrap_or(30)).ok().filter(|&l| l > 0).unwrap_or(usize::MAX);
    let mut size = text::len(&body);
    let mut printed = 0;
    for item in items.iter().take(limit) {
        let line = render(item, vi);
        let len = text::len(&line);
        if size + len + 200 > OUTPUT_CAP {
            break;
        }
        body.push('\n');
        body.push_str(&line);
        size += len + 1;
        printed += 1;
    }
    if printed < items.len() {
        body.push('\n');
        body.push_str(&fill(t.rest, &[("n", &n(items.len() - printed)), ("cmd", &rest)]));
    }
    if let Some(f) = full {
        body.push('\n');
        body.push_str(&fill(t.full_written, &[("path", f)]));
    }
    out::line(&body);
    Ok(i32::from(failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn scale_words_match_across_languages_and_minus_keeps_offsets() {
        let a = extract("−5 độ, 1,35 triệu", "vi", &[]).unwrap();
        let b = extract("5 and 1.35 million", "en", &[]).unwrap();
        assert_eq!(a.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), vec!["5", "1,35 triệu"]);
        assert!(compare(&a, &b, false, false).is_empty());
        assert_eq!(compare(&a, &[], false, false).iter().filter(|i| i.error).count(), 1);
    }
}
