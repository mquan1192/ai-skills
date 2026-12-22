//! Python-source scanner (05-regex.md § 7; beta, plan § 9). Source: `ast` in 6 files.
//! A tokenizer with the rules of Python 3.12 (indentation, brackets, string prefixes, nested f-strings) and, on top
//! of it, the facts the ported scripts ask for: definitions with their lines, imports, strings, calls, constants.
//! It is not a parser: a file with a wrong statement but correct tokens gives no error.

use crate::err::QErr;
use crate::text::is_space;

/// One item found in a Python source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// The value of a string constant (escapes resolved, adjacent literals joined; one item per constant part of an
    /// f-string), line. Not for `bytes`.
    Str(String, usize),
    /// A docstring (first statement of a module, class or function), line.
    Doc(String, usize),
    /// A comment (text after `#`), line.
    Comment(String, usize),
    /// `def name` / `class name` at an indentation, line.
    Def { name: String, class: bool, indent: usize, line: usize },
    /// `import a` / `from a import b` (`a`, with its leading dots), line.
    Import(String, usize),
    /// A top-level `NAME = …` or `NAME: type = …`, line.
    Assign(String, usize),
    /// A call `name(` or `a.b.name(` (the dotted name; `.name` when the owner is not a plain name), line.
    Call(String, usize),
    /// The `if __name__ == "__main__":` guard, line.
    MainGuard(usize),
}

/// A piece of a string literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Lit(String),
    /// The tokens of a `{…}` field of an f-string.
    Expr(Vec<Tok>),
    /// The constant text of the format of a field (`>3` in `{x:>3}`).
    Spec(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Name,
    Num,
    /// A string literal; `bytes` for `b"…"`.
    Str { parts: Vec<Part>, bytes: bool },
    Op,
    Comment,
    /// The end of a logical line.
    Newline,
    Indent,
    Dedent,
}

/// One token. `text` is the source text (without `#` for a comment, empty for strings, `Newline`, `Indent`, `Dedent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tok {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
    pub end_line: usize,
    /// Indentation of the line the token starts (columns; a tab goes to the next multiple of 8).
    pub indent: usize,
}

impl Tok {
    pub fn is_op(&self, op: &str) -> bool {
        self.kind == Kind::Op && self.text == op
    }
    pub fn is_name(&self, name: &str) -> bool {
        self.kind == Kind::Name && self.text == name
    }
    /// The value of a plain string literal (not `bytes`, no f-string field).
    pub fn str_value(&self) -> Option<&str> {
        match &self.kind {
            Kind::Str { parts, bytes: false } => match parts.as_slice() {
                [] => Some(""),
                [Part::Lit(s)] => Some(s),
                _ => None,
            },
            _ => None,
        }
    }
}

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or",
    "pass", "raise", "return", "try", "while", "with", "yield",
];

/// `keyword.iskeyword(s)`.
pub fn is_keyword(s: &str) -> bool {
    KEYWORDS.contains(&s)
}

struct Lex {
    c: Vec<char>,
    i: usize,
    line: usize,
    indent: usize,
}

fn bad(line: usize, what: &str) -> QErr {
    QErr::failed(format!("line {line}: {what}"))
}

