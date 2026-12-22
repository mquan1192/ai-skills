//! Python `re` on `regex` / `fancy-regex` (05-regex.md). All Q Kit code uses this module; nobody imports
//! `regex` or `fancy_regex` directly. Patterns are written in Python syntax and translated here (T-1…T-15);
//! the engine is chosen from the translated text (R-1). Iteration follows Python's empty-match rule (R-6).

use crate::err::QErr;
use std::sync::OnceLock;

/// Flags of `Re::new` (T-12). `PY_DOLLAR` is the T-2 opt-in: `$` also matches before a final `\n`.
pub mod flags {
    pub const I: u32 = 1;
    pub const S: u32 = 2;
    pub const M: u32 = 4;
    pub const X: u32 = 8;
    /// `re.UNICODE`: no effect (Python 3 default); accepted and dropped.
    pub const UNICODE: u32 = 16;
    /// T-2: Python `$` without `M` (end, or before a final `\n`). The porter writes `// T-2: …` at the site.
    pub const PY_DOLLAR: u32 = 32;
}

const WORD: &str = r"\p{L}\p{N}_";
const SPACE: &str = r"\s\x1c-\x1f";
/// Characters that `regex-syntax` accepts escaped (its meta set); other punctuation is written plain.
const RUST_META: &str = "\\.+*?()|[]{}^$#&-~";

enum Eng {
    Plain(regex::Regex),
    Fancy(fancy_regex::Regex),
}

type Spans = Vec<Option<(usize, usize)>>;

impl Eng {
    fn build(pat: &str, fancy: bool) -> Result<Eng, QErr> {
        if fancy {
            fancy_regex::Regex::new(pat).map(Eng::Fancy).map_err(|e| QErr::failed(format!("re.error: {e}")))
        } else {
            regex::Regex::new(pat).map(Eng::Plain).map_err(|e| QErr::failed(format!("re.error: {e}")))
        }
    }

    fn names(&self) -> Vec<Option<String>> {
        match self {
            Eng::Plain(r) => r.capture_names().map(|n| n.map(str::to_owned)).collect(),
            Eng::Fancy(r) => r.capture_names().map(|n| n.map(str::to_owned)).collect(),
        }
    }

    /// Captures of the leftmost match at or after `pos`; `Err` = back-tracking limit (R-4).
    fn caps_at(&self, text: &str, pos: usize) -> Result<Option<Spans>, QErr> {
        match self {
            Eng::Plain(r) => {
                Ok(r.captures_at(text, pos).map(|c| c.iter().map(|m| m.map(|m| (m.start(), m.end()))).collect()))
            }
            Eng::Fancy(r) => match r.captures_from_pos(text, pos) {
                Ok(Some(c)) => Ok(Some((0..c.len()).map(|i| c.get(i).map(|m| (m.start(), m.end()))).collect())),
                Ok(None) => Ok(None),
                Err(e) => Err(QErr::failed(format!("re: {e}"))),
            },
        }
    }
}

/// A compiled Python pattern.
pub struct Re {
    pattern: String,
    prefix: String,
    body: String,
    fancy: bool,
    search: Eng,
    names: Vec<Option<String>>,
    anchored: OnceLock<Option<Eng>>,
    full: OnceLock<Option<Eng>>,
}

/// One match: spans are byte offsets (R-10: print columns through `text::char_col`).
#[derive(Debug, Clone)]
pub struct Match<'a> {
    text: &'a str,
    spans: Spans,
    names: &'a [Option<String>],
}

impl<'a> Match<'a> {
    pub fn start(&self) -> usize {
        self.span().0
    }
    pub fn end(&self) -> usize {
        self.span().1
    }
    pub fn span(&self) -> (usize, usize) {
        self.spans.first().copied().flatten().unwrap_or((0, 0))
    }
    /// `m.group(0)`.
    pub fn as_str(&self) -> &'a str {
        self.group(0).unwrap_or("")
    }
    /// `m.group(i)`: `None` when the group did not take part (R-8).
    pub fn group(&self, i: usize) -> Option<&'a str> {
        let (a, b) = self.spans.get(i).copied().flatten()?;
        self.text.get(a..b)
    }
    /// `findall`'s view of a group: `""` when it did not take part (R-8).
    pub fn group_str(&self, i: usize) -> &'a str {
        self.group(i).unwrap_or("")
    }
    /// `m.group("name")`.
    pub fn name(&self, name: &str) -> Option<&'a str> {
        let i = self.names.iter().position(|n| n.as_deref() == Some(name))?;
        self.group(i)
    }
    /// Span of group `i`.
    pub fn group_span(&self, i: usize) -> Option<(usize, usize)> {
        self.spans.get(i).copied().flatten()
    }
    /// Number of groups (without group 0), as `len(m.groups())`.
    pub fn groups_len(&self) -> usize {
        self.spans.len().saturating_sub(1)
    }
    /// `m.groups()`.
    pub fn groups(&self) -> Vec<Option<&'a str>> {
        (1..self.spans.len()).map(|i| self.group(i)).collect()
    }
    /// `m.expand(template)` (R-11).
    pub fn expand(&self, template: &str) -> Result<String, QErr> {
        let t = Template::parse(template, self.names)?;
        Ok(t.apply(self))
    }
}

