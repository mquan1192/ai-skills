//! Folding, term list, allow list and built-in patterns of `scan_terms`.
//!
//! No pattern uses look-around: `qlib::re` would then pick a back-tracking engine whose step limit reads as "no
//! match", and a privacy gate must not have that branch. A Python look-behind `(?<!X)` is one consumed character
//! `[^X]` (or the start of the text, `Pattern::head`), a look-ahead is one consumed character after the capture group. The group is
//! the match; a search that goes on after a match starts one character before its end, so the spans are Python's.

use qlib::err::QErr;
use qlib::re::{Match, Re, flags};
use qlib::text;
use std::path::Path;

/// `fold`: NFKC (full-width letters become ASCII) and case folding.
pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    text::nfkc(&text::casefold(&text::nfkc(s)))
}

/// One term or one built-in pattern.
pub struct Matcher {
    /// The word as listed (only `--show-terms` prints it) or the built-in label.
    pub word: String,
    /// `term#<n>` or the built-in label.
    pub label: String,
    /// Used on commit messages, authors, tags and ref names too.
    pub in_metadata: bool,
    rx: Pattern,
}

/// A pattern in two parts: `head` at the start of the text, `rest` anywhere with the character before it consumed.
struct Pattern {
    head: Option<Re>,
    rest: Re,
}

/// One form of a built-in pattern.
struct Form {
    /// Characters (inside of a class) that must not stand before the match; empty = anything may.
    behind: &'static str,
    body: &'static str,
    /// What must follow, as consumed text; empty = anything may.
    ahead: &'static str,
}

const fn form(behind: &'static str, body: &'static str, ahead: &'static str) -> Form {
    Form { behind, body, ahead }
}

const NOT_ALNUM_NEXT: &str = r"(?:\Z|[^a-z0-9])";

/// `(label, forms, in metadata)`. The patterns run on folded text (lower case).
const BUILTIN: [(&str, &[Form], bool); 7] = [
    (
        "<session-id>",
        &[form("", r"local[_][0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", "")],
        true,
    ),
    ("<abs-path>", &[form("a-z0-9", r"[a-z]:\\", ""), form(r"\w.", r"/(?:users|home)/", "")], true),
    // not in commit messages, authors and tags: trailers carry addresses by design
    ("<email>", &[form("", r"[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,}", "")], false),
    (
        "<private-ip>",
        &[form(
            r"\w.",
            r"(?:10\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])|192\.168)\.\d{1,3}\.\d{1,3}",
            r"(?:\Z|[^\d.]|\.(?:\Z|\D))",
        )],
        true,
    ),
    ("<unc-path>", &[form(r"\\\w", r"\\\\[a-z0-9][a-z0-9._-]+\\[a-z0-9$._-]{2,}", "")], true),
    (
        "<internal-host>",
        &[form(
            r"\w.-",
            r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)*\.(?:local|lan|internal)",
            r"(?:\Z|[^\w.(-])",
        )],
        true,
    ),
    (
        "<secret>",
        &[
            form("a-z0-9", r"(?:akia|asia)[a-z0-9]{16}", NOT_ALNUM_NEXT), // cloud access key id
            form("a-z0-9_", r"gh[pousr]_[a-z0-9]{36}", NOT_ALNUM_NEXT),   // code-hosting token
            form("a-z0-9_", r"github_pat_[a-z0-9_]{22,}", ""),            // code-hosting fine-grained token
            form("a-z0-9", r"xox[abprs]-[a-z0-9-]{10,}", ""),             // chat-bot token
            form(r"\w-", r"sk-(?:ant-|proj-)?[a-z0-9_-]{20,}", ""),       // API key with an sk- prefix
            form("a-z0-9_-", r"aiza[0-9a-z_-]{35}", ""),                  // cloud API key
            form("", r"-{5}begin (?:[a-z0-9]+ )*private key-{5}", ""),    // private-key header
            form(r"\w-", r"eyj[a-z0-9_-]{10,}\.eyj[a-z0-9_-]{10,}\.[a-z0-9_-]{10,}", ""), // JSON web token
        ],
        true,
    ),
];

