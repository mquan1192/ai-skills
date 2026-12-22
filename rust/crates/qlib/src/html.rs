//! HTML helpers. Source: `html.parser`, `html.escape` (6 files). `scan` is a port of `HTMLParser` of Python 3.12.6
//! (`convert_charrefs=True`), fed once with the whole text and closed: same tolerance for broken markup.

use crate::err::QErr;
use crate::html_tables::HTML5;
use crate::text::{is_space, strip};

/// One token of an HTML text. Declarations and processing instructions give no token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// `handle_starttag`; names in lower case, `None` for an attribute without `=`. `self_closing` is `<tag/>`:
    /// Python calls `handle_startendtag`, which by default is a start tag, then an end tag. No `End` token follows.
    Start { tag: String, attrs: Vec<(String, Option<String>)>, self_closing: bool },
    End(String),
    /// `handle_data`; a text may come in several tokens, as in Python.
    Text(String),
    Comment(String),
}

/// `CDATA_CONTENT_ELEMENTS`: their content is text up to their own end tag.
const RAW: [&str; 2] = ["script", "style"];

/// Split `text` into tokens (`HTMLParser` with `convert_charrefs=True`).
pub fn tokens(text: &str) -> Result<Vec<Token>, QErr> {
    Ok(scan(text)?.into_iter().map(|t| t.1).collect())
}

/// `tokens` with the line of each token (`getpos()[0]` in its handler). An unknown `<![…` section is an error, as in
/// Python (`AssertionError`).
pub fn scan(text: &str) -> Result<Vec<(usize, Token)>, QErr> {
    let mut p = Parser { s: text, i: 0, line: 1, raw: None, out: Vec::new() };
    p.go(false)?;
    p.go(true)?;
    Ok(p.out)
}

struct Parser<'a> {
    s: &'a str,
    i: usize,
    line: usize,
    raw: Option<String>,
    out: Vec<(usize, Token)>,
}

/// Byte offset after the run of characters from `at` that satisfy `f`.
fn run(s: &str, at: usize, f: impl Fn(char) -> bool) -> usize {
    let rest = s.get(at..).unwrap_or("");
    at + rest.find(|c| !f(c)).unwrap_or(rest.len())
}

fn char_at(s: &str, at: usize) -> Option<char> {
    s.get(at..)?.chars().next()
}

fn find(s: &str, at: usize, what: &str) -> Option<usize> {
    s.get(at..)?.find(what).map(|p| at + p)
}

/// `(?:\s|/(?!>))*`
fn gap(s: &str, mut at: usize) -> usize {
    loop {
        match char_at(s, at) {
            Some(c) if is_space(c) => at += c.len_utf8(),
            Some('/') if char_at(s, at + 1) != Some('>') => at += 1,
            _ => return at,
        }
    }
}

/// `[a-zA-Z][^\t\n\r\f />\x00]*` at `at`: its end.
fn tag_name(s: &str, at: usize) -> Option<usize> {
    char_at(s, at).filter(char::is_ascii_alphabetic)?;
    Some(run(s, at, |c| !matches!(c, '\t' | '\n' | '\r' | '\x0c' | ' ' | '/' | '>' | '\0')))
}

/// `(?<=['"\s/])[^\s/>][^\s/=>]*` at `at`: its end.
fn attr_name(s: &str, at: usize) -> Option<usize> {
    s.get(..at)?.chars().next_back().filter(|c| matches!(c, '\'' | '"' | '/') || is_space(*c))?;
    let first = char_at(s, at).filter(|c| !is_space(*c) && !matches!(c, '/' | '>'))?;
    Some(run(s, at + first.len_utf8(), |c| !is_space(c) && !matches!(c, '/' | '=' | '>')))
}

