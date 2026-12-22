//! `release_binary_hits`: what must not be in a built binary (04-crate-contracts.md § 7).

use super::matchers::{Matcher, fold, load_terms};
use qlib::err::QErr;
use std::path::Path;

/// Lines per kind of path finding; more are counted in one last line.
const MAX_LINES: usize = 20;
/// How far a path is followed to see its shape (characters).
const LOOK: usize = 260;

/// The last slash is written `\x2f`: this file is scanned too.
const HOMES: [&[u8]; 3] = [b"/home\x2f", b"/Users\x2f", b"/root\x2f"];

/// One line per finding in the raw bytes of a built binary; empty = clean. No line shows the text that was found:
/// a term is `term#<n>`, a path is its kind and its byte offset.
///
/// - **Banned term**: the word list, matched as in a binary file of `scan-terms` (NFKC, case folding; the bytes as
///   UTF-8 and as UTF-16, both alignments). Strings of a Rust binary touch each other, so a whole-word term (`=abc`)
///   can hide between two of them; a plain term cannot.
/// - **Home folder**: every occurrence of `/home`, `/Users` or `/root` with a slash after it. The contract names the
///   first two; a build as root (cloud containers) leaves its cargo folder under the third.
/// - **Drive-letter path**: `[A-Za-z]:[\\/]` alone is also a random byte sequence of machine code and debug data
///   and the end of a sentence about paths. It counts when a path follows: a name (no space first) and then
///   either a separator and one more name character (`C:/a/b`, also with doubled backslashes), or no second part but
///   a name of 6 or more characters. `https://` never counts, because its next character is a separator. What stands
///   before the letter is not looked at: in a binary the string before it touches it.
///
/// Paths are looked for in 8-bit and in UTF-16LE text. `/rustc/<hash>/library/` is taken out first.
pub fn release_binary_hits(bytes: &[u8], terms_file: Option<&Path>) -> Result<Vec<String>, QErr> {
    let terms = terms_file.map(load_terms).transpose()?.unwrap_or_default();
    let mut out = term_lines(bytes, &terms)?;
    let mut drives = Vec::new();
    let mut homes = Vec::new();
    for (at, c) in bytes.iter().enumerate() {
        if *c == b'/' && [1, 2].iter().any(|w| HOMES.iter().any(|h| starts(bytes, at, *w, h))) {
            homes.push(at);
        }
        if c.is_ascii_alphabetic() && [1, 2].iter().any(|w| is_drive_path(bytes, at, *w)) {
            drives.push(at);
        }
    }
    path_lines(&mut out, "drive-letter path", &drives);
    path_lines(&mut out, "home folder path", &homes);
    Ok(out)
}

fn path_lines(out: &mut Vec<String>, what: &str, at: &[usize]) {
    out.extend(at.iter().take(MAX_LINES).map(|i| format!("<abs-path>: {what} at byte {i}")));
    if at.len() > MAX_LINES {
        out.push(format!("<abs-path>: {what}: {} more place(s)", at.len() - MAX_LINES));
    }
}

fn term_lines(bytes: &[u8], terms: &[Matcher]) -> Result<Vec<String>, QErr> {
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = vec![false; terms.len()];
    for view in super::binary_views(bytes) {
        let folded = without_rustc_paths(&fold(&view))?;
        for (slot, term) in found.iter_mut().zip(terms) {
            *slot = *slot || term.found_in(&folded)?;
        }
    }
    Ok(terms.iter().zip(found).filter(|(_, f)| *f).map(|(t, _)| format!("{}: listed term in the binary", t.label)).collect())
}

/// The standard library's own source prefix holds a hash, in which a short term could match by chance.
fn without_rustc_paths(folded: &str) -> Result<String, QErr> {
    let re = qlib::re::Re::new(r"/rustc/[0-9a-f]{40}/library/", 0)?;
    re.sub("/", folded, 0)
}