pub const BUILTIN_COUNT: usize = BUILTIN.len();

/// Python's IGNORECASE holds `i` and the dotless `\u{131}` equal, also in the range `a-z`; the `regex` crate does
/// not. Every other pair of `re._casefix` is gone after `fold`. Written into the pattern: `i` → `[i\u{131}]`,
/// `a-z` → `a-z\u{131}`.
fn dotless_i(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut in_class = false;
    let mut escaped = false;
    for c in pattern.chars() {
        if escaped {
            escaped = false;
            out.push(c);
            continue;
        }
        match c {
            '\\' => escaped = true,
            '[' => in_class = true,
            ']' => in_class = false,
            _ => {}
        }
        match (c, in_class) {
            ('i' | '\u{131}', false) => out.push_str("[i\u{131}]"),
            ('i' | '\u{131}', true) => out.push_str("i\u{131}"),
            ('z', true) if out.ends_with("a-") => out.push_str("z\u{131}"),
            _ => out.push(c),
        }
    }
    out
}

impl Pattern {
    /// The Python alternation of `forms`: the leftmost match and the order of the forms are Python's.
    fn new(forms: &[(String, String, String)]) -> Result<Pattern, QErr> {
        let looks_behind = forms.iter().any(|(behind, _, _)| !behind.is_empty());
        let join = |with_neighbour: bool| -> String {
            let alts: Vec<String> = forms
                .iter()
                .map(|(behind, body, ahead)| {
                    let before = match (with_neighbour, behind.is_empty()) {
                        (false, _) => String::new(),
                        (true, true) => r"[\s\S]".to_owned(),
                        (true, false) => format!("[^{behind}]"),
                    };
                    format!("{before}({body}){ahead}")
                })
                .collect();
            alts.join("|")
        };
        let re = |p: &str| Re::new(&dotless_i(p), flags::I);
        Ok(Pattern {
            head: if looks_behind { Some(re(&format!(r"\A(?:{})", join(false)))?) } else { None },
            rest: re(&join(looks_behind))?,
        })
    }

    /// Span of the leftmost match that starts at or after `pos`.
    fn find(&self, text: &str, pos: usize) -> Result<Option<(usize, usize)>, QErr> {
        let Some(head) = &self.head else {
            return self.rest.try_search_at(text, pos)?.map(|m| body_span(&m)).transpose();
        };
        if pos == 0
            && let Some(m) = head.try_search_at(text, 0)?
        {
            return body_span(&m).map(Some);
        }
        // one character back: the neighbour that the pattern consumes
        let from = text.get(..pos).and_then(|s| s.char_indices().next_back()).map_or(0, |(i, _)| i);
        self.rest.try_search_at(text, from)?.map(|m| body_span(&m)).transpose()
    }
}

pub fn builtin() -> Result<Vec<Matcher>, QErr> {
    BUILTIN
        .iter()
        .map(|(label, forms, in_metadata)| {
            Ok(Matcher {
                word: (*label).to_owned(),
                label: (*label).to_owned(),
                in_metadata: *in_metadata,
                rx: Pattern::new(
                    &forms.iter().map(|f| (f.behind.into(), f.body.into(), f.ahead.into())).collect::<Vec<_>>(),
                )?,
            })
        })
        .collect()
}

/// The capture group that took part: the match without the consumed neighbours.
fn body_span(m: &Match<'_>) -> Result<(usize, usize), QErr> {
    let span = (1..=m.groups_len()).find_map(|i| m.group_span(i));
    span.ok_or_else(|| QErr::failed("scan_terms: internal error in the matching"))
}

impl Matcher {
    /// Does it occur in the folded text? An engine error is an error, never "no".
    pub fn found_in(&self, folded: &str) -> Result<bool, QErr> {
        Ok(self.rx.find(folded, 0)?.is_some())
    }

