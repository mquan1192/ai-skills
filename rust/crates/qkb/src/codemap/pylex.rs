//! Tokens of a Python 3.13 source, as CPython's tokenizer makes them: indentation, numbers, strings with their
//! escapes, f-strings with nested fields. `Err(Bad)` where Python raises `SyntaxError`. The parser is `pyast`.

use qlib::text;

/// The source is not valid Python; `ast.parse` would raise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bad;
pub type Res<T> = Result<T, Bad>;

/// A part of an f-string. Text is a list of code points: a literal can hold a lone surrogate.
#[derive(Debug, Clone, PartialEq)]
pub enum FPart {
    Text(Vec<u32>),
    Field { toks: Vec<Tok>, conv: Option<char>, spec: Option<Vec<FPart>> },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Name(String),
    Num(String),
    Str { value: Vec<u32>, u: bool },
    Bytes(Vec<u8>),
    FStr(Vec<FPart>),
    Op(&'static str),
    Newline,
    Indent,
    Dedent,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tok {
    pub kind: Kind,
    pub line: usize,
    pub end_line: usize,
}

/// Longest first.
const OPS: [&str; 48] = [
    "**=", "//=", ">>=", "<<=", "...", "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "@=", "**", "//", "<<", ">>", "+", "-", "*", "/", "%", "@", "&", "|", "^", "~", "<", ">", "=", ".", ",", ":", ";", "(",
    ")", "[", "]", "{", "}", "!",
];
/// CPython: MAXLEVEL and MAXINDENT.
const MAX_BRACKETS: usize = 200;
const MAX_INDENT: usize = 100;
const MAX_FSTRING: usize = 100;

struct Lex<'a> {
    c: &'a [char],
    i: usize,
    line: usize,
    fdepth: usize,
}

fn name_start(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_alphabetic() || c == '_' } else { c.is_alphabetic() && text::combining(c) == 0 }
}

fn name_char(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    qlib::re_static!(DIGIT, r"\d");
    c.is_alphabetic()
        || text::combining(c) != 0
        || matches!(c, '\u{b7}' | '\u{387}' | '\u{203f}' | '\u{2040}' | '\u{2054}' | '\u{fe33}' | '\u{fe34}' | '\u{fe4d}'..='\u{fe4f}' | '\u{ff3f}')
        || DIGIT.get().is_some_and(|r| r.is_match(c.encode_utf8(&mut [0; 4])))
}

