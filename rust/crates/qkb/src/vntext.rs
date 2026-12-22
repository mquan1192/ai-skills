//! Port of plugins/q-kb/engine/scripts/vntext.py @a9128b2d680e (RS-09).
//!
//! Vietnamese text and number normalisation, deterministic.
//! - `tone`: NFC and one tone-mark position per syllable, so "hoà" / "hòa", "thuỷ" / "thủy" compare equal. The rule only
//!   has to be the same at index and query time; it follows the common "new style".
//! - `numbers`: canonical tokens for numbers, dates, versions, percentages and units ("1.234,5" -> "1234.5",
//!   "17/11/2026" -> "2026-11-17", "2,5 triệu" -> "2500000", "phiên bản 2.1" -> "v2.1"). An ambiguous form gives every
//!   reading ("1.234" -> "1234" and "1.234"), never a guess between them.

use crate::rx;
use qlib::re::StaticRe;
use qlib::re_static;
use qlib::text::{casefold, combining, nfc, nfd, py_float, py_int};
use std::collections::BTreeSet;

/// huyền, sắc, ngã, hỏi, nặng.
const TONES: [char; 5] = ['\u{300}', '\u{301}', '\u{303}', '\u{309}', '\u{323}'];
/// The marks of ă, of â ê ô, of ơ ư.
const QUALITY: [char; 3] = ['\u{306}', '\u{302}', '\u{31b}'];
re_static!(WORD, r"[^\W\d_]+");

/// One word with its tone mark moved to the canonical vowel (NFD in, NFC out).
fn syllable(word: &str) -> String {
    let mut tone = None;
    let mut base: Vec<String> = Vec::new();
    for ch in nfd(word).chars() {
        if TONES.contains(&ch) {
            tone = Some(ch);
        } else if combining(ch) != 0 {
            if let Some(b) = base.last_mut() {
                b.push(ch); // keep quality marks with their letter
            }
        } else {
            base.push(ch.to_string());
        }
    }
    let Some(tone) = tone else { return nfc(word) };
    let letters: Vec<String> = base.iter().map(|b| b.chars().next().map_or_else(String::new, |c| casefold(&c.to_string()))).collect();
    let letter = |i: usize| letters.get(i).map_or("", String::as_str);
    let vowel = |i: &usize| matches!(letter(*i), "a" | "e" | "i" | "o" | "u" | "y");
    let mut vowels: Vec<usize> = (0..letters.len()).filter(|i| vowel(i)).collect();
    // "qu" and "gi" + vowel: the u / i belongs to the consonant
    if vowels.len() > 1 && matches!((letter(0), letter(1)), ("q", "u") | ("g", "i")) && vowels.first() == Some(&1) {
        vowels.remove(0);
    }
    // the vowel cluster = the first run of adjacent vowels
    let mut cluster: Vec<usize> = Vec::new();
    for i in vowels {
        if cluster.last().is_none_or(|l| l + 1 == i) {
            cluster.push(i);
        }
    }
    let (Some(first), Some(last)) = (cluster.first().copied(), cluster.last().copied()) else { return nfc(word) };
    let quality = cluster.iter().rev().find(|i| base.get(**i).is_some_and(|b| b.contains(QUALITY)));
    let sounds: String = cluster.iter().map(|i| letter(*i)).collect();
    let target = match (quality, cluster.as_slice()) {
        (Some(q), _) => *q, // ươ -> ơ, uyê -> ê
        (None, [one]) => *one,
        (None, [_, middle, _]) => *middle,
        _ if last + 1 < base.len() || matches!(sounds.as_str(), "oa" | "oe" | "uy") => last,
        _ => first,
    };
    if let Some(b) = base.get_mut(target) {
        b.push(tone);
    }
    nfc(&base.concat())
}

/// NFC text with one canonical tone-mark position per word. Non-Latin text is only NFC-normalised.
pub fn tone(text: &str) -> String {
    let text = nfc(text);
    if text.is_ascii() {
        return text;
    }
    let Some(re) = WORD.get() else { return text };
    re.sub_fn(&text, 0, |m| if m.as_str().is_ascii() { m.as_str().to_owned() } else { syllable(m.as_str()) })
}

/// Case-folded, accent-keeping form used for accented matching (`tone` applied).
pub fn light(text: &str) -> String {
    tone(&casefold(text))
}

// ---------------------------------------------------------------- numbers

fn scale_of(word: &str) -> Option<f64> {
    Some(match casefold(word).as_str() {
        "nghìn" | "ngàn" | "nghin" | "ngan" | "k" | "thousand" => 1e3,
        "triệu" | "trieu" | "tr" | "million" => 1e6,
        "tỷ" | "tỉ" | "ty" | "ti" | "billion" => 1e9,
        _ => return None,
    })
}

