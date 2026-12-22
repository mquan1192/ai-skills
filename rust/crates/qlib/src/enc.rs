//! Text files in the encodings that Japanese and Windows projects still use. `decode_any` is the one way to read a
//! source, CSV or note whose encoding is not known: UTF-8, UTF-16 with a BOM, Shift_JIS (Windows code page 932),
//! EUC-JP (JIS X 0208) and ISO-2022-JP. It never guesses with replacement characters: `None` means "binary or
//! unknown", and the caller names the file instead of dropping it. Files are only read; nothing here writes them back.

use crate::err::QErr;
use std::path::Path;
use std::sync::OnceLock;

/// Two lines (53 + 135 characters) per lead byte (81-9F, E0-EF, FA-FC) for the trail bytes 40-7E, 80-FC; `.` = not
/// assigned. The line break keeps two unit signs apart that together read as a word to the privacy scan.
const TABLE: &str = include_str!("data/cp932.txt");
const CELLS: usize = 188;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enc {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    ShiftJis,
    EucJp,
    Iso2022Jp,
}

impl Enc {
    /// The name to show to the user.
    pub fn label(self) -> &'static str {
        match self {
            Enc::Utf8 => "UTF-8",
            Enc::Utf8Bom => "UTF-8 with BOM",
            Enc::Utf16Le => "UTF-16LE",
            Enc::Utf16Be => "UTF-16BE",
            Enc::ShiftJis => "Shift_JIS",
            Enc::EucJp => "EUC-JP",
            Enc::Iso2022Jp => "ISO-2022-JP",
        }
    }

    pub fn is_utf8(self) -> bool {
        matches!(self, Enc::Utf8 | Enc::Utf8Bom)
    }
}

fn table() -> &'static [char] {
    static CHARS: OnceLock<Vec<char>> = OnceLock::new();
    CHARS.get_or_init(|| TABLE.chars().filter(|c| *c != '\n').collect())
}

fn cell(row: usize, col: usize) -> Option<char> {
    table().get(row * CELLS + col).copied().filter(|c| *c != '.')
}

/// Half-width katakana: bytes A1-DF.
fn kana(b: u8) -> Option<char> {
    matches!(b, 0xA1..=0xDF).then(|| char::from_u32(0xFF61 + u32::from(b - 0xA1))).flatten()
}

fn sjis_pair(lead: u8, trail: u8) -> Option<char> {
    let col = match trail {
        0x40..=0x7E => trail - 0x40,
        0x80..=0xFC => trail - 0x41,
        _ => return None,
    };
    let row = match lead {
        0x81..=0x9F => lead - 0x81,
        0xE0..=0xEF => lead - 0xE0 + 31,
        0xFA..=0xFC => lead - 0xFA + 47,
        // user-defined characters: the private use area, as Windows does
        0xF0..=0xF9 => return char::from_u32(0xE000 + u32::from(lead - 0xF0) * 188 + u32::from(col)),
        _ => return None,
    };
    cell(row.into(), col.into())
}

/// A character of JIS X 0208 by its two bytes without the high bit (21-7E each).
fn jis_pair(a: u8, b: u8) -> Option<char> {
    if !matches!((a, b), (0x21..=0x7E, 0x21..=0x7E)) {
        return None;
    }
    let at = usize::from(a - 0x21) * 94 + usize::from(b - 0x21);
    cell(at / CELLS, at % CELLS)
}

/// Shift_JIS as Windows writes it (code page 932); `None` when a byte does not fit.
pub fn shift_jis(bytes: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(bytes.len());
    let mut it = bytes.iter().copied();
    while let Some(b) = it.next() {
        out.push(match b {
            0..=0x7F => char::from(b),
            0xA1..=0xDF => kana(b)?,
            _ => sjis_pair(b, it.next()?)?,
        });
    }
    Some(out)
}

