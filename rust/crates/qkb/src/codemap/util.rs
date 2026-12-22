//! Small Python-shaped helpers of `codemap`: slices that never fail, `\w`, and the decoding of source files.

use qlib::enc::shift_jis;
use qlib::re_static;

re_static!(WORD, r"\w");

/// `re.match(r"\w", c)`.
pub fn is_word(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_alphanumeric() || c == '_' } else { WORD.get().is_some_and(|r| r.is_match(c.encode_utf8(&mut [0; 4]))) }
}

/// `c.isalnum()`.
pub fn is_alnum(c: char) -> bool {
    c != '_' && is_word(c)
}

/// `s[a:b]` on byte offsets; empty when out of range.
pub fn sl(s: &str, a: usize, b: usize) -> &str {
    s.get(a..b.min(s.len())).unwrap_or("")
}

/// `s[a:]`.
pub fn from(s: &str, a: usize) -> &str {
    s.get(a..).unwrap_or("")
}

pub fn byte(s: &str, i: usize) -> Option<u8> {
    s.as_bytes().get(i).copied()
}

/// `re.sub(r"\s+", " ", s)`.
pub fn one_space(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.chars() {
        if qlib::text::is_space(c) {
            if !gap {
                out.push(' ');
            }
            gap = true;
        } else {
            out.push(c);
            gap = false;
        }
    }
    out
}

/// `data.decode("cp932")`; `None` = `UnicodeDecodeError`. Python also reads the lone bytes that Windows leaves open.
fn cp932(data: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(data.len() * 2);
    let mut it = data.iter().copied();
    while let Some(b) = it.next() {
        match b {
            0..=0x80 => out.push(char::from(b)),
            0xa0 => out.push('\u{f8f0}'),
            0xa1..=0xdf => out.push_str(&shift_jis(&[b])?),
            0xfd..=0xff => out.push(char::from_u32(0xf8f1 + u32::from(b - 0xfd))?),
            _ => out.push_str(&shift_jis(&[b, it.next()?])?),
        }
    }
    Some(out)
}

/// The text of a source file with `\n` line ends, and the encoding that fits: UTF-8, else cp932, else Latin-1.
pub fn decode(data: &[u8]) -> (Option<String>, &'static str) {
    if data.get(..data.len().min(8192)).is_some_and(|h| h.contains(&0)) {
        return (None, "binary");
    }
    let (text, enc) = match std::str::from_utf8(data) {
        Ok(s) => (s.strip_prefix('\u{feff}').unwrap_or(s).to_owned(), "utf-8-sig"),
        Err(_) => match cp932(data) {
            Some(s) => (s, "cp932"),
            None => (data.iter().map(|b| char::from(*b)).collect(), "latin-1"),
        },
    };
    (Some(text.replace("\r\n", "\n")), enc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodings() {
        assert_eq!(decode(b"\xef\xbb\xbfa\r\nb\r"), (Some("a\nb\r".into()), "utf-8-sig"));
        // Python: "日本語ｱ①".encode("cp932"); b"\xf0\x40\xf9\xfc\x80" has user-defined characters
        assert_eq!(decode(b"\x93\xfa\x96\x7b\x8c\xea\xb1\x87\x40"), (Some("日本語ｱ①".into()), "cp932"));
        assert_eq!(decode(b"\xf0\x40\xf9\xfc\x80"), (Some("\u{e000}\u{e757}\u{80}".into()), "cp932"));
        assert_eq!(decode(b"caf\xe9"), (Some("café".into()), "latin-1"));
        assert_eq!(decode(b"a\0b"), (None, "binary"));
    }
}