    /// The same for the text of a built program: a term of up to three ASCII characters counts only where no letter
    /// or digit touches it. Machine code next to a text is read as letters, and three of them match by chance.
    pub fn found_in_program(&self, folded: &str) -> Result<bool, QErr> {
        if self.word.len() > 3 {
            return self.found_in(folded);
        }
        let mut pos = 0;
        while let Some((a, b)) = self.rx.find(folded, pos)? {
            let before = folded.get(..a).and_then(|s| s.chars().next_back());
            let after = folded.get(b..).and_then(|s| s.chars().next());
            if ![before, after].into_iter().flatten().any(char::is_alphanumeric) {
                return Ok(true);
            }
            pos = b.max(pos + 1);
        }
        Ok(false)
    }

    /// `rx.sub(label, folded)`.
    pub fn mask(&self, folded: &str) -> Result<String, QErr> {
        let mut out = String::with_capacity(folded.len());
        let mut last = 0;
        while let Some((a, b)) = self.rx.find(folded, last)? {
            if a < last || b <= a {
                return Err(QErr::failed("scan_terms: internal error in the masking"));
            }
            out.push_str(folded.get(last..a).unwrap_or_default());
            out.push_str(&self.label);
            last = b;
        }
        out.push_str(folded.get(last..).unwrap_or_default());
        Ok(out)
    }
}

/// Bytes as `decode("utf-8-sig", "replace")`.
pub fn decode_sig(b: &[u8]) -> String {
    String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).into_owned()
}

/// The matchers of a term list; the order gives the number of `term#<n>`.
pub fn load_terms(path: &Path) -> Result<Vec<Matcher>, QErr> {
    let content = std::fs::read(path).map_err(|_| QErr::usage("scan_terms: cannot read the term list"))?;
    let content = decode_sig(&content);
    let mut terms: Vec<Matcher> = Vec::new();
    for raw in text::splitlines(&content, false) {
        let line = text::nfc(text::strip(raw));
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let whole = line.strip_prefix('=').map(text::strip);
        let word = whole.unwrap_or(&line);
        if word.is_empty() {
            continue;
        }
        let label = format!("term#{}", terms.len() + 1);
        // never the engine's own message: it quotes the pattern, that is the word
        let bad = || QErr::usage(format!("scan_terms: {label} cannot be used as a pattern"));
        let folded = fold(word);
        if folded.is_empty() {
            return Err(bad());
        }
        let body = qlib::re::escape(&folded);
        let form = if whole.is_some() {
            (r"\w".to_owned(), body, r"(?:\Z|\W)".to_owned())
        } else {
            (String::new(), body, String::new())
        };
        let rx = Pattern::new(&[form]).map_err(|_| bad())?;
        terms.push(Matcher { word: word.to_owned(), label, in_metadata: true, rx });
    }
    Ok(terms)
}

/// `(label, location glob)` of an allow list; every line needs a reason.
pub fn load_allow(path: &Path) -> Result<Vec<(String, Glob)>, QErr> {
    let content = std::fs::read(path).map_err(|_| QErr::usage("scan_terms: cannot read the allow list"))?;
    let content = decode_sig(&content);
    let mut rules = Vec::new();
    for (i, raw) in text::splitlines(&content, false).into_iter().enumerate() {
        let line = text::strip(raw);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = raw.split('\t').map(text::strip);
        match (parts.next(), parts.next(), parts.next()) {
            (Some(label), Some(glob), Some(reason)) if !label.is_empty() && !glob.is_empty() && !reason.is_empty() => {
                rules.push((label.to_owned(), Glob::new(glob)));
            }
            _ => {
                return Err(QErr::usage(format!(
                    "scan_terms: allow list line {}: need <label><TAB><location glob><TAB><reason>",
                    i + 1
                )));
            }
        }
    }
    Ok(rules)
}

