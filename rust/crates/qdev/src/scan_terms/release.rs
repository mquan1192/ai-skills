//! `release_binary_hits`: what must not be in a built binary.

use super::matchers::{Glob, Matcher, fold, load_terms};
use qlib::err::QErr;
use std::path::Path;

/// Lines per kind of path finding; more are counted in one last line.
const MAX_LINES: usize = 20;
/// Shorter text between bytes that are no text is machine code or a number table that looks like letters.
const MIN_RUN: usize = 8;
/// How far a path is followed to see its shape (characters).
const LOOK: usize = 260;

/// The last slash is written `\x2f`: this file is scanned too.
const HOMES: [&[u8]; 3] = [b"/home\x2f", b"/Users\x2f", b"/root\x2f"];

/// One line per finding in the raw bytes of a built binary; empty = clean. No line shows the text that was found:
/// a term is `term#<n>`, a path is its kind and its byte offset.
///
/// - **Banned term**: the word list (NFKC, case folding), looked for in the readable text of the program: runs of at
///   least 8 characters, as UTF-8 and as UTF-16 (both alignments; there the run is at least half ASCII, or only its
///   ASCII stretches count, because machine code read as UTF-16 looks like Chinese). A term of up to three ASCII
///   characters counts only as a whole word: it turns up in machine code by chance.
///   Strings of a Rust binary touch each other, so a whole-word term (`=abc`) can hide between two of them, and a
///   plain term can come from the end of one and the start of the next: the owner accepts such a place in the allow
///   list, with the file name of the program as its location.
/// - **Home folder**: every occurrence of `/home`, `/Users` or `/root` with a slash after it. The contract names the
///   first two; a build as root (cloud containers) leaves its cargo folder under the third.
/// - **Drive-letter path**: `[A-Za-z]:[\\/]` alone is also a random byte sequence of machine code and debug data
///   and the end of a sentence about paths. It counts when a path follows: a name (no space first) and then
///   either a separator and one more name character (`C:/a/b`, also with doubled backslashes), or no second part but
///   a name of 6 or more characters. `https://` never counts, because its next character is a separator. What stands
///   before the letter is not looked at, because in a binary the string before it touches it, with one exception: a
///   Unix path list (`/usr/bin:/bin`). An escape of a pattern or a format (`: \s+`, `:\n{`) is no path either.
///
/// Paths are looked for in 8-bit and in UTF-16LE text. `/rustc/<hash>/library/` is taken out first.
pub fn release_binary_hits(bytes: &[u8], terms_file: Option<&Path>) -> Result<Vec<String>, QErr> {
    release_binary_scan(bytes, terms_file, "", &[])
}

/// The same for the program file `name`, without the terms that the allow list accepts there. Paths are never accepted.
pub fn release_binary_scan(
    bytes: &[u8],
    terms_file: Option<&Path>,
    name: &str,
    allow: &[(String, Glob)],
) -> Result<Vec<String>, QErr> {
    let terms = terms_file.map(load_terms).transpose()?.unwrap_or_default();
    let mut out = term_lines(bytes, &terms, name, allow)?;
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

fn term_lines(bytes: &[u8], terms: &[Matcher], name: &str, allow: &[(String, Glob)]) -> Result<Vec<String>, QErr> {
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = vec![false; terms.len()];
    for (i, view) in super::binary_views(bytes).iter().enumerate() {
        let folded = without_rustc_paths(&fold(&readable(view, i > 0)))?;
        for (slot, term) in found.iter_mut().zip(terms) {
            *slot = *slot || term.found_in_program(&folded)?;
        }
    }
    let accepted = |t: &Matcher| allow.iter().any(|(label, place)| *label == t.label && place.matches(name));
    let hits = terms.iter().zip(found).filter(|(t, f)| *f && !accepted(t));
    Ok(hits.map(|(t, _)| format!("{}: listed term in the binary", t.label)).collect())
}

/// The runs of text in one view of a program, one per line. `wide`: the view is the bytes read as UTF-16.
fn readable(view: &str, wide: bool) -> String {
    let mut out = String::new();
    for run in view.split(|c: char| c == char::REPLACEMENT_CHARACTER || (c.is_control() && !"\t\n\r".contains(c))) {
        let all = run.chars().count();
        if all >= MIN_RUN && (!wide || run.chars().filter(char::is_ascii).count() * 2 >= all) {
            out.push_str(run);
            out.push('\n');
        } else if all >= MIN_RUN {
            // UTF-16 text right after 8-bit text: only its ASCII stretches stand out from what looks like Chinese.
            for part in run.split(|c: char| !c.is_ascii()).filter(|p| p.len() >= MIN_RUN) {
                out.push_str(part);
                out.push('\n');
            }
        }
    }
    out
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
    if name == 0 || tail.starts_with([' ', '@']) || (ascii(b, at, width, 2) == Some(b'\\') && is_escape(tail)) {
        return false;
    }
    if ascii(b, at, width, 2) == Some(b'/') && in_path_list(b, at, width) {
        return false;
    }
    let mut after = tail.chars().skip(name).skip_while(|c| *c == '\\' || *c == '/');
    let second = tail.chars().nth(name).is_some_and(|c| c == '\\' || c == '/') && after.next().is_some_and(name_char);
    second || name >= 6
}

/// `s+`, `d+)`, `n{x}`: the rest of an escape such as `\s+`, not a folder name of one letter and a sign.
fn is_escape(tail: &str) -> bool {
    let mut c = tail.chars();
    c.next().is_some_and(|c| "nrtsSdDwWbB".contains(c)) && c.next().is_some_and(|c| "+*?{}()[]|\"'".contains(c))
}

/// The letter ends an absolute Unix path and the next path follows the colon: `/usr/local/bin:/bin`.
fn in_path_list(b: &[u8], at: usize, width: usize) -> bool {
    let mut i = at;
    while let Some(before) = i.checked_sub(width) {
        match ascii(b, before, width, 0) {
            Some(b'/') => return i < at,
            Some(c) if c.is_ascii_alphanumeric() || b"_.-".contains(&c) => i = before,
            _ => return false,
        }
    }
    false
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
        for s in [r"bench:\s+([\d,.]+) ns", r"- Failed:\s+(\d+), Passed:\s+(\d+)", r"Input files:\n{inputs}", "[^:/@]{0,80}:(x)"] {
            assert_eq!(hits(s.as_bytes()), 0, "{s}");
        }
        for s in ["/usr/local/bin:/bin:/usr/bin", "PATH=/sbin:/usr/sbin/x"] {
            assert_eq!(hits(s.as_bytes()), 0, "{s}");
            assert_eq!(hits(&wide(s)), 0, "wide {s}");
        }
        for s in [back("C:/s/project/x"), back("C:/new/project"), "bin C:/work/x".to_owned(), back("C:/d/e")] {
            assert_eq!(hits(s.as_bytes()), 1, "{s}");
        }
    }

    #[test]
    fn readable_text() {
        assert_eq!(readable("ab\u{1}pqr\u{0}long enough\u{fffd}xyz", false), "long enough\n");
        assert_eq!(readable("\u{8148}\u{8348}\u{8448}\u{8548}\u{8648}\u{8748}\u{8848}\u{8948}", true), "");
        assert_eq!(readable("dữ liệu đơn hàng", false), "dữ liệu đơn hàng\n");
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
