//! How `fact-check` reads amounts, clock times, Japanese eras and units (WR-01b). The Python script did not read
//! sums such as 1億2000万, 兆, `10 giờ`, `2 p.m.`, 令和8年 or `5k`, and failed correct translations.
//! Every offset here is a byte offset into the line.

use super::{fmt, parse_number, re, Num};
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::re::{Match, StaticRe};
use qlib::{re_static, text};
use std::collections::BTreeSet;

// ---- amounts ----
re_static!(
    SCALE_VI,
    r"\s*((?:nghìn|ngàn|triệu)\s+(?:tỷ|tỉ)|nghìn|ngàn|vạn|triệu|tỷ|tỉ)(?![A-Za-zÀ-ỹĐđ])"
);
re_static!(SCALE_EN, r"\s*(thousand|million|billion|trillion)(?![A-Za-z])", I);
re_static!(KILO, r"k(?![0-9A-Za-zÀ-ỹ])", I);
re_static!(NEXT_TERM, r"\s(\d+(?:[.,]\d+)*)");
re_static!(JA_DIGITS, r"\d+(?:,\d{3})*(?:\.\d+)?");

/// Units inside a group of four digits, and the group units.
const JA_SMALL: [(&str, f64); 2] = [("千", 1e3), ("百", 1e2)];
const JA_BIG: [(&str, f64); 3] = [("兆", 1e12), ("億", 1e8), ("万", 1e4)];

/// At most the last 40 characters before `end`, and where they start: a look back must not read the whole line again.
fn before(line: &str, end: usize) -> (usize, &str) {
    let head = line.get(..end).unwrap_or("");
    let start = head.char_indices().rev().nth(39).map_or(0, |(i, _)| i);
    (start, head.get(start..).unwrap_or(""))
}

/// The match of `s` that starts exactly at `pos`, and where it ends in the line. Anchored: no scan of the rest.
fn at<'a>(s: &'static StaticRe, line: &'a str, pos: usize) -> Result<Option<(Match<'a>, usize)>, QErr> {
    let m = re(s)?.match_start(line.get(pos..).unwrap_or(""));
    Ok(m.map(|m| {
        let end = pos + m.end();
        (m, end)
    }))
}

fn ja_unit(line: &str, pos: usize, units: &[(&str, f64)]) -> Option<(f64, usize)> {
    let rest = line.get(pos..)?;
    // 百貨店 is a word, not a hundred
    if rest.starts_with("百貨") {
        return None;
    }
    units.iter().find(|(u, _)| rest.starts_with(u)).map(|(u, f)| (*f, pos + u.len()))
}

/// 1億2,644万3,000 = 126,443,000: terms with falling units, written without a space. `None`: no unit follows.
fn ja_amount(line: &str, first: f64, end: usize) -> Result<Option<(f64, usize)>, QErr> {
    let (mut total, mut section, mut n) = (0.0, 0.0, first);
    let (mut small, mut big) = (f64::INFINITY, f64::INFINITY);
    let (mut pos, mut done) = (end, None);
    loop {
        if let Some((f, next)) = ja_unit(line, pos, &JA_SMALL).filter(|u| u.0 < small && u.0 < big) {
            section += n * f;
            (small, pos) = (f, next);
            if let Some((f, next)) = ja_unit(line, pos, &JA_BIG).filter(|u| u.0 < big) {
                total += section * f;
                section = 0.0;
                (small, big, pos) = (f64::INFINITY, f, next);
            }
        } else if let Some((f, next)) = ja_unit(line, pos, &JA_BIG).filter(|u| u.0 < big) {
            total += (section + n) * f;
            section = 0.0;
            (small, big, pos) = (f64::INFINITY, f, next);
        } else {
            // a number without a unit can only close a sum: 5万2000
            if done.is_some() && n < small.min(big) {
                done = Some((total + section + n, pos));
            }
            return Ok(done);
        }
        done = Some((total + section, pos));
        let Some((m, next)) = at(&JA_DIGITS, line, pos)? else {
            return Ok(done);
        };
        n = text::py_float(&m.as_str().replace(',', "")).unwrap_or(0.0);
        pos = next;
    }
}