impl Lex {
    fn at(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    /// Take one character and count lines.
    fn next(&mut self) -> Option<char> {
        let c = self.at(0)?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn take_while(&mut self, f: impl Fn(char) -> bool) -> String {
        let mut s = String::new();
        while let Some(c) = self.at(0).filter(|c| f(*c)) {
            self.next();
            s.push(c);
        }
        s
    }

    fn slice(&self, from: usize) -> String {
        self.c.get(from..self.i).unwrap_or_default().iter().collect()
    }

    /// Is there a string literal here (prefix and quote)? The length of the prefix.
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

    fn string(&mut self, prefix: usize) -> Result<Tok, QErr> {
        let (line, indent) = (self.line, self.indent);
        let mut p = String::new();
        for _ in 0..prefix {
            p.extend(self.next());
        }
        let p = p.to_ascii_lowercase();
        let (raw, bytes, f) = (p.contains('r'), p.contains('b'), p.contains('f'));
        let quote = self.next().unwrap_or('"');
        let long = self.at(0) == Some(quote) && self.at(1) == Some(quote);
        if long {
            self.i += 2;
        }
        let mut parts = Vec::new();
        let mut lit = String::new();
        loop {
            let Some(c) = self.at(0) else { return Err(bad(line, "unterminated string literal")) };
            if c == quote && (!long || (self.at(1) == Some(quote) && self.at(2) == Some(quote))) {
                self.i += if long { 3 } else { 1 };
                break;
            }
            if c == '\n' && !long {
                return Err(bad(line, "unterminated string literal"));
            }
            if c == '\\' && f && matches!(self.at(1), Some('{' | '}')) {
                // the backslash is plain, the brace is not
                self.next();
                lit.push(c);
            } else if c == '\\' {
                self.escape(raw, bytes, &mut lit);
            } else if f && (c == '{' || c == '}') {
                self.next();
                if self.at(0) == Some(c) {
                    self.next();
                    lit.push(c);
                } else if c == '}' {
                    return Err(bad(self.line, "f-string: single '}' is not allowed"));
                } else {
                    self.field(&mut parts, &mut lit, long, false)?;
                }
            } else {
                self.next();
                lit.push(c);
            }
        }
        if !lit.is_empty() {
            parts.push(Part::Lit(lit));
        }
        Ok(Tok { kind: Kind::Str { parts, bytes }, text: String::new(), line, end_line: self.line, indent })
    }

    /// A `{…}` field; the `{` is taken.
    fn field(&mut self, parts: &mut Vec<Part>, lit: &mut String, long: bool, in_spec: bool) -> Result<(), QErr> {
        let from = self.i;
        let toks = self.lex(true)?;
        if self.at(0) == Some('=') {
            // `{x=}`: the source text is a constant too
            self.next();
            self.take_while(is_space);
            lit.push_str(&self.slice(from));
        }
        if !lit.is_empty() {
            let s = std::mem::take(lit);
            parts.push(if in_spec { Part::Spec(s) } else { Part::Lit(s) });
        }
        parts.push(Part::Expr(toks));
        if self.at(0) == Some('!') {
            self.next();
            self.take_while(|c| c.is_ascii_alphabetic() || is_space(c));
        }
        if self.at(0) == Some(':') {
            self.next();
            let mut spec = String::new();
            loop {
                match self.at(0) {
                    Some('}') => break,
                    Some('{') => {
                        self.next();
                        self.field(parts, &mut spec, long, true)?;
                    }
                    None => return Err(bad(self.line, "f-string: expecting '}'")),
                    Some('\n') if !long => return Err(bad(self.line, "f-string: expecting '}'")),
                    Some('\\') => self.escape(false, false, &mut spec),
                    Some(c) => {
                        self.next();
                        spec.push(c);
                    }
                }
            }
            if !spec.is_empty() {
                parts.push(Part::Spec(spec));
            }
        }
        if self.next() != Some('}') {
            return Err(bad(self.line, "f-string: expecting '}'"));
        }
        Ok(())
    }

    /// One escape sequence; `\N{…}` stays as written (no table of names).
    fn escape(&mut self, raw: bool, bytes: bool, lit: &mut String) {
        self.next();
        let Some(e) = self.next() else { return };
        if raw {
            lit.extend(['\\', e]);
            return;
        }
        let digits = match e {
            '\n' => return,
            'x' => 2,
            'u' if !bytes => 4,
            'U' if !bytes => 8,
            '0'..='7' => {
                let mut v = e.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    let Some(d) = self.at(0).and_then(|c| c.to_digit(8)) else { break };
                    self.next();
                    v = v * 8 + d;
                }
                lit.push(char::from_u32(v).unwrap_or('\u{fffd}'));
                return;
            }
            _ => {
                match e {
                    'n' => lit.push('\n'),
                    't' => lit.push('\t'),
                    'r' => lit.push('\r'),
                    'a' => lit.push('\x07'),
                    'b' => lit.push('\x08'),
                    'f' => lit.push('\x0c'),
                    'v' => lit.push('\x0b'),
                    '\\' | '\'' | '"' => lit.push(e),
                    _ => lit.extend(['\\', e]),
                }
                return;
            }
        };
        let mut v = 0u32;
        for _ in 0..digits {
            let Some(d) = self.at(0).and_then(|c| c.to_digit(16)) else { break };
            self.next();
            v = v.saturating_mul(16).saturating_add(d);
        }
        lit.push(char::from_u32(v).unwrap_or('\u{fffd}'));
    }

    fn number(&mut self) -> String {
        let from = self.i;
        while let Some(c) = self.at(0) {
            let exp_sign = (c == '+' || c == '-')
                && matches!(self.c.get(self.i.wrapping_sub(1)), Some('e' | 'E'))
                && !matches!(self.c.get(from + 1), Some('x' | 'X'))
                && self.at(1).is_some_and(|d| d.is_ascii_digit());
            if !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || exp_sign) {
                break;
            }
            self.i += 1;
        }
        self.slice(from)
    }