impl Re {
    /// Compile a Python pattern (R-1, T-1…T-12).
    pub fn new(pattern: &str, fl: u32) -> Result<Re, QErr> {
        let tr = translate(pattern, fl)?;
        let mut prefix = String::new();
        for (f, s) in [(flags::I, "i"), (flags::S, "s"), (flags::M, "m"), (flags::X, "x")] {
            if fl & f != 0 {
                prefix.push_str(s);
            }
        }
        let prefix = if prefix.is_empty() { prefix } else { format!("(?{prefix})") };
        let search = Eng::build(&format!("{prefix}{}", tr.text), tr.fancy)?;
        let names = search.names();
        Ok(Re {
            pattern: pattern.to_owned(),
            prefix,
            body: tr.text,
            fancy: tr.fancy,
            search,
            names,
            anchored: OnceLock::new(),
            full: OnceLock::new(),
        })
    }

    /// The Python pattern text as given.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// True when the pattern needed `fancy-regex` (R-1).
    pub fn is_fancy(&self) -> bool {
        self.fancy
    }

    /// Number of capture groups (`pattern.groups`).
    pub fn groups(&self) -> usize {
        self.names.len().saturating_sub(1)
    }

    fn wrapped<'s>(&'s self, cell: &'s OnceLock<Option<Eng>>, end: &str) -> Option<&'s Eng> {
        // Verbose mode: a newline before `)` keeps a trailing `# comment` from eating it.
        let nl = if self.prefix.contains('x') { "\n" } else { "" };
        cell.get_or_init(|| Eng::build(&format!("{}\\A(?:{}{nl}){end}", self.prefix, self.body), self.fancy).ok())
            .as_ref()
    }

    fn mk<'a>(&'a self, text: &'a str, spans: Spans) -> Match<'a> {
        Match { text, spans, names: &self.names }
    }

    /// `pattern.search(text)`; a back-tracking limit counts as no match (R-4).
    pub fn search<'a>(&'a self, text: &'a str) -> Option<Match<'a>> {
        self.try_search_at(text, 0).ok().flatten()
    }

    /// `pattern.search(text, pos)` (byte offset; `^` still means the start of `text`).
    pub fn search_at<'a>(&'a self, text: &'a str, pos: usize) -> Option<Match<'a>> {
        self.try_search_at(text, pos).ok().flatten()
    }

    /// `search` that reports the back-tracking limit as `Err` (R-4), for callers that log it.
    pub fn try_search_at<'a>(&'a self, text: &'a str, pos: usize) -> Result<Option<Match<'a>>, QErr> {
        Ok(self.search.caps_at(text, pos)?.map(|s| self.mk(text, s)))
    }

    /// `bool(pattern.search(text))`.
    pub fn is_match(&self, text: &str) -> bool {
        self.search(text).is_some()
    }

    /// `pattern.match(text)`: anchored at the start (T-13).
    pub fn match_start<'a>(&'a self, text: &'a str) -> Option<Match<'a>> {
        let e = self.wrapped(&self.anchored, "")?;
        e.caps_at(text, 0).ok().flatten().map(|s| self.mk(text, s))
    }

    /// `pattern.fullmatch(text)` (T-13).
    pub fn fullmatch<'a>(&'a self, text: &'a str) -> Option<Match<'a>> {
        let e = self.wrapped(&self.full, "\\z")?;
        e.caps_at(text, 0).ok().flatten().map(|s| self.mk(text, s))
    }

    /// `pattern.finditer(text)` with Python's empty-match rule (R-6).
    pub fn find_iter<'a>(&'a self, text: &'a str) -> Vec<Match<'a>> {
        let mut out = Vec::new();
        let mut pos = 0;
        let mut must_advance = false;
        while pos <= text.len() {
            let Some(m) = self.next_match(text, pos, must_advance) else { break };
            let (a, b) = m.span();
            must_advance = a == b;
            pos = b;
            out.push(m);
        }
        out
    }