/// `\s*=+\s*('[^']*'|"[^"]*"|(?!['"])[^>\s]*)` at `at`: start and end of the value, with the back-tracking of `re`
/// for an unclosed quote (a shorter `\s*`, then a shorter `=+`).
fn attr_value(s: &str, at: usize) -> Option<(usize, usize)> {
    let value = |v: usize| match char_at(s, v) {
        Some(q @ ('\'' | '"')) => find(s, v + 1, q.encode_utf8(&mut [0; 4])).map(|e| (v, e + 1)),
        _ => Some((v, run(s, v, |c| c != '>' && !is_space(c)))),
    };
    let eq = run(s, at, is_space);
    let after = run(s, eq, |c| c == '=');
    if after == eq {
        return None;
    }
    let full = run(s, after, is_space);
    let spaces = s.get(after..full)?.char_indices().map(|(p, _)| after + p).rev();
    std::iter::once(full).chain(spaces).chain((eq + 1..after).rev()).find_map(value)
}

/// `locatestarttagend_tolerant.match(s, i).end()`; `s[i..]` starts with `<` and a letter.
fn start_tag_end(s: &str, i: usize) -> usize {
    let mut j = tag_name(s, i + 1).unwrap_or(i + 1);
    j = run(s, j, |c| is_space(c) || c == '/');
    while let Some(n) = attr_name(s, j) {
        j = gap(s, attr_value(s, n).map_or(n, |v| v.1));
    }
    run(s, j, is_space)
}

/// `check_for_whole_start_tag`: the end of the start tag, `None` when it is not complete.
fn whole_start_tag(s: &str, i: usize) -> Option<usize> {
    let j = start_tag_end(s, i);
    match char_at(s, j)? {
        '>' => Some(j + 1),
        '/' if char_at(s, j + 1) == Some('>') => Some(j + 2),
        c if c == '/' || c == '=' || c.is_ascii_alphabetic() => None,
        _ => Some(j),
    }
}