/// A number joined to other characters ("RS-485", "6.9.1", "v2") is part of a name, not an amount.
macro_rules! num {
    () => {
        r"(?<![\w.,/-])(\d{1,3}(?:[.,]\d{3})+(?:[.,]\d+)?|\d+(?:[.,]\d+)?)(?![.,]\d)"
    };
}
re_static!(NUMBER, concat!(num!(), r"(?![\w-])"));
re_static!(DATE_DMY, r"(?<!\d)(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})(?!\d)");
re_static!(DATE_YMD, r"(?<!\d)(\d{4})[/.-](\d{1,2})[/.-](\d{1,2})(?!\d)");
re_static!(VERSION, r"(?i)(?:\bv|\bversion\s+|phiên\s+bản\s+|phien\s+ban\s+|バージョン\s*)(\d+(?:\.\d+)+|\d+)\b");
// Alternatives by length, longest first, as Python builds them.
re_static!(SCALED, concat!("(?i)", num!(), r"\s*(thousand|million|billion|nghìn|nghin|triệu|trieu|ngàn|ngan|tr|tỷ|tỉ|ty|ti|k)\b"));
re_static!(UNIT, concat!("(?i)", num!(), r"\s?(tháng|kbps|mbps|phút|giây|ngày|min|khz|mhz|ghz|dpi|fps|rpm|bps|giờ|năm|vnd|usd|mm|cm|km|kg|mg|ms|gb|mb|kb|tb|hz|mv|ma|kw|µm|um|nm|°c|px|m|g|s|h|v|a|w|c|đ|%)(?![\w])"));

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 7] {
    [&WORD, &NUMBER, &DATE_DMY, &DATE_YMD, &VERSION, &SCALED, &UNIT]
}

/// `str(int(digits))`, for any length.
fn int_text(digits: &str) -> String {
    let ascii: String = digits
        .chars()
        .map(|c| match c {
            '\u{ff10}'..='\u{ff19}' => char::from_u32(c as u32 - 0xff10 + 0x30).unwrap_or(c),
            c => c,
        })
        .collect();
    let t = ascii.trim_start_matches('0');
    if t.is_empty() { "0".to_owned() } else { t.to_owned() }
}

/// Plain decimal readings of one written number ("1.234,5" -> {"1234.5"}; "1.234" -> {"1234", "1.234"}).
fn readings(raw: &str) -> BTreeSet<String> {
    if !raw.contains(['.', ',']) {
        return BTreeSet::from([int_text(raw)]);
    }
    let mut out = BTreeSet::new();
    for (thousands, decimal) in [('.', ','), (',', '.')] {
        let parts: Vec<&str> = raw.split(decimal).collect();
        let (whole, fraction) = match parts.as_slice() {
            [w] => (*w, None),
            [w, f] => (*w, Some(*f)),
            _ => continue,
        };
        let groups: Vec<&str> = whole.split(thousands).collect();
        if groups.iter().skip(1).any(|g| g.chars().count() != 3) {
            continue;
        }
        let digits = |s: &str| !s.is_empty() && s.chars().all(char::is_numeric);
        let number = groups.concat();
        if !digits(&number) || fraction.is_some_and(|f| !digits(f)) {
            continue;
        }
        out.insert(fraction.map_or_else(|| int_text(&number), |f| format!("{}.{f}", int_text(&number))));
    }
    if out.is_empty() {
        out.insert(raw.replace(',', "."));
    }
    out
}

fn plain(value: f64) -> String {
    format!("{value:.6}").trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn iso(y: &str, m: &str, d: &str) -> Option<String> {
    let (m, d) = (py_int(m)?, py_int(d)?);
    ((1..=31).contains(&d) && (1..=12).contains(&m)).then(|| format!("{y}-{m:02}-{d:02}"))
}

fn scaled(raw: &str, scale: &str) -> BTreeSet<String> {
    let Some(scale) = scale_of(scale) else { return BTreeSet::new() };
    readings(raw).iter().filter_map(|r| py_float(r)).map(|v| plain(v * scale)).collect()
}

fn with_unit(raw: &str, unit: &str) -> BTreeSet<String> {
    let unit = casefold(unit);
    readings(raw).into_iter().map(|r| r + &unit).collect()
}

/// `(start, end, tokens)` of every number expression, pattern by pattern (byte offsets).
fn expressions(text: &str) -> Vec<(usize, usize, BTreeSet<String>)> {
    let mut out = Vec::new();
    if !text.chars().any(char::is_numeric) {
        return out; // every pattern needs a digit
    }
    for re in [&DATE_DMY, &DATE_YMD, &VERSION, &SCALED, &UNIT, &NUMBER] {
        for m in rx::all(re, text) {
            let (a, b, c) = (m.group_str(1), m.group_str(2), m.group_str(3));
            let tokens = if std::ptr::eq(re, &DATE_DMY) {
                iso(c, b, a).into_iter().collect()
            } else if std::ptr::eq(re, &DATE_YMD) {
                iso(a, b, c).into_iter().collect()
            } else if std::ptr::eq(re, &VERSION) {
                BTreeSet::from([format!("v{a}")])
            } else if std::ptr::eq(re, &SCALED) {
                scaled(a, b)
            } else if std::ptr::eq(re, &UNIT) {
                with_unit(a, b)
            } else {
                readings(a)
            };
            out.push((m.start(), m.end(), tokens));
        }
    }
    out
}

/// Canonical number / date / version / unit tokens of a text (empty when none).
pub fn numbers(text: &str) -> BTreeSet<String> {
    if !text.chars().any(char::is_numeric) {
        return BTreeSet::new();
    }
    expressions(&casefold(text)).into_iter().flat_map(|(_, _, t)| t).collect()
}

/// Non-overlapping number expressions of a (case-folded) query text: `(start, end, tokens)` in text order (byte
/// offsets). Dates, versions, scaled amounts and amounts with a unit win over a bare number at the same place.
pub fn number_spans(text: &str) -> Vec<(usize, usize, BTreeSet<String>)> {
    let mut spans: Vec<(usize, usize, BTreeSet<String>)> = Vec::new();
    for (start, end, tokens) in expressions(text) {
        if !tokens.is_empty() && !spans.iter().any(|(s, e, _)| start < *e && *s < end) {
            spans.push((start, end, tokens));
        }
    }
    spans.sort();
    spans
}