    /// Tokens up to the end; `nested`: an f-string field, up to its `}`, `!`, `:` or `=` (left in place).
    fn lex(&mut self, nested: bool) -> Result<Vec<Tok>, QErr> {
        const OPS3: [&str; 5] = ["**=", "//=", ">>=", "<<=", "..."];
        const OPS2: [&str; 19] = [
            "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", "**", "//", "<<", ">>",
        ];
        let mut out: Vec<Tok> = Vec::new();
        let mut open: Vec<(char, usize)> = Vec::new();
        let mut levels: Vec<usize> = vec![0];
        let mut line_start = !nested;
        let mut content = false; // the logical line has a token
        loop {
            if line_start {
                let mut col = 0;
                loop {
                    match self.at(0) {
                        Some(' ') => col += 1,
                        Some('\t') => col = (col / 8 + 1) * 8,
                        Some('\x0c') => col = 0,
                        _ => break,
                    }
                    self.i += 1;
                }
                line_start = false;
                self.indent = col;
                if !matches!(self.at(0), None | Some('\n' | '#')) && !(self.at(0) == Some('\\') && self.at(1) == Some('\n')) {
                    let mut mark = |kind: Kind, line: usize| {
                        out.push(Tok { kind, text: String::new(), line, end_line: line, indent: col });
                    };
                    let top = levels.last().copied().unwrap_or(0);
                    if col > top {
                        levels.push(col);
                        mark(Kind::Indent, self.line);
                    }
                    while levels.last().is_some_and(|l| *l > col) {
                        levels.pop();
                        mark(Kind::Dedent, self.line);
                    }
                    if levels.last() != Some(&col) {
                        return Err(bad(self.line, "unindent does not match any outer indentation level"));
                    }
                }
            }
            let (line, indent) = (self.line, self.indent);
            let mut push = |kind: Kind, text: String, end_line: usize| out.push(Tok { kind, text, line, end_line, indent });
            let Some(c) = self.at(0) else { break };
            if c == '\n' {
                self.next();
                if open.is_empty() && !nested {
                    if content {
                        push(Kind::Newline, String::new(), line);
                    }
                    content = false;
                    line_start = true;
                }
                continue;
            }
            if matches!(c, ' ' | '\t' | '\x0c') {
                self.i += 1;
                continue;
            }
            if c == '#' {
                self.i += 1;
                let t = self.take_while(|c| c != '\n');
                push(Kind::Comment, t, line);
                continue;
            }
            if c == '\\' {
                if self.at(1) != Some('\n') {
                    return Err(bad(line, "unexpected character after line continuation character"));
                }
                self.next();
                self.next();
                continue;
            }
            if nested && open.is_empty() && (matches!(c, '}' | ':') || (matches!(c, '!' | '=') && self.at(1) != Some('='))) {
                return Ok(out);
            }
            content = true;
            if let Some(n) = self.string_prefix() {
                let t = self.string(n)?;
                out.push(t);
                continue;
            }
            if c.is_ascii_digit() || (c == '.' && self.at(1).is_some_and(|d| d.is_ascii_digit())) {
                let t = self.number();
                push(Kind::Num, t, line);
                continue;
            }
            if c == '_' || c.is_alphanumeric() {
                let t = self.take_while(|c| c == '_' || c.is_alphanumeric() || crate::text::combining(c) != 0);
                push(Kind::Name, t, line);
                continue;
            }
            let three: String = self.c.get(self.i..(self.i + 3).min(self.c.len())).unwrap_or_default().iter().collect();
            let op = OPS3
                .iter()
                .find(|o| **o == three)
                .or_else(|| OPS2.iter().find(|o| three.starts_with(**o)))
                .map_or_else(|| c.to_string(), |o| (*o).to_owned());
            match c {
                '(' | '[' | '{' => open.push((c, line)),
                ')' | ']' | '}' => {
                    let want = match c {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    if open.pop().map(|o| o.0) != Some(want) {
                        return Err(bad(line, &format!("unmatched '{c}'")));
                    }
                }
                '+' | '-' | '*' | '/' | '%' | '@' | '&' | '|' | '^' | '~' | '<' | '>' | '=' | '.' | ',' | ':' | ';' => {}
                '!' if op == "!=" => {}
                _ => return Err(bad(line, "invalid syntax")),
            }
            self.i += op.chars().count();
            push(Kind::Op, op, line);
        }
        if let Some((c, line)) = open.last() {
            return Err(bad(*line, &format!("'{c}' was never closed")));
        }
        if nested {
            return Err(bad(self.line, "f-string: expecting '}'"));
        }
        let line = self.line;
        let mut mark = |kind: Kind| out.push(Tok { kind, text: String::new(), line, end_line: line, indent: 0 });
        if content {
            mark(Kind::Newline);
        }
        for _ in 1..levels.len() {
            mark(Kind::Dedent);
        }
        Ok(out)
    }
}

/// The tokens of `source`; `line N: …` for what Python's tokenizer refuses.
pub fn tokens(source: &str) -> Result<Vec<Tok>, QErr> {
    let s = source.strip_prefix('\u{feff}').unwrap_or(source);
    if s.contains('\0') {
        return Err(QErr::failed("source code string cannot contain null bytes"));
    }
    Lex { c: crate::fs::universal_newlines(s).chars().collect(), i: 0, line: 1, indent: 0 }.lex(false)
}

/// A `def`, `async def` or `class`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    pub name: String,
    pub class: bool,
    pub is_async: bool,
    /// Names of the enclosing definitions, outermost first.
    pub parents: Vec<String>,
    /// The nearest enclosing definition is a class.
    pub in_class: bool,
    /// Every step up to the module is a body of a definition: no `if`, `try`, `with`, … in between.
    pub direct: bool,
    /// `node.lineno`; the first line with its decorators; `node.end_lineno`.
    pub line: usize,
    pub begin: usize,
    pub end_line: usize,
    /// Index in `tokens()` of the name, and of the `:` that ends the header.
    pub name_at: usize,
    pub colon_at: usize,
    /// Token ranges of the decorator expressions (after `@`).
    pub decorators: Vec<(usize, usize)>,
}