impl Parser<'_> {
    /// `updatepos`.
    fn to(&mut self, j: usize) {
        self.line += self.s.get(self.i..j).map_or(0, |t| t.matches('\n').count());
        self.i = j;
    }

    fn put(&mut self, t: Token) {
        self.out.push((self.line, t));
    }

    fn data(&mut self, from: usize, to: usize) {
        let t = self.s.get(from..to).unwrap_or("");
        let t = if self.raw.is_none() { unesc(t) } else { t.to_owned() };
        self.put(Token::Text(t));
    }

    /// The next `</\s*raw\s*>`, without regard to case.
    fn raw_end(&self, raw: &str) -> Option<usize> {
        let mut at = self.i;
        while let Some(p) = find(self.s, at, "</") {
            let n = run(self.s, p + 2, is_space);
            if self.s.get(n..n + raw.len()).is_some_and(|t| t.eq_ignore_ascii_case(raw))
                && char_at(self.s, run(self.s, n + raw.len(), is_space)) == Some('>')
            {
                return Some(p);
            }
            at = p + 2;
        }
        None
    }

    /// `goahead(end)`.
    fn go(&mut self, end: bool) -> Result<(), QErr> {
        let s = self.s;
        let n = s.len();
        while self.i < n {
            let j = if let Some(raw) = &self.raw {
                let Some(j) = self.raw_end(raw) else { break };
                j
            } else if let Some(j) = find(s, self.i, "<") {
                j
            } else {
                // text at the end: wait when a character reference may be cut (Python looks at the last 34 characters)
                let tail = s.char_indices().rev().nth(33).map_or(0, |c| c.0).max(self.i);
                let amp = s.get(tail..).and_then(|t| t.rfind('&')).map(|p| tail + p);
                if amp.is_some_and(|a| !s.get(a..).unwrap_or("").contains(|c| c == ';' || is_space(c))) {
                    break;
                }
                n
            };
            if self.i < j {
                self.data(self.i, j);
            }
            self.to(j);
            let i = j;
            if i == n {
                break;
            }
            let rest = s.get(i..).unwrap_or("");
            let k = if char_at(s, i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
                self.start_tag(i)
            } else if rest.starts_with("</") {
                self.end_tag(i)
            } else if rest.starts_with("<!--") {
                let close = self.comment_end(i + 4);
                if let Some((from, _)) = close {
                    self.put(Token::Comment(s.get(i + 4..from).unwrap_or("").to_owned()));
                }
                close.map(|c| c.1)
            } else if rest.starts_with("<?") {
                find(s, i + 2, ">").map(|p| p + 1)
            } else if rest.starts_with("<![") {
                self.marked_section(i)?
            } else if rest.get(..9).is_some_and(|d| d.eq_ignore_ascii_case("<!doctype")) {
                find(s, i + 9, ">").map(|p| p + 1)
            } else if rest.starts_with("<!") {
                self.bogus_comment(i)
            } else if i + 1 < n {
                self.put(Token::Text("<".into()));
                Some(i + 1)
            } else {
                break;
            };
            let k = match k {
                Some(k) => k,
                None if !end => break,
                None => {
                    let k = find(s, i + 1, ">").map(|p| p + 1).or_else(|| find(s, i + 1, "<")).unwrap_or(i + 1);
                    self.data(i, k);
                    k
                }
            };
            self.to(k);
        }
        if end && self.i < n && self.raw.is_none() {
            self.data(self.i, n);
            self.to(n);
        }
        Ok(())
    }

    /// `--\s*>` from `at`: start and end.
    fn comment_end(&self, at: usize) -> Option<(usize, usize)> {
        let mut from = at;
        loop {
            let p = find(self.s, from, "--")?;
            let g = run(self.s, p + 2, is_space);
            if char_at(self.s, g) == Some('>') {
                return Some((p, g + 1));
            }
            from = p + 1;
        }
    }

    fn bogus_comment(&mut self, i: usize) -> Option<usize> {
        let p = find(self.s, i + 2, ">")?;
        self.put(Token::Comment(self.s.get(i + 2..p).unwrap_or("").to_owned()));
        Some(p + 1)
    }

    /// `parse_marked_section`: `<![CDATA[…]]>`, `<![if …]>`; the content is dropped (`unknown_decl`).
    fn marked_section(&self, i: usize) -> Result<Option<usize>, QErr> {
        let s = self.s;
        if i + 3 == s.len() {
            return Ok(None);
        }
        if !char_at(s, i + 3).is_some_and(|c| c.is_ascii_alphabetic()) {
            let shown: String = s.get(i..).unwrap_or("").chars().take(20).collect();
            return Err(QErr::failed(format!("expected name token at {}", crate::text::repr(&shown))));
        }
        let e = run(s, i + 3, |c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        let after = run(s, e, is_space);
        if after == s.len() {
            return Ok(None);
        }
        let closes = match s.get(i + 3..e).unwrap_or("").to_ascii_lowercase().as_str() {
            "temp" | "cdata" | "ignore" | "include" | "rcdata" => 2,
            "if" | "else" | "endif" => 1,
            _ => {
                let shown = crate::text::repr(s.get(i + 3..after).unwrap_or(""));
                return Err(QErr::failed(format!("unknown status keyword {shown} in marked section")));
            }
        };
        // `]\s*]\s*>` or `]\s*>`
        let mut from = i + 3;
        while let Some(p) = find(s, from, "]") {
            let mut g = run(s, p + 1, is_space);
            if closes == 2 {
                if char_at(s, g) != Some(']') {
                    from = p + 1;
                    continue;
                }
                g = run(s, g + 1, is_space);
            }
            if char_at(s, g) == Some('>') {
                return Ok(Some(g + 1));
            }
            from = p + 1;
        }
        Ok(None)
    }

    /// `parse_starttag`.
    fn start_tag(&mut self, i: usize) -> Option<usize> {
        let s = self.s;
        let end = whole_start_tag(s, i)?;
        let name = tag_name(s, i + 1)?;
        let tag = s.get(i + 1..name)?.to_lowercase();
        let mut attrs = Vec::new();
        let mut k = gap(s, name);
        while k < end {
            let Some(n) = attr_name(s, k) else { break };
            let key = s.get(k..n).unwrap_or("").to_lowercase();
            let (value, after) = match attr_value(s, n) {
                None => (None, n),
                Some((a, b)) => {
                    let v = s.get(a..b).unwrap_or("");
                    let quoted = |q: char| v.strip_prefix(q).and_then(|v| v.strip_suffix(q));
                    (Some(unesc(quoted('\'').or_else(|| quoted('"')).unwrap_or(v))), b)
                }
            };
            attrs.push((key, value));
            k = gap(s, after);
        }
        let close = strip(s.get(k..end).unwrap_or(""));
        if close != ">" && close != "/>" {
            // broken markup is text; `handle_data` gets it as written
            self.put(Token::Text(s.get(i..end).unwrap_or("").to_owned()));
            return Some(end);
        }
        let self_closing = close == "/>";
        if !self_closing && RAW.contains(&tag.as_str()) {
            self.raw = Some(tag.clone());
        }
        self.put(Token::Start { tag, attrs, self_closing });
        Some(end)
    }

    /// `parse_endtag`.
    fn end_tag(&mut self, i: usize) -> Option<usize> {
        let s = self.s;
        let gt = find(s, i + 1, ">")? + 1;
        // `</\s*([a-zA-Z][-.a-zA-Z0-9:_]*)\s*>`
        let a = run(s, i + 2, is_space);
        let b = run(s, a, |c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':' | '_'));
        let strict = char_at(s, a).is_some_and(|c| c.is_ascii_alphabetic()) && char_at(s, run(s, b, is_space)) == Some('>');
        if !strict {
            if self.raw.is_some() {
                self.put(Token::Text(s.get(i..gt).unwrap_or("").to_owned()));
                return Some(gt);
            }
            let Some(n) = tag_name(s, i + 2) else {
                return if char_at(s, i + 2) == Some('>') { Some(i + 3) } else { self.bogus_comment(i) };
            };
            self.put(Token::End(s.get(i + 2..n).unwrap_or("").to_lowercase()));
            return find(s, gap(s, n), ">").map(|p| p + 1);
        }
        let tag = s.get(a..b).unwrap_or("").to_lowercase();
        if self.raw.as_ref().is_some_and(|r| *r != tag) {
            self.put(Token::Text(s.get(i..gt).unwrap_or("").to_owned()));
            return Some(gt);
        }
        self.raw = None;
        self.put(Token::End(tag));
        Some(gt)
    }
}

