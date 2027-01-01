//! Tokens for the Rust and Go scanners: the text without comments and literals, its words and signs, and a cursor.
//! Every byte keeps its place, so that a position in the tokens is a position in the source.

use super::util::{is_word, sl};
use qlib::text::is_space;

/// What a language writes in its own way.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Nested block comments, `r#"…"#`, lifetimes.
    Rust,
    /// `` `…` `` strings.
    Go,
}

/// Comments and the content of literals → spaces; line ends and quotes stay.
pub fn blank(text: &str, style: Style) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut word = false; // the character before is part of a word
    while let Some(c) = rest(text, i).chars().next() {
        let (end, open, close) = literal(text, i, c, word, style);
        if end == i {
            out.push(c);
            i += c.len_utf8();
            word = is_word(c);
            continue;
        }
        out.push_str(sl(text, i, i + open));
        let inner = sl(text, i + open, end - close);
        out.extend(inner.chars().flat_map(|c| std::iter::repeat_n(if c == '\n' { '\n' } else { ' ' }, c.len_utf8())));
        out.push_str(sl(text, end - close, end));
        i = end;
        word = false;
    }
    out
}

fn rest(text: &str, i: usize) -> &str {
    text.get(i..).unwrap_or("")
}

/// The comment or literal that starts at `i`: its end, and the length of its opening and closing marks. End = `i`:
/// there is none.
fn literal(text: &str, i: usize, c: char, word: bool, style: Style) -> (usize, usize, usize) {
    let none = (i, 0, 0);
    let t = rest(text, i);
    match c {
        '/' if t.starts_with("//") => (i + t.find('\n').unwrap_or(t.len()), 0, 0),
        '/' if t.starts_with("/*") => (i + block_comment(t, style), 0, 0),
        '"' => quoted(t, i, '"'),
        '`' if style == Style::Go => match rest(t, 1).find('`') {
            Some(k) => (i + k + 2, 1, 1),
            None => (text.len(), 1, 0),
        },
        '\'' if style == Style::Go => quoted(t, i, '\''),
        '\'' => {
            // `'a'` and `'\n'` are characters, `'a` is a lifetime
            let mut next = rest(t, 1).chars();
            match (next.next(), next.next()) {
                (Some('\\'), _) | (Some(_), Some('\'')) => quoted(t, i, '\''),
                _ => none,
            }
        }
        'r' | 'b' | 'c' if style == Style::Rust && !word => {
            let Some(body) = ["br", "cr", "r"].iter().find_map(|p| t.strip_prefix(p)) else { return none };
            let hashes = body.bytes().take_while(|b| *b == b'#').count();
            if !rest(body, hashes).starts_with('"') {
                return none;
            }
            let open = t.len() - body.len() + hashes + 1;
            let close = format!("\"{}", "#".repeat(hashes));
            match rest(t, open).find(&close) {
                Some(k) => (i + open + k + close.len(), open, close.len()),
                None => (text.len(), open, 0),
            }
        }
        _ => none,
    }
}

fn block_comment(t: &str, style: Style) -> usize {
    if style == Style::Go {
        return rest(t, 2).find("*/").map_or(t.len(), |k| k + 4);
    }
    let (mut depth, mut k) = (0usize, 0);
    while k < t.len() {
        match t.as_bytes().get(k..k + 2) {
            Some(b"/*") => {
                depth += 1;
                k += 2;
            }
            Some(b"*/") => {
                depth -= 1;
                k += 2;
                if depth == 0 {
                    return k;
                }
            }
            _ => k += 1,
        }
    }
    t.len()
}

/// A literal with `\` escapes.
fn quoted(t: &str, i: usize, quote: char) -> (usize, usize, usize) {
    let mut skip = false;
    for (k, c) in t.char_indices().skip(1) {
        if skip {
            skip = false;
        } else if c == '\\' {
            skip = true;
        } else if c == quote {
            return (i + k + 1, 1, 1);
        }
    }
    (i + t.len(), 1, 0)
}

/// A word (letters, digits, `_`) or one sign.
#[derive(Clone, Copy)]
pub struct Tok<'a> {
    pub text: &'a str,
    pub at: usize,
    pub line: usize,
}