    fn next_match<'a>(&'a self, text: &'a str, pos: usize, must_advance: bool) -> Option<Match<'a>> {
        let m = self.search_at(text, pos)?;
        if must_advance && m.start() == pos && m.end() == pos {
            let next = text.get(pos..)?.chars().next().map(|c| pos + c.len_utf8())?;
            return self.search_at(text, next);
        }
        Some(m)
    }

    /// `pattern.findall(text)` for a pattern with no group (whole matches) or one group (that group, `""` when it
    /// did not take part). With more groups use `findall_tuples` (R-8).
    pub fn findall<'a>(&'a self, text: &'a str) -> Vec<&'a str> {
        let g = if self.groups() == 0 { 0 } else { 1 };
        self.find_iter(text).iter().map(|m| m.group_str(g)).collect()
    }

    /// `pattern.findall(text)` for a pattern with two or more groups.
    pub fn findall_tuples<'a>(&'a self, text: &'a str) -> Vec<Vec<&'a str>> {
        self.find_iter(text).iter().map(|m| (1..=self.groups()).map(|i| m.group_str(i)).collect()).collect()
    }

    /// `pattern.sub(repl, text, count)` with a Python template (R-11, R-13; `count` 0 = all).
    pub fn sub(&self, repl: &str, text: &str, count: usize) -> Result<String, QErr> {
        Ok(self.subn(repl, text, count)?.0)
    }

    /// `pattern.subn(repl, text, count)`.
    pub fn subn(&self, repl: &str, text: &str, count: usize) -> Result<(String, usize), QErr> {
        let t = Template::parse(repl, &self.names)?;
        Ok(self.sub_with(text, count, |m| t.apply(m)))
    }

    /// `pattern.sub(function, text, count)` (R-12).
    pub fn sub_fn<F: FnMut(&Match<'_>) -> String>(&self, text: &str, count: usize, f: F) -> String {
        self.sub_with(text, count, f).0
    }

    fn sub_with<F: FnMut(&Match<'_>) -> String>(&self, text: &str, count: usize, mut f: F) -> (String, usize) {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        let mut n = 0;
        for m in self.find_iter(text) {
            if count != 0 && n == count {
                break;
            }
            out.push_str(text.get(last..m.start()).unwrap_or(""));
            out.push_str(&f(&m));
            last = m.end();
            n += 1;
        }
        out.push_str(text.get(last..).unwrap_or(""));
        (out, n)
    }

    /// `pattern.split(text, maxsplit)` (R-9): groups are part of the result; a group that did not take part
    /// gives `""` here (Python: `None`); `maxsplit` 0 = all.
    pub fn split<'a>(&'a self, text: &'a str, maxsplit: usize) -> Vec<&'a str> {
        let mut out = Vec::new();
        let mut last = 0;
        for (n, m) in self.find_iter(text).into_iter().enumerate() {
            if maxsplit != 0 && n == maxsplit {
                break;
            }
            out.push(text.get(last..m.start()).unwrap_or(""));
            for i in 1..=self.groups() {
                out.push(m.group_str(i));
            }
            last = m.end();
        }
        out.push(text.get(last..).unwrap_or(""));
        out
    }
}

/// `re.escape(s)`: Python's escape set, in Python syntax (translated by `Re::new` with the rest, § 6).
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for c in s.chars() {
        if "()[]{}?*+-|^$\\.&~# \t\n\r\x0b\x0c".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A pattern compiled on first use (R-2). Declare with `re_static!`.
pub struct StaticRe {
    pat: &'static str,
    flags: u32,
    cell: OnceLock<Result<Re, QErr>>,
}

impl StaticRe {
    pub const fn new(pat: &'static str, flags: u32) -> Self {
        Self { pat, flags, cell: OnceLock::new() }
    }
    /// The compiled pattern, or `Err` when it does not compile (R-3: `force_all` catches that in tests).
    pub fn try_get(&self) -> Result<&Re, &QErr> {
        self.cell.get_or_init(|| Re::new(self.pat, self.flags)).as_ref()
    }
    /// The compiled pattern; `None` when it does not compile (hooks stay silent).
    pub fn get(&self) -> Option<&Re> {
        self.try_get().ok()
    }
    pub fn pattern(&self) -> &'static str {
        self.pat
    }
}

/// `re_static!(NAME, r"pattern", flags)` → `static NAME: StaticRe` (R-2). Visibility may lead: `pub NAME`.
#[macro_export]
macro_rules! re_static {
    ($vis:vis $name:ident, $pat:expr) => {
        $vis static $name: $crate::re::StaticRe = $crate::re::StaticRe::new($pat, 0);
    };
    ($vis:vis $name:ident, $pat:expr, $flags:expr) => {
        $vis static $name: $crate::re::StaticRe = $crate::re::StaticRe::new($pat, $flags);
    };
}