/// `html.escape(s, quote)`.
pub fn escape(s: &str, quote: bool) -> Result<String, QErr> {
    Ok(esc(s, quote))
}

/// `escape` without the `Result`.
pub fn esc(s: &str, quote: bool) -> String {
    let t = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    if quote { t.replace('"', "&quot;").replace('\'', "&#x27;") } else { t }
}

/// `html.unescape(s)`.
pub fn unescape(s: &str) -> Result<String, QErr> {
    Ok(unesc(s))
}

fn named(name: &str) -> Option<&'static str> {
    HTML5.binary_search_by(|e| e.0.cmp(name)).ok().and_then(|i| HTML5.get(i)).map(|e| e.1)
}

/// A numeric reference (`_invalid_charrefs`, `_invalid_codepoints`).
fn numeric(num: u32, out: &mut String) {
    const C1: [u32; 32] = [
        0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039, 0x152, 0x8d, 0x17d, 0x8f,
        0x90, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178,
    ];
    let c = match num {
        0 => '\u{fffd}',
        0x0d => '\r',
        0x80..=0x9f => {
            usize::try_from(num - 0x80).ok().and_then(|i| C1.get(i)).and_then(|c| char::from_u32(*c)).unwrap_or('\u{fffd}')
        }
        0x1..=0x8 | 0xb | 0xe..=0x1f | 0x7f | 0xfdd0..=0xfdef => return,
        n if n <= 0x10_ffff && n & 0xfffe == 0xfffe => return,
        n => char::from_u32(n).unwrap_or('\u{fffd}'),
    };
    out.push(c);
}