enum Token {
    Star,
    Any,
    Lit(char),
    /// Negated, ranges.
    Set(bool, Vec<(char, char)>),
}

/// `fnmatch.fnmatchcase`, class rules included. Private, because `qlib::glob` hands a class to the `regex` crate as
/// it is: `[a--b]` is a set difference there, so such a glob could accept or skip more than Python does.
pub struct Glob(Vec<Token>);

impl Glob {
    pub fn new(pattern: &str) -> Glob {
        let p: Vec<char> = pattern.chars().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(&c) = p.get(i) {
            i += 1;
            match c {
                '*' if matches!(out.last(), Some(Token::Star)) => {}
                '*' => out.push(Token::Star),
                '?' => out.push(Token::Any),
                '[' => {
                    let mut j = i + usize::from(p.get(i) == Some(&'!'));
                    j += usize::from(p.get(j) == Some(&']'));
                    while p.get(j).is_some_and(|c| *c != ']') {
                        j += 1;
                    }
                    match p.get(i..j).filter(|_| j < p.len()) {
                        Some(inner) => {
                            out.push(class(inner));
                            i = j + 1;
                        }
                        None => out.push(Token::Lit('[')),
                    }
                }
                c => out.push(Token::Lit(c)),
            }
        }
        Glob(out)
    }

    pub fn matches(&self, name: &str) -> bool {
        let name: Vec<char> = name.chars().collect();
        let (mut t, mut n) = (0, 0);
        let mut back: Option<(usize, usize)> = None; // token after the last star, where its rest starts
        loop {
            match (self.0.get(t), name.get(n)) {
                (Some(Token::Star), _) => {
                    t += 1;
                    back = Some((t, n));
                    continue;
                }
                (None, None) => return true,
                (Some(token), Some(c)) if token.takes(*c) => {
                    t += 1;
                    n += 1;
                    continue;
                }
                _ => {}
            }
            match back {
                Some((bt, bn)) if bn < name.len() => {
                    back = Some((bt, bn + 1));
                    (t, n) = (bt, bn + 1);
                }
                _ => return false,
            }
        }
    }
}

impl Token {
    fn takes(&self, c: char) -> bool {
        match self {
            Token::Star => false,
            Token::Any => true,
            Token::Lit(l) => *l == c,
            Token::Set(negated, ranges) => ranges.iter().any(|(a, b)| (*a..=*b).contains(&c)) != *negated,
        }
    }
}

