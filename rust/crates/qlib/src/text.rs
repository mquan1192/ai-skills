//! Python `str` behaviour on Rust strings. Source: `str` methods, `repr`, `unicodedata`.
//! Lengths, indexes and columns count code points, as Python does.

use crate::text_tables::{CASEFOLD, NONPRINT, WIDE};
use unicode_normalization::UnicodeNormalization;

/// `len(s)`: code points.
pub fn len(s: &str) -> usize {
    s.chars().count()
}

/// Byte offset of code point `i` (clamped to the end).
fn byte_at(s: &str, i: usize) -> usize {
    s.char_indices().nth(i).map_or(s.len(), |(b, _)| b)
}

/// `s[start:end]` with Python's clamping and negative indexes. `None` end = to the end.
pub fn slice(s: &str, start: isize, end: Option<isize>) -> &str {
    let n = len(s) as isize;
    let fix = |i: isize| -> usize { (if i < 0 { (n + i).max(0) } else { i.min(n) }) as usize };
    let a = fix(start);
    let b = end.map_or(n as usize, fix);
    if b <= a {
        return "";
    }
    let (ba, bb) = (byte_at(s, a), byte_at(s, b));
    s.get(ba..bb).unwrap_or("")
}

/// Code-point column of byte offset `byte` (R-10: `m.start()` as Python printed it).
pub fn char_col(s: &str, byte: usize) -> usize {
    s.get(..byte.min(s.len())).map_or_else(|| s.char_indices().take_while(|(b, _)| *b < byte).count(), len)
}

/// `str.isspace` for one character: Rust whitespace plus `\x1c`…`\x1f` (Measured).
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// `s.strip()`.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `s.lstrip()`.
pub fn lstrip(s: &str) -> &str {
    s.trim_start_matches(is_space)
}

/// `s.rstrip()`.
pub fn rstrip(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// `s.split()` without arguments.
pub fn split_ws(s: &str) -> Vec<&str> {
    s.split(is_space).filter(|w| !w.is_empty()).collect()
}

/// Line breaks of `str.splitlines`.
fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `s.splitlines(keepends)`. Never `str::lines`.
pub fn splitlines(s: &str, keepends: bool) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if !is_line_break(c) {
            continue;
        }
        let mut end = i + c.len_utf8();
        if c == '\r' && it.peek().map(|(_, n)| *n) == Some('\n') {
            it.next();
            end += 1;
        }
        out.push(s.get(start..if keepends { end } else { i }).unwrap_or(""));
        start = end;
    }
    if start < s.len() {
        out.push(s.get(start..).unwrap_or(""));
    }
    out
}

/// The lines of source code, as editors, compilers and git count them: only `\n` ends one, a form feed or U+2028 does not.
/// Without `keepends` the `\r` before the `\n` goes too.
pub fn code_lines(s: &str, keepends: bool) -> Vec<&str> {
    let cut = |l: &'_ str| -> usize { if keepends { l.len() } else { l.strip_suffix('\n').map_or(l.len(), |x| x.strip_suffix('\r').unwrap_or(x).len()) } };
    s.split_inclusive('\n').map(|l| l.get(..cut(l)).unwrap_or("")).collect()
}

/// `s.casefold()`: per-character lower case, except the 297 code points of Python's table.
pub fn casefold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match CASEFOLD.binary_search_by(|(k, _)| k.cmp(&c)) {
            Ok(i) => out.push_str(CASEFOLD.get(i).map_or("", |(_, v)| *v)),
            Err(_) => out.extend(c.to_lowercase()),
        }
    }
    out
}