/// `unescape` without the `Result`.
pub fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        let (before, tail) = rest.split_at(p);
        out.push_str(before);
        let body = tail.get(1..).unwrap_or("");
        rest = body;
        if let Some(num) = body.strip_prefix('#') {
            let (radix, digits) = match num.strip_prefix(['x', 'X']) {
                Some(h) => (16, h),
                None => (10, num),
            };
            let end = run(digits, 0, |c| c.is_digit(radix));
            let (d, after) = digits.split_at(end);
            if d.is_empty() {
                out.push('&');
                continue;
            }
            let value = d.chars().filter_map(|c| c.to_digit(radix)).fold(0u32, |v, x| v.saturating_mul(radix).saturating_add(x));
            numeric(value, &mut out);
            rest = after.strip_prefix(';').unwrap_or(after);
            continue;
        }
        // `[^\t\n\f <&#;]{1,32};?`
        let end = body
            .char_indices()
            .enumerate()
            .find(|(n, (_, c))| *n == 32 || matches!(c, '\t' | '\n' | '\x0c' | ' ' | '<' | '&' | '#' | ';'))
            .map_or(body.len(), |(_, (at, _))| at);
        if end == 0 {
            out.push('&');
            continue;
        }
        let end = if char_at(body, end) == Some(';') { end + 1 } else { end };
        let (name, after) = body.split_at(end);
        rest = after;
        if let Some(v) = named(name) {
            out.push_str(v);
            continue;
        }
        // the longest known name that starts the text, of 2 characters or more
        let cuts: Vec<usize> = name.char_indices().map(|c| c.0).skip(2).collect();
        match cuts.iter().rev().find_map(|c| named(name.get(..*c)?).map(|v| (v, *c))) {
            Some((v, c)) => {
                out.push_str(v);
                out.push_str(name.get(c..).unwrap_or(""));
            }
            None => {
                out.push('&');
                out.push_str(name);
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_like_python() {
        // Python 3.12.6 html.unescape
        for (a, b) in [
            ("a &amp; b &lt;x&gt; &#39;&#x41;&#128;", "a & b <x> 'A€"),
            ("&notit; &notin; &amp &ampx &zzz; &#; &#x; & &", "¬it; ∉ & &x &zzz; &#; &#x; & &"),
            ("&#0;&#1;&#xD800;&#99999999999;&#xFFFE;", "\u{fffd}\u{fffd}\u{fffd}"),
        ] {
            assert_eq!(unesc(a), b, "{a}");
        }
        assert_eq!(esc("<a href=\"x\">'&", true), "&lt;a href=&quot;x&quot;&gt;&#x27;&amp;");
        assert_eq!(esc("\"<", false), "\"&lt;");
    }

    #[test]
    fn scan_like_python() {
        let show = |t: &str| {
            let one = |(l, t): &(usize, Token)| match t {
                Token::Start { tag, attrs, self_closing } => {
                    let a: Vec<String> = attrs.iter().map(|(k, v)| format!("{k}={}", v.as_deref().unwrap_or("-"))).collect();
                    format!("{l}<{tag}{}[{}]", if *self_closing { "/" } else { "" }, a.join(","))
                }
                Token::End(t) => format!("{l}</{t}"),
                Token::Text(t) => format!("{l}T{t}"),
                Token::Comment(t) => format!("{l}C{t}"),
            };
            scan(t).unwrap().iter().map(one).collect::<Vec<_>>()
        };
        assert_eq!(
            show("<!DOCTYPE html>\n<P Class='a b' hidden x=1>a &amp; b<br/>\n<!-- c --></P>"),
            ["1T\n", "2<p[class=a b,hidden=-,x=1]", "2Ta & b", "2<br/[]", "2T\n", "3C c ", "3</p"]
        );
        assert_eq!(show("<script>if (a<b) '</p>'</script >x"), ["1<script[]", "1Tif (a<b) '</p>'", "1</script", "1Tx"]);
        assert_eq!(show("a < b &am"), ["1Ta ", "1T<", "1T b &am"]);
        assert_eq!(show("<a b=\"x>y"), ["1T<a b=\"x>", "1Ty"]);
        assert!(scan("<![foo[x]]>").is_err());
    }
}