/// Index after the bracket pair opened at `open`.
fn after_pair(t: &[Tok], open: usize) -> usize {
    let mut depth = 0usize;
    for (k, x) in t.iter().enumerate().skip(open) {
        if x.kind == Kind::Op {
            match x.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
        }
    }
    t.len()
}

/// Index of the first `op` outside brackets in `from..to`.
pub fn find_op(t: &[Tok], from: usize, to: usize, op: &str) -> Option<usize> {
    let mut k = from;
    while k < to {
        let x = t.get(k)?;
        if x.is_op(op) {
            return Some(k);
        }
        k = if x.is_op("(") || x.is_op("[") || x.is_op("{") { after_pair(t, k) } else { k + 1 };
    }
    None
}

/// The arguments of a call or a parameter list: token ranges between the bracket at `open` and its pair.
pub fn split_args(t: &[Tok], open: usize) -> Vec<(usize, usize)> {
    let end = after_pair(t, open).saturating_sub(1);
    let mut out = Vec::new();
    let mut from = open + 1;
    while from < end {
        let to = find_op(t, from, end, ",").unwrap_or(end);
        if to > from {
            out.push((from, to));
        }
        from = to + 1;
    }
    out
}

/// The logical lines of `t`: `(first token, Newline token)`, without comments at the start; and the nesting events.
enum Step {
    Line(usize, usize),
    In,
    Out,
}