/// The text between `[` and `]`, as `fnmatch.translate` reads it: a `-` makes a range between its neighbours, a
/// range that runs backwards is dropped.
fn class(inner: &[char]) -> Token {
    let negated = inner.first() == Some(&'!');
    let mut chunks: Vec<Vec<char>> = Vec::new();
    let mut start = 0;
    let mut k = 1 + usize::from(negated);
    while let Some(at) = inner.get(k..).and_then(|r| r.iter().position(|c| *c == '-')).map(|p| p + k) {
        chunks.push(inner.get(start..at).unwrap_or_default().to_vec());
        start = at + 1;
        k = at + 3;
    }
    match (inner.get(start..).filter(|r| !r.is_empty()), chunks.last_mut()) {
        (Some(rest), _) => chunks.push(rest.to_vec()),
        (None, Some(last)) => last.push('-'),
        (None, None) => {}
    }
    for k in (1..chunks.len()).rev() {
        let (Some(a), Some(b)) = (chunks.get(k - 1), chunks.get(k)) else { continue };
        if a.last() > b.first() {
            let mut joined = a.get(..a.len().saturating_sub(1)).unwrap_or_default().to_vec();
            joined.extend(b.iter().skip(1));
            chunks.remove(k);
            if let Some(slot) = chunks.get_mut(k - 1) {
                *slot = joined;
            }
        }
    }
    let negated = chunks.first().and_then(|c| c.first()) == Some(&'!');
    let mut ranges: Vec<(char, char)> = Vec::new();
    for (k, chunk) in chunks.iter().enumerate() {
        let skip = usize::from(k == 0 && negated);
        ranges.extend(chunk.iter().skip(skip).map(|c| (*c, *c)));
        if let (Some(a), Some(b)) = (chunk.last(), chunks.get(k + 1).and_then(|n| n.first())) {
            ranges.push((*a, *b));
        }
    }
    Token::Set(negated, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(s: &str) -> Vec<String> {
        let folded = fold(s);
        builtin().unwrap().iter().filter(|m| m.found_in(&folded).unwrap()).map(|m| m.label.clone()).collect()
    }

    #[test]
    fn no_pattern_needs_the_backtracking_engine() {
        assert_eq!(builtin().unwrap().len(), BUILTIN_COUNT);
        assert!(builtin().unwrap().iter().all(|m| !m.rx.rest.is_fancy() && m.rx.head.as_ref().is_none_or(|h| !h.is_fancy())));
    }

    #[test]
    fn builtin_forms() {
        for (s, want) in [
            (format!("x {}4.5 y", "10.3."), "<private-ip>"),
            (format!("open http://build01{}/", ".lan"), "<internal-host>"),
            (format!("see C:{}a", '\\'), "<abs-path>"),
            (format!("/{}/someone/x", "home"), "<abs-path>"),
            (format!("copy {}srv{}share", "\\".repeat(2), '\\'), "<unc-path>"),
            (format!("a.b{}example.com", '@'), "<email>"),
            (format!("AK{}ABCDEFGHIJKLMNOP", "IA"), "<secret>"),
            (format!("sk-{}{}", "ant-", "x9".repeat(12)), "<secret>"),
            (format!("-----BEGIN {} KEY-----", "RSA PRIVATE"), "<secret>"),
            (format!("local{}{}", '_', "01234567-89ab-cdef-0123-456789abcdef"), "<session-id>"),
        ] {
            assert_eq!(labels(&s), vec![want.to_owned()], "{want}");
        }
        for s in [
            "server at 8.8.4.4",
            "build 10.0.19041.6456",
            "words.local.txt and settings.local.json",
            "threading.local()",
            "task-sk-list",
            "https://example.com/a",
        ] {
            assert!(labels(s).is_empty(), "{s}");
        }
    }

    #[test]
    fn dotless_i_is_equal_to_i() {
        // Python: re.search("[a-z]", "\u0131", re.I) matches
        assert_eq!(labels(&format!("open http://bu\u{131}ld01.{}nternal/", '\u{131}')), vec!["<internal-host>"]);
        assert_eq!(dotless_i(r"[a-z]i\."), "[a-z\u{131}][i\u{131}]\\.");
    }

    #[test]
    fn mask_spans() {
        let ip = |n: u8| format!("192.168.1.{n}");
        let m = &builtin().unwrap()[3];
        // two matches with one character between them: the neighbour is not lost
        assert_eq!(m.mask(&format!("{} {},{}", ip(1), ip(2), ip(3))).unwrap(), "<private-ip> <private-ip>,<private-ip>");
        assert_eq!(m.mask(&format!("{}.", ip(1))).unwrap(), "<private-ip>.");
        assert_eq!(m.mask("clean").unwrap(), "clean");
    }

    #[test]
    fn globs() {
        // expected values from Python's fnmatch.fnmatchcase
        for (p, n, want) in [
            ("README*.md", "README.en.md", true),
            ("a/*", "a/b/c", true),
            ("*.md", "a.md.txt", false),
            ("[!a]x", "bx", true),
            ("[!a]x", "ax", false),
            ("[a--b]", "a", false),
            ("[a--b]", "b", true),
            ("[z-a]", "z", false),
            ("[]-a]", "a", true),
            ("[a", "[a", true),
            ("*a*b", "xaxxb", true),
            ("*a?b", "xab", false),
            ("", "", true),
            ("*", "", true),
        ] {
            assert_eq!(Glob::new(p).matches(n), want, "{p} {n}");
        }
    }
}