fn word_factor(word: &str) -> f64 {
    let one = |w: &str| match w {
        "nghìn" | "ngàn" | "thousand" => 1e3,
        "vạn" => 1e4,
        "triệu" | "million" => 1e6,
        "tỷ" | "tỉ" | "billion" => 1e9,
        "trillion" => 1e12,
        _ => 1.0,
    };
    text::split_ws(&word.to_lowercase()).into_iter().map(one).product()
}

/// "1 tỷ 200 triệu", "1 billion 200 million": terms with falling scale words. `None`: no scale word follows.
fn word_amount(line: &str, first: f64, end: usize, lang: &str) -> Result<Option<(f64, usize)>, QErr> {
    let scale = if lang == "vi" { &SCALE_VI } else { &SCALE_EN };
    let Some((m, next)) = at(scale, line, end)? else {
        return Ok(None);
    };
    let mut last = word_factor(m.group_str(1));
    let (mut total, mut pos) = (first * last, next);
    while let Some((t, next)) = at(&NEXT_TERM, line, pos)? {
        let (Num::Values(v), Some((s, end))) = (parse_number(t.group_str(1), lang), at(scale, line, next)?) else {
            break;
        };
        let f = word_factor(s.group_str(1));
        let ([n], true) = (v.as_slice(), f < last) else { break };
        total += n * f;
        (last, pos) = (f, end);
    }
    Ok(Some((total, pos)))
}

/// The value of the number `first` that ends at `end`, with the scale words after it, and where it ends.
pub(super) fn amount(line: &str, first: f64, end: usize, lang: &str) -> Result<(f64, usize), QErr> {
    let scaled = if lang == "ja" { ja_amount(line, first, end)? } else { word_amount(line, first, end, lang)? };
    if let Some(x) = scaled {
        return Ok(x);
    }
    Ok(at(&KILO, line, end)?.map_or((first, end), |(_, next)| (first * 1e3, next)))
}

// ---- Japanese eras ----
re_static!(
    ERA_JA,
    r"(明治|大正|昭和|平成|令和)\s*(\d{1,2}|元)\s*年(?:\s*(\d{1,2})\s*月(?:\s*(\d{1,2})\s*日)?)?"
);
re_static!(
    ERA_LATIN,
    r"(?<![0-9A-Za-z])(Meiji|Taisho|Showa|Heisei|Reiwa)\s+(?:(?:năm|thứ|year)\s+)*(\d{1,2})(?![0-9A-Za-z])",
    I
);

fn era_start(name: &str) -> i64 {
    match name.to_lowercase().as_str() {
        "明治" | "meiji" => 1867,
        "大正" | "taisho" => 1911,
        "昭和" | "showa" => 1925,
        "平成" | "heisei" => 1988,
        _ => 2018,
    }
}

/// One fact read from the line.
pub(super) struct Read {
    pub start: usize,
    pub end: usize,
    pub kind: &'static str,
    pub keys: BTreeSet<String>,
}

fn number_key(v: f64) -> String {
    format!("number:{}", fmt(v))
}

/// 令和8年12月20日 = 2026-12-20; a year alone is the number 2026.
pub(super) fn eras(line: &str) -> Result<Vec<Read>, QErr> {
    let mut out = Vec::new();
    for rx in [&ERA_JA, &ERA_LATIN] {
        for m in re(rx)?.find_iter(line) {
            let y = era_start(m.group_str(1)) + text::py_int(m.group_str(2)).unwrap_or(1);
            let part = |i: usize| if m.groups_len() < i { None } else { m.group(i).and_then(text::py_int) };
            let (kind, key) = match (part(3), part(4)) {
                (Some(mo), Some(d)) if super::ok_md(mo, d) => ("date", super::date_key(Some(y), mo, d)),
                (Some(mo), None) if (1..=12).contains(&mo) => ("date", format!("date:{y:04}-{mo:02}")),
                (None, _) => ("number", format!("number:{y}")),
                _ => continue,
            };
            out.push(Read { start: m.start(), end: m.end(), kind, keys: BTreeSet::from([key]) });
        }
    }
    Ok(out)
}