impl Tok<'_> {
    pub fn end(&self) -> usize {
        self.at + self.text.len()
    }

    pub fn is_word(&self) -> bool {
        self.text.chars().next().is_some_and(|c| is_word(c) || c == '$' && self.text.len() > 1)
    }

    /// A word that can be a name.
    pub fn is_name(&self) -> bool {
        self.is_word() && !self.text.starts_with(|c: char| c.is_ascii_digit())
    }
}

/// The blanked text and its tokens, read from left to right.
pub struct Cursor<'a> {
    pub code: &'a str,
    toks: Vec<Tok<'a>>,
    pub i: usize,
    /// Brackets that do not match, or code that is not understood.
    pub partial: bool,
}

const END: Tok<'static> = Tok { text: "", at: 0, line: 0 };

impl<'a> Cursor<'a> {
    pub fn new(code: &'a str) -> Cursor<'a> {
        Cursor::with_signs(code, "")
    }

    /// `signs`: characters that belong to a word as well, such as `$` in JavaScript.
    pub fn with_signs(code: &'a str, signs: &str) -> Cursor<'a> {
        let mut toks = Vec::new();
        let (mut line, mut start) = (1, None);
        for (at, c) in code.char_indices() {
            if is_word(c) || signs.contains(c) {
                start.get_or_insert(at);
                continue;
            }
            if let Some(a) = start.take() {
                toks.push(Tok { text: sl(code, a, at), at: a, line });
            }
            if c == '\n' {
                line += 1;
            } else if !is_space(c) {
                toks.push(Tok { text: sl(code, at, at + c.len_utf8()), at, line });
            }
        }
        if let Some(a) = start {
            toks.push(Tok { text: rest(code, a), at: a, line });
        }
        Cursor { code, toks, i: 0, partial: false }
    }

    pub fn tokens(&self) -> &[Tok<'a>] {
        &self.toks
    }

    /// The token `k` places ahead; an empty one after the end.
    pub fn peek(&self, k: usize) -> Tok<'a> {
        self.toks.get(self.i + k).copied().unwrap_or(END)
    }

    pub fn is(&self, text: &str) -> bool {
        self.peek(0).text == text
    }

    pub fn at_end(&self) -> bool {
        self.i >= self.toks.len()
    }

    pub fn next(&mut self) -> Tok<'a> {
        let t = self.peek(0);
        self.i += 1;
        t
    }

    pub fn eat(&mut self, text: &str) -> bool {
        let hit = self.is(text);
        self.i += usize::from(hit);
        hit
    }

    /// The token before the present one.
    pub fn before(&self) -> Tok<'a> {
        self.back(1)
    }

    /// The token `k` places back.
    pub fn back(&self, k: usize) -> Tok<'a> {
        self.i.checked_sub(k).and_then(|k| self.toks.get(k)).copied().unwrap_or(END)
    }

    /// Skip the bracket at the present place with all it holds.
    pub fn skip_group(&mut self) {
        let mut depth = 0usize;
        while !self.at_end() {
            match self.next().text {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
        self.partial = true;
    }

    /// Skip one token, a whole literal (its content is blank, so its quotes are neighbours) or a whole bracket.
    pub fn skip(&mut self) {
        match self.peek(0).text {
            "(" | "[" | "{" => self.skip_group(),
            q @ ("\"" | "`" | "'") if self.peek(1).text == q => self.i += 2,
            _ => self.i += 1,
        }
    }

    /// The code from `start` to the end of the token before.
    pub fn text_from(&self, start: usize) -> &'a str {
        sl(self.code, start, self.before().end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_and_comments() {
        let b = |s, style| {
            let out = blank(s, style);
            assert_eq!(out.len(), s.len());
            out
        };
        assert_eq!(b("a /* x /* y */ é */ 'b' '\\'' &'a T // z\n", Style::Rust), "a                    ' ' '  ' &'a T     \n");
        assert_eq!(b("r#\"a\"b\"# br\"\\\" var\"x\" r#type", Style::Rust), "r#\"   \"# br\" \" var\" \" r#type");
        assert_eq!(b("`a\n\\` \"b\\\"\" '\"' /* /* */ x", Style::Go), "` \n ` \"   \" ' '          x");
        assert_eq!(b("\"open", Style::Go), "\"    ");
    }
}