/// The ASCII character `i` of 8-bit (`width` 1) or UTF-16LE (`width` 2) text that starts at `at`.
fn ascii(b: &[u8], at: usize, width: usize, i: usize) -> Option<u8> {
    let p = at + i * width;
    b.get(p).copied().filter(|c| c.is_ascii() && (width == 1 || b.get(p + 1) == Some(&0)))
}

fn starts(b: &[u8], at: usize, width: usize, word: &[u8]) -> bool {
    word.iter().enumerate().all(|(i, c)| ascii(b, at, width, i) == Some(*c))
}

fn is_drive_path(b: &[u8], at: usize, width: usize) -> bool {
    let is_sep = |c: u8| c == b'\\' || c == b'/';
    if !ascii(b, at, width, 0).is_some_and(|c| c.is_ascii_alphabetic())
        || ascii(b, at, width, 1) != Some(b':')
        || !ascii(b, at, width, 2).is_some_and(is_sep)
    {
        return false;
    }
    let from = at + 3 * width;
    let raw = b.get(from..(from + LOOK * width).min(b.len())).unwrap_or_default();
    let tail = if width == 1 {
        String::from_utf8_lossy(raw).into_owned()
    } else {
        super::decode_utf16(raw, false)
    };
    // the first separator may be doubled when it is a backslash (escaped text)
    let tail = if ascii(b, at, width, 2) == Some(b'\\') { tail.strip_prefix('\\').unwrap_or(&tail) } else { &tail };
    let name_char = |c: char| c.is_alphanumeric() || "_.-~$()+@ ,&'!#%={}[]".contains(c);
    let name = tail.chars().take_while(|c| name_char(*c)).count();
    if name == 0 || tail.starts_with(' ') {
        return false;
    }
    let mut after = tail.chars().skip(name).skip_while(|c| *c == '\\' || *c == '/');
    let second = tail.chars().nth(name).is_some_and(|c| c == '\\' || c == '/') && after.next().is_some_and(name_char);
    second || name >= 6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(b: &[u8]) -> usize {
        release_binary_hits(b, None).unwrap().len()
    }

    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn drive_paths() {
        let back = |s: &str| s.replace('/', "\\");
        for s in [
            "C:/work/x.rs".to_owned(),
            back("C:/a/b"),
            back("D:/a/b").replace('\\', "\\\\"),
            back("errorC:/work/src/lib.rspanicked"),
            back("Z:/dữ liệu/x"),
            back("C:/toolchain"),
        ] {
            assert_eq!(hits(s.as_bytes()), 1, "{s}");
            assert_eq!(hits(&wide(&s)), 1, "wide {s}");
            assert_eq!(hits(&[&[1], wide(&s).as_slice()].concat()), 1, "odd {s}");
        }
        for s in
            ["https://example.com/a/b", "a drive letter such as C:/ or D:/", "x:/a", "C:/", "Q:/\u{1}\u{2}abcdefgh", "12:/a/b"]
        {
            assert_eq!(hits(s.as_bytes()), 0, "{s}");
        }
    }

    #[test]
    fn home_folders_and_rustc() {
        assert_eq!(hits(format!("x/{}/a", "home").as_bytes()), 1);
        assert_eq!(hits(&wide(&format!("/{}/", "Users"))), 1);
        assert_eq!(hits(format!("/rustc/{}/library/core/src/fmt/mod.rs", "0a".repeat(20)).as_bytes()), 0);
        assert_eq!(hits(format!("/{}/.cargo/registry/src/x.rs", "root").as_bytes()), 1);
        assert_eq!(hits(format!("GET /{}/list", "users").as_bytes()), 0);
    }

    #[test]
    fn many_places_are_counted() {
        let lines = release_binary_hits(format!("/{}/a ", "home").repeat(30).as_bytes(), None).unwrap();
        assert_eq!(lines.len(), 21);
        assert_eq!(lines.last().map(String::as_str), Some("<abs-path>: home folder path: 10 more place(s)"));
    }
}