// ---- clock times ----
re_static!(T_COLON, r"(?<![0-9A-Za-z])(\d{1,2}):(\d{2})(?::(\d{2}))?(?![0-9A-Za-z])");
re_static!(T_H, r"(?<![0-9A-Za-z])(\d{1,2})h(\d{2})(?![0-9A-Za-z])");
re_static!(T_JA, r"(午前|午後)?\s*(\d{1,2})時(?!間)(?:(\d{1,2})分|(半))?");
macro_rules! part_of_day {
    () => {
        r"(sáng|trưa|chiều|tối(?!\s+(?:đa|thiểu|ưu))|đêm)(?![0-9A-Za-zÀ-ỹ])"
    };
}
re_static!(
    T_VI,
    concat!(
        r"(?<!\d[.,])(?<![0-9A-Za-z])(\d{1,2})",
        r"(?:\s?giờ(?![0-9A-Za-zÀ-ỹ])(?:\s+(?:(\d{1,2})\s*phút(?![0-9A-Za-zÀ-ỹ])|(\d{2})(?![\d%]|[.,]\d)|(rưỡi)))?",
        r"|h(\d{2})?(?![0-9A-Za-zÀ-ỹ]))",
        r"(?:\s+",
        part_of_day!(),
        ")?"
    ),
    I
);
re_static!(
    T_VI_COLON,
    concat!(r"(?<![0-9A-Za-z:])(\d{1,2}):(\d{2})\s+", part_of_day!()),
    I
);
re_static!(
    T_AM_PM,
    r"(?<!\d[.,:])(?<![0-9A-Za-z])(\d{1,2})(?::(\d{2}))?\s?(?:(a\.?m\.?)|(p\.?m\.?)|o['’]clock)(?![0-9A-Za-z])",
    I
);
re_static!(
    RANGE_START,
    r"(?<!\d[.,:])(?<![0-9A-Za-z:])(\d{1,2})(?::(\d{2}))?\s*(?:-|–|~|〜|から|to|until|and|đến|tới)\s*$",
    I
);
re_static!(JA_JOIN, r"^\s*(?:から|より|-|–|~|〜|、|と)\s*$");
re_static!(AT_VI, r"(?<![0-9A-Za-zÀ-ỹ])lúc\s+$", I);

/// Every pattern of this file, for the `force_all` test (R-3).
pub(super) fn statics() -> Vec<&'static StaticRe> {
    vec![
        &SCALE_VI, &SCALE_EN, &KILO, &NEXT_TERM, &JA_DIGITS, &ERA_JA, &ERA_LATIN, &T_COLON, &T_H, &T_JA, &T_VI,
        &T_VI_COLON, &T_AM_PM, &RANGE_START, &JA_JOIN, &AT_VI, &UNIT_AFTER, &UNIT_BEFORE,
    ]
}

fn int(m: &Match<'_>, i: usize) -> Option<i64> {
    m.group(i).and_then(text::py_int)
}

fn ok_time(h: i64, mi: i64) -> bool {
    (0..=24).contains(&h) && (0..60).contains(&mi)
}

fn time_key(h: i64, mi: i64) -> String {
    format!("time:{h:02}:{mi:02}")
}

/// The second half of the day: 2 -> 14; 12 and later stay.
fn afternoon(h: i64) -> i64 {
    if h < 12 { h + 12 } else { h }
}

fn vi_hour(h: i64, part: &str) -> i64 {
    match part {
        "chiều" => afternoon(h),
        "tối" | "đêm" if h == 12 => 0,
        "tối" => afternoon(h),
        "đêm" if h >= 7 => afternoon(h),
        "trưa" if h <= 3 => afternoon(h),
        _ => h,
    }
}

/// "10 giờ" / "3h" is a clock time or a duration: both keys, so 10時 and 10時間 both match.
fn vi_open(h: i64, mi: Option<i64>, half: bool) -> BTreeSet<String> {
    #[allow(clippy::cast_precision_loss)]
    let hours = h as f64;
    let mut keys = BTreeSet::from([number_key(hours)]);
    if let Some(mi) = mi {
        keys.insert(format!("number:{mi}"));
    }
    if half {
        keys.insert(number_key(hours + 0.5));
    }
    keys.insert(time_key(h, if half { 30 } else { mi.unwrap_or(0) }));
    keys
}