impl Lex<'_> {
    fn at(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.at(0)?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn text(&self, from: usize) -> String {
        self.c.get(from..self.i).unwrap_or_default().iter().collect()
    }

    /// Length of a string prefix before a quote here.
    fn string_prefix(&self) -> Option<usize> {
        for n in 0..=2 {
            match self.at(n)? {
                '"' | '\'' => {
                    let p: String = self.c.get(self.i..self.i + n)?.iter().collect::<String>().to_ascii_lowercase();
                    return ["", "r", "u", "b", "f", "br", "rb", "fr", "rf"].contains(&p.as_str()).then_some(n);
                }
                c if c.is_ascii_alphabetic() => {}
                _ => return None,
            }
        }
        None
    }

    fn digits(&mut self, ok: impl Fn(char) -> bool) -> Res<()> {
        // digits with single underscores between them; at least one digit
        loop {
            if !self.at(0).is_some_and(&ok) {
                return Err(Bad);
            }
            while self.at(0).is_some_and(&ok) {
                self.i += 1;
            }
            if self.at(0) != Some('_') {
                return Ok(());
            }
            self.i += 1;
        }
    }

    fn number(&mut self) -> Res<String> {
        let from = self.i;
        let dec = |c: char| c.is_ascii_digit();
        let radix = match (self.at(0), self.at(1).map(|c| c.to_ascii_lowercase())) {
            (Some('0'), Some('x')) => 16,
            (Some('0'), Some('o')) => 8,
            (Some('0'), Some('b')) => 2,
            _ => 10,
        };
        if radix != 10 {
            self.i += 2;
            if self.at(0) == Some('_') {
                self.i += 1;
            }
            self.digits(|c| c.is_digit(radix))?;
            if self.at(0).is_some_and(|c| c.is_ascii_digit()) {
                return Err(Bad);
            }
        } else {
            let mut float = false;
            if self.at(0) != Some('.') {
                self.digits(dec)?;
            }
            let int = self.text(from);
            if self.at(0) == Some('.') {
                float = true;
                self.i += 1;
                if self.at(0).is_some_and(dec) {
                    self.digits(dec)?;
                }
            }
            if matches!(self.at(0), Some('e' | 'E')) {
                let k = 1 + usize::from(matches!(self.at(1), Some('+' | '-')));
                if self.at(k).is_some_and(dec) {
                    float = true;
                    self.i += k;
                    self.digits(dec)?;
                } else if k == 2 {
                    return Err(Bad);
                }
            }
            if matches!(self.at(0), Some('j' | 'J')) {
                float = true;
                self.i += 1;
            }
            if !float {
                let int = int.replace('_', "");
                if (int.starts_with('0') && int.bytes().any(|b| b != b'0')) || int.len() > 4300 {
                    return Err(Bad);
                }
            }
        }
        let s = self.text(from);
        // `1if x else y`: only these keywords may touch a number
        let rest: String = self.c.get(self.i..(self.i + 4).min(self.c.len())).unwrap_or_default().iter().collect();
        if rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            && !["and", "else", "for", "if", "in", "is", "or", "not"].iter().any(|k| rest.starts_with(k))
        {
            return Err(Bad);
        }
        Ok(s)
    }

    /// One escape sequence; the backslash is at `i`.
    fn escape(&mut self, raw: bool, bytes: bool, out: &mut Vec<u32>) -> Res<()> {
        self.bump();
        let Some(e) = self.bump() else { return Err(Bad) };
        if raw {
            out.extend(['\\' as u32, e as u32]);
            return Ok(());
        }
        let hex = match e {
            '\n' => return Ok(()),
            'x' => 2,
            'u' if !bytes => 4,
            'U' if !bytes => 8,
            'N' if !bytes => {
                // the name table is not here: a well-formed name counts as known
                if self.bump() != Some('{') || self.at(0) == Some('}') {
                    return Err(Bad);
                }
                while let Some(c) = self.bump() {
                    match c {
                        '}' => {
                            out.push(0xfffd);
                            return Ok(());
                        }
                        '\n' | '"' => return Err(Bad),
                        _ => {}
                    }
                }
                return Err(Bad);
            }
            '0'..='7' => {
                let mut v = e.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    let Some(d) = self.at(0).and_then(|c| c.to_digit(8)) else { break };
                    self.i += 1;
                    v = v * 8 + d;
                }
                out.push(if bytes { v & 0xff } else { v });
                return Ok(());
            }
            _ => {
                let v = match e {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'a' => '\x07',
                    'b' => '\x08',
                    'f' => '\x0c',
                    'v' => '\x0b',
                    '\\' | '\'' | '"' => e,
                    _ => {
                        out.push('\\' as u32);
                        e
                    }
                };
                out.push(v as u32);
                return Ok(());
            }
        };
        let mut v = 0u32;
        for _ in 0..hex {
            let d = self.at(0).and_then(|c| c.to_digit(16)).ok_or(Bad)?;
            self.i += 1;
            v = v.checked_mul(16).ok_or(Bad)? + d;
        }
        if v > 0x10ffff {
            return Err(Bad);
        }
        out.push(v);
        Ok(())
    }

    fn string(&mut self, prefix: usize) -> Res<Kind> {
        let p: String = self.c.get(self.i..self.i + prefix).unwrap_or_default().iter().collect::<String>().to_ascii_lowercase();
        self.i += prefix;
        let (raw, bytes, f) = (p.contains('r'), p.contains('b'), p.contains('f'));
        let quote = self.at(0).ok_or(Bad)?;
        self.i += 1;
        let long = self.at(0) == Some(quote) && self.at(1) == Some(quote);
        if long {
            self.i += 2;
        }
        if f {
            self.fdepth += 1;
            if self.fdepth > MAX_FSTRING {
                return Err(Bad);
            }
            let parts = self.fstring(quote, long, raw, false)?;
            self.fdepth -= 1;
            return Ok(Kind::FStr(parts));
        }
        let (mut value, start) = (Vec::new(), self.i);
        loop {
            let c = self.at(0).ok_or(Bad)?;
            if self.closes(quote, long) {
                self.i += if long { 3 } else { 1 };
                break;
            }
            match c {
                '\n' if !long => return Err(Bad),
                '\\' => self.escape(raw, bytes, &mut value)?,
                _ => {
                    self.bump();
                    value.push(c as u32);
                }
            }
        }
        if bytes {
            if self.c.get(start..self.i).is_some_and(|l| l.iter().any(|c| !c.is_ascii())) {
                return Err(Bad);
            }
            let b = value.iter().map(|v| u8::try_from(*v)).collect::<Result<Vec<u8>, _>>().map_err(|_| Bad)?;
            return Ok(Kind::Bytes(b));
        }
        Ok(Kind::Str { value, u: p == "u" })
    }

    fn closes(&self, quote: char, long: bool) -> bool {
        self.at(0) == Some(quote) && (!long || (self.at(1) == Some(quote) && self.at(2) == Some(quote)))
    }

    /// The parts of an f-string up to its closing quotes (taken), or of a format spec up to its `}` (left).
    fn fstring(&mut self, quote: char, long: bool, raw: bool, in_spec: bool) -> Res<Vec<FPart>> {
        let mut parts = Vec::new();
        let mut lit = Vec::new();
        loop {
            let c = self.at(0).ok_or(Bad)?;
            if self.closes(quote, long) {
                if in_spec {
                    return Err(Bad);
                }
                self.i += if long { 3 } else { 1 };
                break;
            }
            match c {
                '\n' if !long => return Err(Bad),
                '}' if in_spec => break,
                '{' if in_spec || self.at(1) != Some('{') => {
                    self.i += 1;
                    self.field(quote, long, raw, &mut lit, &mut parts)?;
                }
                '{' | '}' => {
                    if self.at(1) != Some(c) {
                        return Err(Bad);
                    }
                    self.i += 2;
                    lit.push(c as u32);
                }
                '\\' if matches!(self.at(1), Some('{' | '}')) => {
                    self.i += 1;
                    lit.push(c as u32);
                }
                '\\' => self.escape(raw, false, &mut lit)?,
                _ => {
                    self.bump();
                    lit.push(c as u32);
                }
            }
        }
        if !lit.is_empty() {
            parts.push(FPart::Text(lit));
        }
        Ok(parts)
    }

    /// A `{…}` field; the `{` is taken.
    fn field(&mut self, quote: char, long: bool, raw: bool, lit: &mut Vec<u32>, parts: &mut Vec<FPart>) -> Res<()> {
        let from = self.i;
        let toks = self.lex(true)?;
        let mut debug = false;
        if self.at(0) == Some('=') {
            self.i += 1;
            while self.at(0).is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\x0c')) {
                self.bump();
            }
            // `{x=}`: the source text is a constant too
            lit.extend(self.text(from).chars().map(u32::from));
            debug = true;
        }
        if !lit.is_empty() {
            parts.push(FPart::Text(std::mem::take(lit)));
        }
        let mut conv = None;
        if self.at(0) == Some('!') {
            self.i += 1;
            conv = self.bump().filter(|c| matches!(c, 's' | 'r' | 'a'));
            if conv.is_none() {
                return Err(Bad);
            }
            while matches!(self.at(0), Some(' ' | '\t' | '\n')) {
                self.bump();
            }
        }
        let mut spec = None;
        if self.at(0) == Some(':') {
            self.i += 1;
            self.fdepth += 1;
            if self.fdepth > MAX_FSTRING {
                return Err(Bad);
            }
            spec = Some(self.fstring(quote, long, raw, true)?);
            self.fdepth -= 1;
        }
        if self.at(0) != Some('}') {
            return Err(Bad);
        }
        self.i += 1;
        if debug && conv.is_none() && spec.is_none() {
            conv = Some('r');
        }
        parts.push(FPart::Field { toks, conv, spec });
        Ok(())
    }

    /// `\` before a line end: both are taken. An error at the end of the source.
    fn continuation(&mut self) -> Res<()> {
        self.i += 1;
        if self.bump() != Some('\n') || self.at(0).is_none() {
            return Err(Bad);
        }
        Ok(())
    }

    /// The indentation at the start of a line: (columns, columns with a tab counted as one).
    fn indentation(&mut self) -> Res<(usize, usize)> {
        let (mut col, mut alt) = (0, 0);
        let mut joined = 0;
        loop {
            match self.at(0) {
                Some(' ') => {
                    col += 1;
                    alt += 1;
                }
                Some('\t') => {
                    col = (col / 8 + 1) * 8;
                    alt += 1;
                }
                Some('\x0c') => (col, alt) = (0, 0),
                Some('\\') => {
                    joined = if joined > 0 { joined } else { col };
                    self.continuation()?;
                    continue;
                }
                _ => break,
            }
            self.i += 1;
        }
        Ok(if joined > 0 { (joined, joined) } else { (col, alt) })
    }

    /// Tokens up to the end; `nested`: an f-string field, up to its `}`, `!`, `:` or `=` (left in place).
    fn lex(&mut self, nested: bool) -> Res<Vec<Tok>> {
        let mut out: Vec<Tok> = Vec::new();
        let mut open: Vec<char> = Vec::new();
        let mut levels: Vec<(usize, usize)> = vec![(0, 0)];
        let mut line_start = !nested;
        let mut content = false;
        loop {
            if line_start {
                line_start = false;
                let (col, alt) = self.indentation()?;
                if !matches!(self.at(0), None | Some('\n' | '#')) {
                    let line = self.line;
                    let mark = |kind: Kind| Tok { kind, line, end_line: line };
                    let (top, top_alt) = levels.last().copied().unwrap_or((0, 0));
                    if col == top {
                        if alt != top_alt {
                            return Err(Bad);
                        }
                    } else if col > top {
                        if alt <= top_alt || levels.len() >= MAX_INDENT {
                            return Err(Bad);
                        }
                        levels.push((col, alt));
                        out.push(mark(Kind::Indent));
                    } else {
                        while levels.last().is_some_and(|l| l.0 > col) {
                            levels.pop();
                            out.push(mark(Kind::Dedent));
                        }
                        if levels.last() != Some(&(col, alt)) {
                            return Err(Bad);
                        }
                    }
                }
            }
            let line = self.line;
            let Some(c) = self.at(0) else { break };
            match c {
                '\n' => {
                    self.bump();
                    if open.is_empty() && !nested {
                        if content {
                            out.push(Tok { kind: Kind::Newline, line, end_line: line });
                        }
                        content = false;
                        line_start = true;
                    }
                    continue;
                }
                ' ' | '\t' | '\x0c' => {
                    self.i += 1;
                    continue;
                }
                '#' => {
                    while self.at(0).is_some_and(|c| c != '\n') {
                        self.i += 1;
                    }
                    continue;
                }
                '\\' => {
                    self.continuation()?;
                    continue;
                }
                _ => {}
            }
            if nested && open.is_empty() && (matches!(c, '}' | ':') || (matches!(c, '!' | '=') && self.at(1) != Some('='))) {
                return Ok(out);
            }
            content = true;
            let kind = if let Some(n) = self.string_prefix() {
                self.string(n)?
            } else if c.is_ascii_digit() || (c == '.' && self.at(1).is_some_and(|d| d.is_ascii_digit())) {
                Kind::Num(self.number()?)
            } else if name_start(c) {
                let from = self.i;
                while self.at(0).is_some_and(name_char) {
                    self.i += 1;
                }
                let s = self.text(from);
                Kind::Name(if s.is_ascii() { s } else { text::nfkc(&s) })
            } else {
                self.operator(&mut open)?
            };
            out.push(Tok { kind, line, end_line: self.line });
        }
        if !open.is_empty() || nested {
            return Err(Bad);
        }
        let line = self.line;
        let mark = |kind: Kind| Tok { kind, line, end_line: line };
        if content {
            out.push(mark(Kind::Newline));
        }
        for _ in 1..levels.len() {
            out.push(mark(Kind::Dedent));
        }
        Ok(out)
    }

    fn operator(&mut self, open: &mut Vec<char>) -> Res<Kind> {
        let op = OPS
            .iter()
            .find(|o| o.chars().enumerate().all(|(k, c)| self.at(k) == Some(c)))
            .ok_or(Bad)?;
        match *op {
            "(" | "[" | "{" => {
                if open.len() >= MAX_BRACKETS {
                    return Err(Bad);
                }
                open.extend(op.chars());
            }
            ")" | "]" | "}" => {
                let want = match *op {
                    ")" => '(',
                    "]" => '[',
                    _ => '{',
                };
                if open.pop() != Some(want) {
                    return Err(Bad);
                }
            }
            "!" => return Err(Bad),
            _ => {}
        }
        self.i += op.len();
        Ok(Kind::Op(op))
    }
}

/// The tokens of `source`, without comments.
pub fn tokens(source: &str) -> Res<Vec<Tok>> {
    if source.contains('\0') {
        return Err(Bad);
    }
    let mut c: Vec<char> = qlib::fs::universal_newlines(source).chars().collect();
    if c.last().is_some_and(|l| *l != '\n') {
        c.push('\n');
    }
    Lex { c: &c, i: 0, line: 1, fdepth: 0 }.lex(false)
}