/// Compile every listed static pattern; returns one line per pattern that fails (R-3). Each crate has one test
/// that lists its `re_static!` values and asserts this is empty.
pub fn force_all(list: &[&StaticRe]) -> Vec<String> {
    list.iter().filter_map(|r| r.try_get().err().map(|e| format!("{}: {}", r.pattern(), e.msg))).collect()
}

// ---- translation (§ 3) ----

struct Translated {
    text: String,
    fancy: bool,
}

fn push_hex(out: &mut String, cp: u32) {
    out.push_str(&format!("\\x{{{cp:x}}}"));
}

/// Read `n` hex digits starting at index `i`.
fn hex_at(cs: &[char], i: usize, n: usize) -> Option<u32> {
    let s: String = cs.get(i..i + n)?.iter().collect();
    if s.chars().all(|c| c.is_ascii_hexdigit()) { u32::from_str_radix(&s, 16).ok() } else { None }
}

/// An escape that means one character; `i` is the index of the letter after `\`. Returns (code point, chars
/// used from `i`).
fn char_escape(cs: &[char], i: usize) -> Option<(u32, usize)> {
    let c = *cs.get(i)?;
    match c {
        'x' => hex_at(cs, i + 1, 2).map(|v| (v, 3)),
        'u' => hex_at(cs, i + 1, 4).map(|v| (v, 5)),
        'U' => hex_at(cs, i + 1, 8).map(|v| (v, 9)),
        '0' => {
            let mut v = 0u32;
            let mut k = 1;
            while k < 3 && cs.get(i + k).is_some_and(|d| ('0'..='7').contains(d)) {
                v = v * 8 + cs.get(i + k).map_or(0, |d| *d as u32 - '0' as u32);
                k += 1;
            }
            Some((v, k))
        }
        'a' => Some((7, 1)),
        'f' => Some((12, 1)),
        'v' => Some((11, 1)),
        _ => None,
    }
}

/// Try to read a repetition `{n}`, `{n,}`, `{n,m}`, `{,m}` at `i` (which holds `{`). Returns the Rust text and
/// the index after `}`.
fn repetition(cs: &[char], i: usize) -> Option<(String, usize)> {
    let mut j = i + 1;
    let mut a = String::new();
    while let Some(c) = cs.get(j).filter(|c| c.is_ascii_digit()) {
        a.push(*c);
        j += 1;
    }
    let mut out = String::from("{");
    match cs.get(j) {
        Some('}') if !a.is_empty() => {
            out.push_str(&a);
        }
        Some(',') => {
            j += 1;
            let mut b = String::new();
            while let Some(c) = cs.get(j).filter(|c| c.is_ascii_digit()) {
                b.push(*c);
                j += 1;
            }
            if cs.get(j) != Some(&'}') || (a.is_empty() && b.is_empty()) {
                return None;
            }
            out.push_str(if a.is_empty() { "0" } else { &a }); // T-9
            out.push(',');
            out.push_str(&b);
        }
        _ => return None,
    }
    out.push('}');
    Some((out, j + 1))
}

/// Escape of one character after `\` that is not a class shorthand: shared by both contexts. `i` is the index
/// of `e`. Returns the index after the escape.
fn plain_escape(cs: &[char], i: usize, e: char, out: &mut String) -> Result<usize, QErr> {
    if let Some((cp, used)) = char_escape(cs, i) {
        push_hex(out, cp);
        return Ok(i + used);
    }
    if e.is_ascii_alphanumeric() {
        return Err(QErr::failed(format!("re.error: bad escape \\{e}")));
    }
    if e.is_whitespace() || e.is_control() {
        push_hex(out, e as u32); // T-10 (`\ `) and the escaped newlines of re.escape
    } else if RUST_META.contains(e) {
        out.push('\\');
        out.push(e);
    } else {
        out.push(e);
    }
    Ok(i + 1)
}