fn in_ranges(t: &[(u32, u32)], c: char) -> bool {
    let cp = c as u32;
    t.binary_search_by(|(a, b)| {
        if *b < cp {
            std::cmp::Ordering::Less
        } else if *a > cp {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

/// `c.isprintable()` (Python tables, Unicode 15.0).
pub fn is_printable(c: char) -> bool {
    !in_ranges(NONPRINT, c)
}

/// `repr(s)`.
pub fn repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c == '\x7f' => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if !is_printable(c) => {
                let cp = c as u32;
                if cp < 0x100 {
                    out.push_str(&format!("\\x{cp:02x}"));
                } else if cp < 0x10000 {
                    out.push_str(&format!("\\u{cp:04x}"));
                } else {
                    out.push_str(&format!("\\U{cp:08x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's rule for `_` in a number: only single underscores between two digits. Returns the text without them.
fn drop_underscores(s: &str, is_digit: impl Fn(char) -> bool) -> Option<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, c) in cs.iter().enumerate() {
        if *c == '_' {
            let prev = i.checked_sub(1).and_then(|j| cs.get(j)).copied();
            let next = cs.get(i + 1).copied();
            if !(prev.is_some_and(&is_digit) && next.is_some_and(&is_digit)) {
                return None;
            }
            continue;
        }
        out.push(*c);
    }
    Some(out)
}

/// Value of an ASCII or fullwidth digit.
fn digit(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        '\u{ff10}'..='\u{ff19}' => Some(c as u32 - 0xff10),
        _ => None,
    }
}

/// `int(s)`: outer spaces, sign, ASCII and fullwidth digits, `_` between digits. `None` = ValueError.
/// Digits of other scripts are refused (a case that shows one becomes an exception line).
pub fn py_int(s: &str) -> Option<i64> {
    let t = strip(s);
    let (neg, body) = match t.chars().next() {
        Some('-') => (true, t.get(1..)?),
        Some('+') => (false, t.get(1..)?),
        _ => (false, t),
    };
    let body = drop_underscores(body, |c| digit(c).is_some())?;
    if body.is_empty() {
        return None;
    }
    let mut v: i64 = 0;
    for c in body.chars() {
        v = v.checked_mul(10)?.checked_add(i64::from(digit(c)?))?;
    }
    Some(if neg { -v } else { v })
}

/// `float(s)`: Rust's parser (accepts `nan`, `inf`, `.5`, `5.`) plus outer spaces and `_`.
pub fn py_float(s: &str) -> Option<f64> {
    let t = strip(s);
    let body = drop_underscores(t, |c| c.is_ascii_digit())?;
    let ascii: String = body.chars().map(|c| digit(c).map_or(c, |d| char::from(b'0' + d as u8))).collect();
    ascii.parse::<f64>().ok()
}

/// `repr(x)` of a float: shortest round-trip digits, `.0` when integral, exponent form
/// outside 1e-4 ≤ |x| < 1e16. `inf`, `-inf`, `nan` as Python prints them in text.
pub fn py_str_f64(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    float_repr(x)
}

/// Finite float repr (shared with `pyjson`).
pub(crate) fn float_repr(x: f64) -> String {
    let e = format!("{:e}", x.abs()); // "d.ddde-N" or "de5"
    let (mant, exp) = e.split_once('e').unwrap_or((e.as_str(), "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let sign = if x.is_sign_negative() { "-" } else { "" };
    let body = if (-4..16).contains(&exp) {
        let nd = digits.len() as i32;
        if exp >= 0 {
            let int_len = (exp + 1) as usize;
            if digits.len() <= int_len {
                format!("{}{}.0", digits, "0".repeat(int_len - digits.len()))
            } else {
                let (a, b) = digits.split_at(int_len);
                format!("{a}.{b}")
            }
        } else {
            let _ = nd;
            format!("0.{}{}", "0".repeat((-exp - 1) as usize), digits)
        }
    } else {
        let m = if digits.len() > 1 {
            let (a, b) = digits.split_at(1);
            format!("{a}.{b}")
        } else {
            digits.clone()
        };
        format!("{}e{}{:02}", m, if exp < 0 { '-' } else { '+' }, exp.abs())
    };
    format!("{sign}{body}")
}

/// `str(b)` of a bool.
pub fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}

/// `unicodedata.normalize("NFC", s)`.
pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// `unicodedata.normalize("NFKC", s)`.
pub fn nfkc(s: &str) -> String {
    s.nfkc().collect()
}

/// `unicodedata.normalize("NFD", s)`.
pub fn nfd(s: &str) -> String {
    s.nfd().collect()
}

/// `unicodedata.normalize("NFKD", s)`.
pub fn nfkd(s: &str) -> String {
    s.nfkd().collect()
}

/// `unicodedata.combining(c)`: canonical combining class.
pub fn combining(c: char) -> u8 {
    unicode_normalization::char::canonical_combining_class(c)
}

/// `unicodedata.east_asian_width(c) in ("W", "F")`, the only use in the tree (Python tables).
pub fn east_asian_wide(c: char) -> bool {
    in_ranges(WIDE, c)
}

/// Display width in terminal cells (`unicode-width`; no Python counterpart in the standard library).
pub fn width(s: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_slices() {
        assert_eq!(len("日本a"), 3);
        assert_eq!(slice("日本語abc", 1, Some(4)), "本語a");
        assert_eq!(slice("日本語abc", -2, None), "bc");
        assert_eq!(slice("abc", 5, None), "");
        assert_eq!(char_col("日本a", "日本".len()), 2);
    }

    #[test]
    fn spaces_and_lines() {
        // probe: strip 'x' 'x' 'x' '\u200bx'
        assert_eq!(strip("\x1cx\x1f"), "x");
        assert_eq!(strip("\u{3000}x\u{85}"), "x");
        assert_eq!(strip("\u{200b}x "), "\u{200b}x");
        assert_eq!(split_ws(" a\x1db  c "), vec!["a", "b", "c"]);
        // probe: lines ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'] on "a\nb\rc\r\nd\x0be\x0cf\x1cg\u2028h"
        assert_eq!(
            splitlines("a\nb\rc\r\nd\x0be\x0cf\x1cg\u{2028}h", false),
            vec!["a", "b", "c", "d", "e", "f", "g", "h"]
        );
        assert_eq!(splitlines("a\r\nb\n", true), vec!["a\r\n", "b\n"]);
        assert_eq!(splitlines("", false), Vec::<&str>::new());
    }

    #[test]
    fn casefold_and_repr() {
        // probe: casefold vs lower: ss ß; 'ǆ'
        assert_eq!(casefold("Straße"), "strasse");
        assert_eq!(casefold("ß"), "ss");
        assert_eq!(casefold("ǅ"), "ǆ");
        // probe repr_s: "a'b" 'a"b' 'a\'"b' 'é\n\x7f\u200b\u3000\ue000\xad\x85' '\\'
        assert_eq!(repr("a'b"), "\"a'b\"");
        assert_eq!(repr("a\"b"), "'a\"b'");
        assert_eq!(repr("a'\"b"), "'a\\'\"b'");
        assert_eq!(repr("é\n\x7f\u{200b}\u{3000}\u{e000}\u{ad}\u{85}"), "'é\\n\\x7f\\u200b\\u3000\\ue000\\xad\\x85'");
        assert_eq!(repr("\\"), "'\\\\'");
    }

    #[test]
    fn numbers_from_text() {
        assert_eq!(py_int(" １２ "), Some(12));
        assert_eq!(py_int("1_000"), Some(1000));
        assert_eq!(py_int("+5"), Some(5));
        assert_eq!(py_int("1__0"), None);
        assert_eq!(py_int("_1"), None);
        assert_eq!(py_int("٣"), None); // other script: refused
        assert_eq!(py_float(" 1_0.5 "), Some(10.5));
        assert_eq!(py_float(".5"), Some(0.5));
        assert!(py_float("nan").is_some_and(f64::is_nan));
        // probe repr: ['1.0', '1e+16', '1000000000000000.0', '1e-05', '0.0001', '1.5e+300', '123456789.125',
        //              '1e-07', '1e+21', '1e+22']
        let got: Vec<String> = [1.0, 1e16, 1e15, 1e-5, 1e-4, 1.5e300, 123456789.125, 1e-7, 1e21, 1e22]
            .iter()
            .map(|x| py_str_f64(*x))
            .collect();
        assert_eq!(
            got,
            ["1.0", "1e+16", "1000000000000000.0", "1e-05", "0.0001", "1.5e+300", "123456789.125", "1e-07", "1e+21", "1e+22"]
        );
        assert_eq!(py_str_f64(-0.0), "-0.0");
        assert_eq!(py_str_f64(0.1), "0.1");
    }

    #[test]
    fn unicode_wrappers() {
        assert_eq!(nfc("e\u{301}"), "é");
        assert_eq!(nfd("é"), "e\u{301}");
        assert_eq!(combining('\u{301}'), 230);
        assert!(east_asian_wide('日'));
        assert!(east_asian_wide('Ａ'));
        assert!(!east_asian_wide('a'));
        assert_eq!(width("日a"), 3);
    }
}