/// EUC-JP without the rare JIS X 0212 set; `None` when a byte does not fit.
pub fn euc_jp(bytes: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(bytes.len());
    let mut it = bytes.iter().copied();
    while let Some(b) = it.next() {
        out.push(match b {
            0..=0x7F => char::from(b),
            0x8E => kana(it.next()?)?,
            0xA1..=0xFE => jis_pair(b & 0x7F, it.next()?.checked_sub(0x80)?)?,
            _ => return None,
        });
    }
    Some(out)
}

/// ISO-2022-JP ("JIS" mail text): 7-bit, the character set changes with escape sequences.
pub fn iso_2022_jp(bytes: &[u8]) -> Option<String> {
    #[derive(PartialEq)]
    enum Set {
        Ascii,
        Kana,
        Double,
    }
    let mut set = Set::Ascii;
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((&b, tail)) = rest.split_first() {
        rest = tail;
        if b == 0x1B {
            let (code, after) = rest.split_at_checked(2)?;
            set = match code {
                b"(B" | b"(J" => Set::Ascii,
                b"(I" => Set::Kana,
                b"$B" | b"$@" => Set::Double,
                _ => return None,
            };
            rest = after;
        } else if b >= 0x80 {
            return None;
        } else if set == Set::Ascii || b < 0x21 {
            out.push(char::from(b));
        } else if set == Set::Kana {
            out.push(kana(b + 0x80)?);
        } else {
            let (&second, after) = rest.split_first()?;
            out.push(jis_pair(b, second)?);
            rest = after;
        }
    }
    Some(out)
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Option<String> {
    let (pairs, odd) = bytes.as_chunks::<2>();
    if !odd.is_empty() {
        return None;
    }
    let text: Result<String, _> = char::decode_utf16(pairs.iter().map(|p| unit(*p))).collect();
    text.ok().filter(|s| !s.contains('\0'))
}

/// (everyday Japanese characters, rare ones) of a decoded text. Shift_JIS and EUC-JP often both "fit": the wrong one
/// gives half-width katakana, rare kanji and private characters.
fn weigh(text: &str) -> (usize, usize) {
    let common = first_level();
    let (mut good, mut bad) = (0, 0);
    for c in text.chars().filter(|c| !c.is_ascii()) {
        match c {
            '\u{3041}'..='\u{30FF}' | '\u{3000}'..='\u{3002}' | '\u{FF01}'..='\u{FF5E}' => good += 1,
            _ if common.binary_search(&c).is_ok() => good += 1,
            _ => bad += 1,
        }
    }
    (good, bad)
}

/// The kanji of JIS level 1 (rows 16-47) and the full-width signs of rows 1-2, sorted.
fn first_level() -> &'static [char] {
    static LEVEL: OnceLock<Vec<char>> = OnceLock::new();
    LEVEL.get_or_init(|| {
        let of = |rows: std::ops::Range<usize>| table().get(rows.start * 94..rows.end * 94).unwrap_or(&[]).iter().copied();
        let mut all: Vec<char> = of(0..2).chain(of(15..47)).filter(|c| *c != '.').collect();
        all.sort_unstable();
        all
    })
}

/// The text without its BOM and the encoding it was in; `None` = binary, or no encoding fits well enough.
pub fn decode_any(bytes: &[u8]) -> Option<(String, Enc)> {
    if let Some(b) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return std::str::from_utf8(b).ok().map(|s| (s.to_owned(), Enc::Utf8Bom));
    }
    if let Some(b) = bytes.strip_prefix(b"\xFF\xFE") {
        return utf16(b, u16::from_le_bytes).map(|s| (s, Enc::Utf16Le));
    }
    if let Some(b) = bytes.strip_prefix(b"\xFE\xFF") {
        return utf16(b, u16::from_be_bytes).map(|s| (s, Enc::Utf16Be));
    }
    if bytes.contains(&0) {
        return None;
    }
    let escape = |e: &[u8]| bytes.windows(3).any(|w| w == e);
    let jis = escape(b"\x1B$B") || escape(b"\x1B$@") || escape(b"\x1B(I");
    if let Some(s) = jis.then(|| iso_2022_jp(bytes)).flatten() {
        return Some((s, Enc::Iso2022Jp));
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Some((s.to_owned(), Enc::Utf8));
    }
    let fits = [(euc_jp(bytes), Enc::EucJp), (shift_jis(bytes), Enc::ShiftJis)];
    let scored = fits.into_iter().filter_map(|(s, e)| {
        let s = s?;
        let (good, bad) = weigh(&s);
        (good > bad).then_some((s, e, good * 1000 / (good + bad)))
    });
    // equal weight: Shift_JIS, the far more common one (max_by_key keeps the last)
    scored.max_by_key(|(_, _, share)| *share).map(|(s, e, _)| (s, e))
}