/// R-7: the pattern, or one of its groups, starts with `|`. An escaped `\(` and a `(` inside a class are plain characters.
fn empty_first_alternative(cs: &[char]) -> bool {
    if cs.first() == Some(&'|') {
        return true;
    }
    let mut i = 0;
    while let Some(c) = cs.get(i) {
        match c {
            '\\' => i += 1,
            '[' => {
                // `]` right after `[` or `[^` is a member of the class
                i += if cs.get(i + 1) == Some(&'^') { 2 } else { 1 };
                i += 1;
                while let Some(d) = cs.get(i).filter(|d| **d != ']') {
                    i += if *d == '\\' { 2 } else { 1 };
                }
            }
            '(' if cs.get(i + 1) == Some(&'|') => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

fn translate(p: &str, fl: u32) -> Result<Translated, QErr> {
    let cs: Vec<char> = p.chars().collect();
    let verbose = fl & flags::X != 0;
    let py_dollar = fl & flags::PY_DOLLAR != 0 && fl & flags::M == 0;
    if empty_first_alternative(&cs) {
        // R-7: an empty first alternative differs from Python; no such pattern is known.
        return Err(QErr::failed(format!("re: empty first alternative is not supported (R-7): {p}")));
    }
    let mut out = String::with_capacity(p.len() + 16);
    let mut fancy = false;
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        match c {
            '\\' => {
                let Some(&e) = cs.get(i + 1) else {
                    return Err(QErr::failed("re.error: bad escape (end of pattern)"));
                };
                match e {
                    'Z' => out.push_str(r"\z"), // T-1
                    'w' => out.push_str(&format!("[{WORD}]")), // T-3
                    'W' => out.push_str(&format!("[^{WORD}]")),
                    's' => out.push_str(&format!("[{SPACE}]")), // T-5
                    'S' => out.push_str(&format!("[^{SPACE}]")),
                    'd' | 'D' | 'b' | 'B' | 'A' | 'n' | 't' | 'r' => {
                        out.push('\\');
                        out.push(e);
                    }
                    '<' | '>' => out.push(e), // T-10
                    '1'..='9' => {
                        out.push('\\');
                        out.push(e);
                        if let Some(d) = cs.get(i + 2).filter(|d| d.is_ascii_digit()) {
                            out.push(*d);
                            i += 1;
                        }
                        fancy = true;
                    }
                    _ => {
                        i = plain_escape(&cs, i + 1, e, &mut out)?;
                        continue;
                    }
                }
                i += 2;
            }
            '[' => {
                i = class(&cs, i, &mut out)?;
            }
            '(' => {
                let rest: String = cs.get(i..(i + 4).min(cs.len())).map(|s| s.iter().collect()).unwrap_or_default();
                let close = cs.get(i..).and_then(|s| s.iter().position(|c| *c == ')')).map(|k| i + k);
                if rest.starts_with("(?P=") {
                    // T-11
                    let Some(end) = close else { return Err(QErr::failed("re.error: missing )")) };
                    let name: String = cs.get(i + 4..end).map(|s| s.iter().collect()).unwrap_or_default();
                    out.push_str(&format!("\\k<{name}>"));
                    fancy = true;
                    i = end + 1;
                    continue;
                }
                if rest.starts_with("(?#") {
                    i = close.map_or(cs.len(), |e| e + 1);
                    continue;
                }
                if ["(?=", "(?!", "(?<=", "(?<!", "(?>"].iter().any(|t| rest.starts_with(t)) {
                    fancy = true;
                }
                out.push('(');
                i += 1;
            }
            '{' => match repetition(&cs, i) {
                Some((rep, next)) => {
                    out.push_str(&rep);
                    i = next;
                    if cs.get(i) == Some(&'+') {
                        fancy = true; // possessive
                    }
                }
                None => {
                    out.push_str(r"\{"); // T-8
                    i += 1;
                }
            },
            '}' => {
                out.push_str(r"\}");
                i += 1;
            }
            '*' | '+' | '?' => {
                out.push(c);
                i += 1;
                if cs.get(i) == Some(&'+') {
                    fancy = true; // possessive (Python 3.11+)
                }
            }
            '$' if py_dollar => {
                out.push_str(r"(?=\n?\z)"); // T-2
                fancy = true;
                i += 1;
            }
            '#' if verbose => {
                while let Some(&d) = cs.get(i) {
                    out.push(d);
                    i += 1;
                    if d == '\n' {
                        break;
                    }
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    Ok(Translated { text: out, fancy })
}

/// Translate one character class starting at `cs[start] == '['`; returns the index after `]` (T-3, T-5, T-7).
fn class(cs: &[char], start: usize, out: &mut String) -> Result<usize, QErr> {
    let mut i = start + 1;
    out.push('[');
    if cs.get(i) == Some(&'^') {
        out.push('^');
        i += 1;
    }
    if cs.get(i) == Some(&']') {
        out.push_str(r"\]");
        i += 1;
    }
    // prev_atom: the last item was one character that a following `-x` turns into a range.
    let mut prev_atom = false;
    while let Some(&c) = cs.get(i) {
        match c {
            ']' => {
                out.push(']');
                return Ok(i + 1);
            }
            '\\' => {
                let Some(&e) = cs.get(i + 1) else { break };
                prev_atom = true;
                match e {
                    'w' => {
                        out.push_str(WORD);
                        prev_atom = false;
                    }
                    'W' => {
                        out.push_str(&format!("[^{WORD}]"));
                        prev_atom = false;
                    }
                    's' => {
                        out.push_str(SPACE);
                        prev_atom = false;
                    }
                    'S' => {
                        out.push_str(&format!("[^{SPACE}]"));
                        prev_atom = false;
                    }
                    'd' | 'D' => {
                        out.push('\\');
                        out.push(e);
                        prev_atom = false;
                    }
                    'n' | 't' | 'r' => {
                        out.push('\\');
                        out.push(e);
                    }
                    'b' => push_hex(out, 8),
                    '1'..='7' => {
                        // octal in a class: up to three digits
                        let mut v = 0u32;
                        let mut k = 0;
                        while k < 3 && cs.get(i + 1 + k).is_some_and(|d| ('0'..='7').contains(d)) {
                            v = v * 8 + cs.get(i + 1 + k).map_or(0, |d| *d as u32 - '0' as u32);
                            k += 1;
                        }
                        push_hex(out, v);
                        i += 1 + k;
                        continue;
                    }
                    _ => {
                        i = plain_escape(cs, i + 1, e, out)?;
                        continue;
                    }
                }
                i += 2;
            }
            '-' => {
                let next = cs.get(i + 1).copied();
                if prev_atom && next.is_some_and(|n| n != ']') {
                    out.push('-');
                    prev_atom = false;
                    i = class_one(cs, i + 1, out)?;
                } else {
                    out.push_str(r"\-");
                    i += 1;
                    prev_atom = true;
                }
            }
            '[' | '&' | '~' => {
                out.push('\\'); // T-7
                out.push(c);
                i += 1;
                prev_atom = true;
            }
            _ => {
                out.push(c);
                i += 1;
                prev_atom = true;
            }
        }
    }
    Err(QErr::failed("re.error: unterminated character set"))
}

/// One character of a class (the end of a range).
fn class_one(cs: &[char], i: usize, out: &mut String) -> Result<usize, QErr> {
    match cs.get(i) {
        Some('\\') => {
            let Some(&e) = cs.get(i + 1) else { return Err(QErr::failed("re.error: bad escape")) };
            match e {
                'n' | 't' | 'r' => {
                    out.push('\\');
                    out.push(e);
                    Ok(i + 2)
                }
                'b' => {
                    push_hex(out, 8);
                    Ok(i + 2)
                }
                _ => plain_escape(cs, i + 1, e, out),
            }
        }
        Some(c @ ('[' | '&' | '~')) => {
            out.push('\\');
            out.push(*c);
            Ok(i + 1)
        }
        Some(c) => {
            out.push(*c);
            Ok(i + 1)
        }
        None => Err(QErr::failed("re.error: unterminated character set")),
    }
}

// ---- replacement templates (§ 5) ----

enum Piece {
    Lit(String),
    Group(usize),
}

struct Template(Vec<Piece>);

fn oct(c: char) -> bool {
    ('0'..='7').contains(&c)
}

fn dval(c: char) -> u32 {
    c as u32 - '0' as u32
}

impl Template {
    fn parse(t: &str, names: &[Option<String>]) -> Result<Template, QErr> {
        let groups = names.len().saturating_sub(1);
        let cs: Vec<char> = t.chars().collect();
        let mut ps = Vec::new();
        let mut lit = String::new();
        let mut i = 0;
        let bad = |m: String| QErr::failed(format!("re.error: {m}"));
        while let Some(&c) = cs.get(i) {
            if c != '\\' {
                lit.push(c);
                i += 1;
                continue;
            }
            let Some(&e) = cs.get(i + 1) else { return Err(bad("bad escape (end of pattern)".into())) };
            i += 2;
            let mut group = None;
            match e {
                'g' => {
                    if cs.get(i) != Some(&'<') {
                        return Err(bad("missing <".into()));
                    }
                    let end = cs.get(i..).and_then(|s| s.iter().position(|c| *c == '>')).map(|k| i + k);
                    let Some(end) = end else { return Err(bad("missing >, unterminated name".into())) };
                    let name: String = cs.get(i + 1..end).map(|s| s.iter().collect()).unwrap_or_default();
                    i = end + 1;
                    let idx = match name.parse::<usize>() {
                        Ok(n) => n,
                        Err(_) => names
                            .iter()
                            .position(|n| n.as_deref() == Some(name.as_str()))
                            .ok_or_else(|| bad(format!("unknown group name '{name}'")))?,
                    };
                    group = Some(idx);
                }
                '0'..='9' => {
                    let d2 = cs.get(i).copied().filter(char::is_ascii_digit);
                    let d3 = cs.get(i + 1).copied().filter(char::is_ascii_digit);
                    if let (Some(b), Some(c3)) = (d2, d3)
                        && oct(e)
                        && oct(b)
                        && oct(c3)
                    {
                        let v = dval(e) * 64 + dval(b) * 8 + dval(c3);
                        lit.push(char::from_u32(v).ok_or_else(|| bad("octal escape out of range".into()))?);
                        i += 2;
                    } else if e == '0' {
                        let mut v = 0u32;
                        let mut k = 0;
                        while k < 2 && cs.get(i).is_some_and(|d| oct(*d)) {
                            v = v * 8 + cs.get(i).map_or(0, |d| dval(*d));
                            i += 1;
                            k += 1;
                        }
                        lit.push(char::from_u32(v).unwrap_or('\0'));
                    } else {
                        let mut n = dval(e) as usize;
                        if let Some(b) = d2 {
                            n = n * 10 + dval(b) as usize;
                            i += 1;
                        }
                        group = Some(n);
                    }
                }
                'n' => lit.push('\n'),
                't' => lit.push('\t'),
                'r' => lit.push('\r'),
                'f' => lit.push('\x0c'),
                'v' => lit.push('\x0b'),
                'a' => lit.push('\x07'),
                'b' => lit.push('\x08'),
                '\\' => lit.push('\\'),
                e if e.is_ascii_alphabetic() => return Err(bad(format!("bad escape \\{e}"))),
                e => {
                    lit.push('\\');
                    lit.push(e);
                }
            }
            if let Some(g) = group {
                if g > groups {
                    return Err(bad(format!("invalid group reference {g}")));
                }
                if !lit.is_empty() {
                    ps.push(Piece::Lit(std::mem::take(&mut lit)));
                }
                ps.push(Piece::Group(g));
            }
        }
        if !lit.is_empty() {
            ps.push(Piece::Lit(lit));
        }
        Ok(Template(ps))
    }

    fn apply(&self, m: &Match<'_>) -> String {
        let mut s = String::new();
        for p in &self.0 {
            match p {
                Piece::Lit(t) => s.push_str(t),
                Piece::Group(g) => s.push_str(m.group_str(*g)),
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn re(p: &str) -> Re {
        Re::new(p, 0).unwrap()
    }

    #[test]
    fn classes_t3_t5_t6() {
        // probe re_w: \w on ² ½ Ⅷ U+0301 漢 ‿ _ → T T T F T F T
        let w = re(r"\w");
        let got: Vec<bool> =
            ["²", "½", "Ⅷ", "\u{301}", "漢", "\u{203f}", "_"].iter().map(|c| w.match_start(c).is_some()).collect();
        assert_eq!(got, [true, true, true, false, true, false, true]);
        // probe re_s: \s on \x1c \x1f \x85 \xa0 U+200B U+3000 → T T T T F T
        let s = re(r"\s");
        let got: Vec<bool> =
            ["\x1c", "\x1f", "\u{85}", "\u{a0}", "\u{200b}", "\u{3000}"].iter().map(|c| s.match_start(c).is_some()).collect();
        assert_eq!(got, [true, true, true, true, false, true]);
        // probe re_d: １ ² ٣ → T F T
        let d = re(r"\d");
        let got: Vec<bool> = ["１", "²", "٣"].iter().map(|c| d.match_start(c).is_some()).collect();
        assert_eq!(got, [true, false, true]);
        assert!(re(r"[\w-]+").fullmatch("a-²_").is_some());
        assert!(re(r"[^\s,]+").fullmatch("ab\x1c").is_none());
    }

    #[test]
    fn syntax_t1_t7_t10() {
        // probe nested_class: [[a] on "[", [a&&b] on "&", x{,2}y on "xxy", a{b on "a{b", \<a\> on "<a>", \ a on " a"
        assert!(re(r"[[a]").is_match("["));
        assert!(re(r"[a&&b]").is_match("&"));
        assert!(re(r"x{,2}y").is_match("xxy"));
        assert!(re(r"a{b").is_match("a{b"));
        assert!(re(r"\<a\>").is_match("<a>"));
        assert!(re(r"\ a").is_match(" a"));
        assert!(re(r"a\Z").search("a").is_some());
        assert!(re(r"a\Z").search("a\n").is_none()); // probe dollar: a\Z on "a\n" → False
        assert!(re(r"[a-c-]+").fullmatch("b-c").is_some());
        assert!(re(r"[]x]").is_match("]"));
        assert!(re(r"a{2,}").fullmatch("aaa").is_some());
        assert!(Re::new(r"\q", 0).is_err());
        for p in [r"(|a)", r"|a", r"[(](|a)", r"\\(|a)", r"[]](|a)", r"[^]\]](|a)"] {
            assert!(Re::new(p, 0).is_err(), "{p}"); // R-7
        }
        assert_eq!(re(r"\(|x").findall("(x"), vec!["(", "x"]);
        assert_eq!(re(r"[](|]").findall("(|]"), vec!["(", "|", "]"]);
        assert_eq!(re(r"[^(|]").findall("(|a"), vec!["a"]);
    }

    #[test]
    fn dollar_t2_and_flags() {
        // probe dollar: a$ on "a\n" → True (PY_DOLLAR)
        assert!(Re::new(r"a$", flags::PY_DOLLAR).unwrap().is_match("a\n"));
        assert!(!re(r"a$").is_match("a\n"));
        assert!(Re::new(r"^AB$", flags::I).unwrap().is_match("ab"));
        assert!(Re::new(r"a.b", flags::S).unwrap().is_match("a\nb"));
        assert!(Re::new(r"^b", flags::M).unwrap().is_match("a\nb"));
    }

    #[test]
    fn engine_choice_r1() {
        assert!(!re(r"\bfoo\b").is_fancy());
        let r = re(r"(?<![\w-])KB-\d+(?![\w-])");
        assert!(r.is_fancy());
        assert_eq!(r.findall("x KB-12 aKB-3 KB-4-"), vec!["KB-12"]);
        let r = re(r"(\w)\1");
        assert_eq!(r.search("abccd").map(|m| m.as_str()), Some("cc"));
        let r = re(r#"(?P<q>['"])(.*?)(?P=q)"#);
        assert_eq!(r.search(r#"x "a" y"#).and_then(|m| m.group(2)), Some("a"));
    }

    #[test]
    fn iteration_r6_r9() {
        // probe sub_empty: -a-b--d- ['', 'a', ''] ['', 'a', '', 'b', ''] ['a', ',', 'b']
        assert_eq!(re("x*").sub("-", "abxd", 0).unwrap(), "-a-b--d-");
        assert_eq!(re("x*").split("axb", 0), vec!["", "a", "", "b", ""]);
        assert_eq!(re("(,)").split("a,b", 0), vec!["a", ",", "b"]);
        assert_eq!(re(r"\d+").split("a1b22c", 1), vec!["a", "b22c"]);
        // probe2 fullmatch_alt: a|ab → fullmatch True; match → "a"
        let r = re("a|ab");
        assert!(r.fullmatch("ab").is_some());
        assert_eq!(r.match_start("ab").map(|m| m.as_str()), Some("a"));
        assert_eq!(re(r"(a)(b)?").findall_tuples("ab a"), vec![vec!["a", "b"], vec!["a", ""]]);
        assert_eq!(re(r"(a)(b)?").search("a").map(|m| m.group(2)), Some(None));
    }

    #[test]
    fn replacement_r11_r13() {
        let r = re(r"(\w+)@(?P<d>\w+)");
        assert_eq!(r.sub(r"\2:\g<1>:\g<d>$1\\", "x@y", 0).unwrap(), "y:x:y$1\\");
        assert_eq!(re("a").sub("b", "aaa", 2).unwrap(), "bba");
        assert_eq!(re("a").subn("\\n", "aa", 0).unwrap(), ("\n\n".to_string(), 2));
        assert!(re("a").sub(r"\3", "a", 0).is_err());
        assert!(re("a").sub(r"\q", "a", 0).is_err());
        assert_eq!(re(r"\d").sub_fn("a1b2", 0, |m| format!("<{}>", m.as_str())), "a<1>b<2>");
        // probe dollar: re.sub(r"$", "!", "a\n") → "a!\n!" (PY_DOLLAR + R-6)
        assert_eq!(Re::new("$", flags::PY_DOLLAR).unwrap().sub("!", "a\n", 0).unwrap(), "a!\n!");
    }

    #[test]
    fn escape_and_static() {
        let s = "a.b[c]{1} d&~#-<x>\n";
        let r = Re::new(&escape(s), 0).unwrap();
        assert!(r.fullmatch(s).is_some());
        assert!(Re::new(&format!("[{}]", escape("-&~[")), 0).unwrap().fullmatch("~").is_some());
        crate::re_static!(GOOD, r"(?<!\w)ok(?!\w)", flags::I);
        crate::re_static!(BAD, r"(unclosed");
        assert!(GOOD.get().is_some_and(|r| r.is_match("OK.")));
        assert_eq!(force_all(&[&GOOD, &BAD]).len(), 1);
        // R-10: positions are bytes; columns through text::char_col
        let rb = re("b");
        let m = rb.search("日b").unwrap();
        assert_eq!((m.start(), crate::text::char_col("日b", m.start())), (3, 1));
    }
}