/// The "2" of "2-4 p.m." or "10 đến 12 giờ": the number itself, or the hour in either half of the day.
fn range_start(line: &str, end: usize, out: &mut Vec<Read>) -> Result<(), QErr> {
    let (base, head) = before(line, end);
    let Some(m) = re(&RANGE_START)?.search(head) else {
        return Ok(());
    };
    let (h, mi) = (int(&m, 1).unwrap_or(99), int(&m, 2));
    if !ok_time(h, mi.unwrap_or(0)) {
        return Ok(());
    }
    let mut keys = BTreeSet::from([time_key(h, mi.unwrap_or(0)), time_key(afternoon(h), mi.unwrap_or(0))]);
    if mi.is_none() {
        keys.insert(format!("number:{h}"));
    }
    let last = m.group_span(2).or_else(|| m.group_span(1)).map_or(m.end(), |s| s.1);
    out.push(Read { start: base + m.start(), end: base + last, kind: if mi.is_none() { "number" } else { "time" }, keys });
    Ok(())
}

/// Clock times of the line. Overlaps are settled by the caller: earliest start, longest, then first in this list.
pub(super) fn times(line: &str, lang: &str) -> Result<Vec<Read>, QErr> {
    let mut out = Vec::new();
    for m in re(&T_AM_PM)?.find_iter(line) {
        let (h, mi) = (int(&m, 1).unwrap_or(99), int(&m, 2));
        if !ok_time(h, mi.unwrap_or(0)) {
            continue;
        }
        let min = mi.unwrap_or(0);
        let mut keys = BTreeSet::new();
        let mut kind = "time";
        if m.group(3).is_some() {
            keys.insert(time_key(if h == 12 { 0 } else { h }, min));
        } else {
            keys.insert(time_key(afternoon(h), min));
            if m.group(4).is_none() {
                keys.insert(time_key(h, min)); // o'clock: either half of the day
            }
        }
        // outside English "3 PM" may be three project managers
        if mi.is_none() && lang != "en" && m.as_str().ends_with('M') {
            keys.insert(format!("number:{h}"));
            kind = "number";
        }
        out.push(Read { start: m.start(), end: m.end(), kind, keys });
        range_start(line, m.start(), &mut out)?;
    }
    if lang == "vi" {
        for m in re(&T_VI_COLON)?.find_iter(line) {
            let (h, mi) = (int(&m, 1).unwrap_or(99), int(&m, 2).unwrap_or(99));
            if ok_time(h, mi) {
                let keys = BTreeSet::from([time_key(vi_hour(h, &m.group_str(3).to_lowercase()), mi)]);
                out.push(Read { start: m.start(), end: m.end(), kind: "time", keys });
            }
        }
        for m in re(&T_VI)?.find_iter(line) {
            let h = int(&m, 1).unwrap_or(99);
            let mi = [2, 3, 5].into_iter().find_map(|i| int(&m, i));
            if !ok_time(h, mi.unwrap_or(0)) {
                continue;
            }
            let half = m.group(4).is_some();
            let (kind, keys) = if let Some(part) = m.group(6) {
                let min = if half { 30 } else { mi.unwrap_or(0) };
                ("time", BTreeSet::from([time_key(vi_hour(h, &part.to_lowercase()), min)]))
            } else {
                let clock = mi.is_some() || re(&AT_VI)?.is_match(before(line, m.start()).1);
                (if clock { "time" } else { "number" }, vi_open(h, mi, half))
            };
            out.push(Read { start: m.start(), end: m.end(), kind, keys });
            range_start(line, m.start(), &mut out)?;
        }
    }
    for rx in [&T_COLON, &T_H] {
        for m in re(rx)?.find_iter(line) {
            let (h, mi) = (int(&m, 1).unwrap_or(99), int(&m, 2).unwrap_or(0));
            if ok_time(h, mi) {
                let sec = m.group(3).filter(|_| m.groups_len() >= 3).map(|s| format!(":{s}")).unwrap_or_default();
                let keys = BTreeSet::from([format!("{}{sec}", time_key(h, mi))]);
                out.push(Read { start: m.start(), end: m.end(), kind: "time", keys });
            }
        }
    }
    // end of the last 午後 time: in 午後3時から5時 the second time is in the afternoon as well
    let mut after_pm: Option<usize> = None;
    for m in re(&T_JA)?.find_iter(line) {
        let (h, mi) = (int(&m, 2).unwrap_or(99), int(&m, 3).unwrap_or(0));
        let mi = if m.group(4).is_some() { 30 } else { mi };
        let joined = after_pm.take().is_some_and(|e| {
            re(&JA_JOIN).is_ok_and(|r| r.is_match(line.get(e..m.start()).unwrap_or("x")))
        });
        if !ok_time(h, mi) {
            continue;
        }
        let keys = match m.group(1) {
            // 午前12時 and 午後12時 are read both ways
            Some(_) if h == 12 => BTreeSet::from([time_key(0, mi), time_key(12, mi)]),
            Some("午後") => BTreeSet::from([time_key(afternoon(h), mi)]),
            None if joined => BTreeSet::from([time_key(h, mi), time_key(afternoon(h), mi)]),
            _ => BTreeSet::from([time_key(h, mi)]),
        };
        if m.group(1) == Some("午後") || (joined && m.group(1).is_none()) {
            after_pm = Some(m.end());
        }
        let start = m.group_span(1).or_else(|| m.group_span(2)).map_or(m.start(), |s| s.0);
        out.push(Read { start, end: m.end(), kind: "time", keys });
        range_start(line, start, &mut out)?;
    }
    Ok(out)
}