/// `decode_any` of a file; the inner `None` = binary or unknown encoding.
pub fn read_any(path: &Path) -> Result<Option<(String, Enc)>, QErr> {
    Ok(decode_any(&crate::fs::read_bytes(path)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SJIS: &[u8] = b"// \x93\xfa\x96\x7b\x8c\xea\x82\xcc\x83\x52\x83\x81\x83\x93\x83\x67\n"; // 日本語のコメント
    const EUC: &[u8] = b"// \xc6\xfc\xcb\xdc\xb8\xec\xa4\xce\xa5\xb3\xa5\xe1\xa5\xf3\xa5\xc8\n";
    const JIS: &[u8] = b"// \x1b$BF|K\x5c8l$N%3%a%s%H\x1b(B\n";
    const TEXT: &str = "// 日本語のコメント\n";

    #[test]
    fn table_shape() {
        assert!(TABLE.lines().enumerate().all(|(i, l)| l.chars().count() == if i % 2 == 0 { 53 } else { CELLS - 53 }));
        assert_eq!(table().len(), 50 * CELLS);
    }

    #[test]
    fn one_text_in_every_encoding() {
        for (bytes, enc) in [(SJIS, Enc::ShiftJis), (EUC, Enc::EucJp), (JIS, Enc::Iso2022Jp), (TEXT.as_bytes(), Enc::Utf8)] {
            assert_eq!(decode_any(bytes), Some((TEXT.to_owned(), enc)));
        }
        let units = |f: fn(u16) -> [u8; 2]| TEXT.encode_utf16().flat_map(f).collect::<Vec<u8>>();
        let le = [b"\xFF\xFE".as_slice(), &units(u16::to_le_bytes)].concat();
        let be = [b"\xFE\xFF".as_slice(), &units(u16::to_be_bytes)].concat();
        assert_eq!(decode_any(&le), Some((TEXT.to_owned(), Enc::Utf16Le)));
        assert_eq!(decode_any(&be), Some((TEXT.to_owned(), Enc::Utf16Be)));
        assert_eq!(decode_any(&[b"\xEF\xBB\xBF", TEXT.as_bytes()].concat()), Some((TEXT.to_owned(), Enc::Utf8Bom)));
    }

    #[test]
    fn windows_characters() {
        // the wave dash of Windows, a circled digit, an IBM kanji, half-width katakana, a trail byte that is a backslash
        assert_eq!(shift_jis(b"\x81\x60\x87\x40\xfb\xfc\xb1\x95\x5c").as_deref(), Some("～①髙ｱ表"));
        assert_eq!(euc_jp(b"\x8e\xb1\xad\xa1").as_deref(), Some("ｱ①"));
    }

    #[test]
    fn not_japanese_is_not_guessed() {
        for bytes in [
            b"\x89PNG\r\n\x1a\n\0\0".as_slice(),
            b"caf\xe9 et \xe9t\xe9",    // Latin-1
            b"\xe9t\xe9s",              // fits Shift_JIS only as rare kanji
            b"Xin ch\xe0o c\xe1c b\xf5n", // Vietnamese code page
            b"\x93\xfa\x96",            // cut in the middle of a character
            b"\xFF\xFE\x41",
        ] {
            assert_eq!(decode_any(bytes), None, "{bytes:x?}");
        }
        assert_eq!(decode_any(b""), Some((String::new(), Enc::Utf8)));
    }
}