fn steps(t: &[Tok]) -> Vec<Step> {
    let mut out = Vec::new();
    let mut from = None;
    for (k, x) in t.iter().enumerate() {
        match x.kind {
            Kind::Indent => out.push(Step::In),
            Kind::Dedent => out.push(Step::Out),
            Kind::Comment if from.is_none() => {}
            Kind::Newline => {
                if let Some(f) = from.take() {
                    out.push(Step::Line(f, k));
                }
            }
            _ => from = from.or(Some(k)),
        }
    }
    out
}

/// The last source line of the tokens `from..to` (comments do not count).
fn last_line(t: &[Tok], from: usize, to: usize) -> usize {
    t.get(from..to).unwrap_or_default().iter().filter(|x| x.kind != Kind::Comment).map(|x| x.end_line).max().unwrap_or(0)
}

/// Every definition of the file, in source order.
pub fn defs(t: &[Tok]) -> Vec<Def> {
    let mut out: Vec<Def> = Vec::new();
    // one entry per open block: the definition it is the body of
    let mut stack: Vec<Option<usize>> = Vec::new();
    let mut opener: Option<usize> = None;
    let mut decorators: Vec<(usize, usize)> = Vec::new();
    for s in steps(t) {
        match s {
            Step::In => stack.push(opener),
            Step::Out => {
                stack.pop();
            }
            Step::Line(from, to) => {
                let end = last_line(t, from, to);
                for d in stack.iter().flatten() {
                    if let Some(d) = out.get_mut(*d) {
                        d.end_line = end;
                    }
                }
                opener = None;
                if t.get(from).is_some_and(|x| x.is_op("@")) {
                    decorators.push((from + 1, to));
                    continue;
                }
                let is_async = t.get(from).is_some_and(|x| x.is_name("async"));
                let word = from + usize::from(is_async);
                let class = t.get(word).is_some_and(|x| x.is_name("class"));
                let decos = std::mem::take(&mut decorators);
                if !(class || t.get(word).is_some_and(|x| x.is_name("def"))) {
                    continue;
                }
                let Some(name) = t.get(word + 1).filter(|x| x.kind == Kind::Name) else { continue };
                let line = t.get(from).map_or(0, |x| x.line);
                let owner = stack.iter().rev().flatten().next().and_then(|d| out.get(*d));
                let first_deco = decos.first().and_then(|d| t.get(d.0)).map_or(line, |x| x.line);
                let d = Def {
                    name: name.text.clone(),
                    class,
                    is_async,
                    parents: owner.map(|o| o.parents.iter().chain([&o.name]).cloned().collect()).unwrap_or_default(),
                    in_class: owner.is_some_and(|o| o.class),
                    direct: stack.iter().all(Option::is_some),
                    line,
                    begin: first_deco.min(line),
                    end_line: end,
                    name_at: word + 1,
                    colon_at: find_op(t, word + 1, to, ":").unwrap_or(to),
                    decorators: decos,
                };
                opener = Some(out.len());
                out.push(d);
            }
        }
    }
    out
}

/// `import a.b, c` (one entry per name) or `from ..a import b` (one entry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub module: String,
    /// `from` only: the number of leading dots.
    pub level: usize,
    pub from: bool,
    /// `from` only: the imported names (`*` too), without `as`.
    pub names: Vec<String>,
    pub line: usize,
    pub end_line: usize,
}

/// The simple statements of every logical line, split at `;` and after the `:` of a one-line block.
fn statements(t: &[Tok]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for s in steps(t) {
        let Step::Line(mut from, to) = s else { continue };
        let compound = t.get(from).is_some_and(|x| {
            let word = ["if", "elif", "else", "while", "for", "try", "except", "finally", "with", "def", "class", "async"];
            x.kind == Kind::Name && word.contains(&x.text.as_str())
        });
        if compound && let Some(c) = find_op(t, from, to, ":") {
            out.push((from, c));
            from = c + 1;
        }
        while from < to {
            let end = find_op(t, from, to, ";").unwrap_or(to);
            while from < end && t.get(from).is_some_and(|x| x.kind == Kind::Comment) {
                from += 1;
            }
            if end > from {
                out.push((from, end));
            }
            from = end + 1;
        }
    }
    out
}