// ---- units ----
re_static!(
    UNIT_AFTER,
    concat!(
        r"[\s-]?(?:(円|yên(?!\s+(?:tĩnh|tâm))|(?:Japanese\s+)?yen|JPY)",
        r"|(米ドル|ドル|USD|(?:US\s+)?dollars?|đô(?:[ -]la)?(?!\s+(?:Úc|Canada|Singapore|Hồng)))",
        r"|(ドン|VND|VNĐ|đồng(?!\s+(?:nghiệp|hồ|chí|thời|đội|bộ))|dong|₫|đ)",
        r"|(ユーロ|EUR|euros?|€)",
        r"|(KB|MB|GB|TB|PB)",
        r"|(営業日|ngày\s+làm\s+việc|(?:business|working)[\s-]days?)",
        r"|(日間|日(?![本時付程常々])|ngày(?!\s+công)|days?))(?![0-9A-Za-zÀ-ỹ])"
    ),
    I
);
re_static!(
    UNIT_BEFORE,
    r"(?<![A-Za-z])(?:(¥|JPY\s?)|((?:US)?\$|USD\s?)|(₫|VND\s?)|(€|EUR\s?))$",
    I
);

/// The unit written next to a number. Units of one family can be mixed up: yen / dollar, GB / MB, day / working day.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Unit {
    pub family: u8,
    pub name: String,
}

/// The unit of the number at `start..end`, with the span that includes it.
pub(super) fn unit(line: &str, start: usize, end: usize) -> Result<Option<(Unit, usize, usize)>, QErr> {
    const MONEY: [&str; 4] = ["JPY", "USD", "VND", "EUR"];
    let money = |i: usize| MONEY.get(i).map(|n| Unit { family: 0, name: (*n).to_owned() });
    if let Some((m, next)) = at(&UNIT_AFTER, line, end)? {
        let u = match (1..=7).find(|i| m.group(*i).is_some()) {
            Some(i @ 1..=4) => money(i - 1),
            Some(5) => Some(Unit { family: 1, name: m.group_str(5).to_uppercase() }),
            Some(6) => Some(Unit { family: 2, name: "working day".to_owned() }),
            _ => Some(Unit { family: 2, name: "calendar day".to_owned() }),
        };
        return Ok(u.map(|u| (u, start, next)));
    }
    let (base, head) = before(line, start);
    Ok(re(&UNIT_BEFORE)?
        .search(head)
        .and_then(|m| (1..=4).find(|i| m.group(*i).is_some()).and_then(|i| money(i - 1)).map(|u| (u, base + m.start(), end))))
}