/// The imports of the file, in source order.
pub fn imports(t: &[Tok]) -> Vec<Import> {
    let mut out = Vec::new();
    for (from, to) in statements(t) {
        let Some(first) = t.get(from) else { continue };
        let words: Vec<&Tok> = t.get(from + 1..to).unwrap_or_default().iter().filter(|x| x.kind != Kind::Comment).collect();
        let end_line = last_line(t, from, to);
        let name_list = |w: &[&Tok]| -> Vec<String> {
            w.split(|x| x.is_op(","))
                .map(|p| {
                    let kept = p.iter().take_while(|x| !x.is_name("as")).filter(|x| !x.is_op("(") && !x.is_op(")"));
                    kept.map(|x| x.text.as_str()).collect::<String>()
                })
                .filter(|s| !s.is_empty())
                .collect()
        };
        if first.is_name("import") {
            for module in name_list(&words) {
                out.push(Import { module, level: 0, from: false, names: Vec::new(), line: first.line, end_line });
            }
        } else if first.is_name("from") {
            let Some(at) = words.iter().position(|x| x.is_name("import")) else { continue };
            let (head, tail) = words.split_at(at);
            let path: String = head.iter().map(|x| x.text.as_str()).collect();
            let module = path.trim_start_matches('.').to_owned();
            let names = name_list(tail.get(1..).unwrap_or_default());
            out.push(Import { level: path.len() - module.len(), module, from: true, names, line: first.line, end_line });
        }
    }
    out
}

/// The items of `t` that sit inside expressions (strings, calls, comments), f-string fields included.
fn inner(t: &[Tok], doc_at: &[usize], out: &mut Vec<Item>) {
    let mut k = 0;
    while let Some(x) = t.get(k) {
        let next_is_paren = t.get(k + 1).is_some_and(|n| n.is_op("("));
        match &x.kind {
            Kind::Comment => out.push(Item::Comment(x.text.clone(), x.line)),
            Kind::Name if next_is_paren && !is_keyword(&x.text) => {
                let defined = k.checked_sub(1).and_then(|p| t.get(p)).is_some_and(|p| p.is_name("def") || p.is_name("class"));
                if !defined {
                    let mut name = x.text.clone();
                    let mut at = k;
                    let mut line = x.line;
                    while let Some(dot) = at.checked_sub(1).filter(|d| t.get(*d).is_some_and(|x| x.is_op("."))) {
                        name.insert(0, '.');
                        let owner = dot.checked_sub(1).and_then(|o| t.get(o)).filter(|o| o.kind == Kind::Name);
                        let Some(owner) = owner else { break };
                        name.insert_str(0, &owner.text);
                        line = owner.line;
                        at = dot - 1;
                    }
                    out.push(Item::Call(name, line));
                }
            }
            Kind::Str { .. } => {
                // adjacent literals are one constant
                let (line, doc) = (x.line, doc_at.contains(&k));
                let mut lit: Option<String> = None;
                let (mut plain, mut any_bytes) = (true, false);
                let mut nested = Vec::new();
                loop {
                    match t.get(k).map(|x| &x.kind) {
                        Some(Kind::Str { parts, bytes }) => {
                            any_bytes |= *bytes;
                            for p in parts {
                                match p {
                                    Part::Lit(s) => lit.get_or_insert_default().push_str(s),
                                    Part::Spec(s) => out.push(Item::Str(s.clone(), line)),
                                    Part::Expr(e) => {
                                        plain = false;
                                        if let Some(s) = lit.take() {
                                            out.push(Item::Str(s, line));
                                        }
                                        nested.push(e);
                                    }
                                }
                            }
                        }
                        Some(Kind::Comment) => {}
                        _ => break,
                    }
                    k += 1;
                }
                if !any_bytes && (plain || lit.is_some()) {
                    let s = lit.unwrap_or_default();
                    out.push(if doc && plain { Item::Doc(s, line) } else { Item::Str(s, line) });
                }
                for e in nested {
                    inner(e, &[], out);
                }
                continue;
            }
            _ => {}
        }
        k += 1;
    }
}

/// The items of `source`: statements first (definitions, imports, assignments, guard), then strings, comments and
/// calls; each group in source order.
pub fn scan(source: &str) -> Result<Vec<Item>, QErr> {
    let t = tokens(source)?;
    let mut out = Vec::new();
    let all = defs(&t);
    let indent = |at: usize| t.get(at).map_or(0, |x| x.indent);
    for d in &all {
        out.push(Item::Def { name: d.name.clone(), class: d.class, indent: indent(d.name_at), line: d.line });
    }
    out.extend(imports(&t).into_iter().map(|i| Item::Import(".".repeat(i.level) + &i.module, i.line)));
    let stmts = statements(&t);
    // a docstring is a string statement right after a header, or the first statement of the file
    let heads: Vec<usize> = all.iter().map(|d| d.colon_at).collect();
    let mut docs = Vec::new();
    for (n, (from, to)) in stmts.iter().enumerate() {
        let Some(x) = t.get(*from) else { continue };
        let first = n == 0 || n.checked_sub(1).and_then(|p| stmts.get(p)).is_some_and(|p| heads.contains(&p.1));
        let body = t.get(*from..*to).unwrap_or_default();
        if first && body.iter().all(|x| matches!(x.kind, Kind::Str { .. } | Kind::Comment)) {
            docs.push(*from);
        }
        if indent(*from) == 0 && x.kind == Kind::Name && !is_keyword(&x.text) {
            let next = t.get(from + 1);
            if next.is_some_and(|x| x.is_op("=") || x.is_op(":")) {
                out.push(Item::Assign(x.text.clone(), x.line));
            }
        }
        let guard = [body.get(1), body.get(2), body.get(3)];
        if let (true, [Some(a), Some(op), Some(b)]) = (x.is_name("if") && x.indent == 0 && body.len() == 4, guard) {
            let named = |x: &Tok| x.is_name("__name__");
            let main = |x: &Tok| x.str_value() == Some("__main__");
            if op.is_op("==") && ((named(a) && main(b)) || (main(a) && named(b))) {
                out.push(Item::MainGuard(x.line));
            }
        }
    }
    inner(&t, &docs, &mut out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_of_a_module() {
        // checked against `ast` of Python 3.12.6 on the 400 files of the repo (NOTES-RS-04.md § 5)
        let src = "\"\"\"Doc.\"\"\"\nimport os, a.b as c\nfrom ..x import (y,\n    z)\nK = 1\n\n@deco(\"r\")\nclass A(B):\n    'd'\n    async def m(self, q=\"(\"):\n        return sys.exit(f\"n={q:>{w}} {q!r}\" 'e')\n    # c\n\nif __name__ == \"__main__\":\n    main()\n";
        let t = tokens(src).unwrap();
        let d = defs(&t);
        let shown: Vec<(String, usize, usize, usize)> =
            d.iter().map(|d| ([&d.parents[..], std::slice::from_ref(&d.name)].concat().join("."), d.begin, d.line, d.end_line)).collect();
        assert_eq!(shown, vec![("A".into(), 7, 8, 11), ("A.m".into(), 10, 10, 11)]);
        let args = split_args(&t, d.get(1).map_or(0, |d| d.name_at + 1));
        assert_eq!(args.len(), 2);
        let items = scan(src).unwrap();
        for i in [
            Item::Doc("Doc.".into(), 1),
            Item::Doc("d".into(), 9),
            Item::Import("a.b".into(), 2),
            Item::Import("..x".into(), 3),
            Item::Assign("K".into(), 5),
            Item::Call("sys.exit".into(), 11),
            Item::Str("n=".into(), 11),
            Item::Str("e".into(), 11),
            Item::Comment(" c".into(), 12),
            Item::MainGuard(14),
        ] {
            assert!(items.contains(&i), "{i:?} not in {items:?}");
        }
        for wrong in ["x = (", "s = 'a\n", "if aa:\n    b\n  c\n", "a)", "f'{x'"] {
            assert!(tokens(wrong).is_err(), "{wrong}");
        }
    }
}
