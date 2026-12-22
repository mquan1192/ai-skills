//! What `script-skeleton check` needs from a Python source, without `ast` (RS-12; the lexer and the statement
//! checks started as a copy of `qopt::lab::skill_lint::pysyntax`, RS-15). TODO(qlib): move (`qlib::pyscan`).
//!
//! `analyse` returns a syntax error only when it is certain (tokenizer errors and a few statement shapes), else
//! the three facts the rules use: string constants without docstrings, a non-zero exit call, and write calls.

use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct SyntaxErr {
    pub line: usize,
    pub msg: String,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    pub consts: Vec<String>,
    pub nonzero_exit: bool,
    /// Mode string of each `open` for writing; `""` for another writing call.
    pub writes: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum K {
    Name,
    Num,
    Str,
    Op,
    Newline,
    Indent,
    Dedent,
}

struct Tok {
    k: K,
    /// Text of a name, number or operator; the whole literal of a string.
    s: String,
    line: usize,
    depth: usize,
}

impl Tok {
    fn op(&self, s: &str) -> bool {
        self.k == K::Op && self.s == s
    }
    fn name(&self) -> Option<&str> {
        (self.k == K::Name).then_some(self.s.as_str())
    }
    fn plain_name(&self) -> Option<&str> {
        self.name().filter(|n| !KEYWORDS.contains(n))
    }
}

struct Lex {
    toks: Vec<Tok>,
    hard: Option<SyntaxErr>,
    /// The bracket still open at the end.
    open: Option<(char, usize)>,
    unsure: bool,
    nlines: usize,
}

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
    "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];
const SOFT: [&str; 3] = ["match", "case", "type"];
/// Keywords that a statement cannot end with.
const NEEDS_MORE: [&str; 11] = ["and", "as", "assert", "del", "from", "global", "import", "in", "is", "nonlocal", "not"];
const COMPOUND: [&str; 11] = ["if", "elif", "else", "while", "for", "try", "except", "finally", "with", "def", "class"];
const OPS3: [&str; 5] = ["**=", "//=", ">>=", "<<=", "..."];
const OPS2: [&str; 19] = [
    "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", "**", "//", "<<", ">>",
];
const TRAILING: [&str; 29] = [
    "=", "+", "-", "/", "//", "%", "**", "@", "&", "|", "^", "<<", ">>", "<", ">", "<=", ">=", "==", "!=", ".", "->",
    "+=", "-=", "*=", "/=", "//=", "%=", ":=", "~",
];

fn ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || c == '_'
        || (!c.is_ascii() && !c.is_whitespace() && !c.is_control() && c != '\u{feff}' && c != '\u{fffd}')
}

fn is_prefix(word: &str) -> bool {
    let w = word.to_ascii_lowercase();
    matches!(w.as_str(), "r" | "u" | "b" | "f" | "br" | "rb" | "fr" | "rf")
}

enum StrEnd {
    Done(usize),
    Unterminated,
    Unsure,
}

/// Body of a string starting at `i` (after the opening quotes); the index after the closing quotes.
fn scan_str(c: &[char], mut i: usize, q: char, triple: bool, f: bool, line: &mut usize) -> StrEnd {
    loop {
        let Some(&ch) = c.get(i) else { return StrEnd::Unterminated };
        match ch {
            '\\' => {
                if c.get(i + 1) == Some(&'\n') {
                    *line += 1;
                }
                i += 2;
            }
            '\n' => {
                if !triple {
                    return StrEnd::Unterminated;
                }
                *line += 1;
                i += 1;
            }
            _ if ch == q => {
                if !triple {
                    return StrEnd::Done(i + 1);
                }
                if c.get(i + 1) == Some(&q) && c.get(i + 2) == Some(&q) {
                    return StrEnd::Done(i + 3);
                }
                i += 1;
            }
            '{' if f => {
                if c.get(i + 1) == Some(&'{') {
                    i += 2;
                } else {
                    match scan_field(c, i + 1, line) {
                        Some(next) => i = next,
                        None => return StrEnd::Unsure,
                    }
                }
            }
            _ => i += 1,
        }
    }
}

/// A replacement field of an f-string (PEP 701: any quotes inside); the index after its `}`.
fn scan_field(c: &[char], mut i: usize, line: &mut usize) -> Option<usize> {
    let mut depth = 1usize;
    loop {
        let ch = *c.get(i)?;
        match ch {
            '\'' | '"' => {
                let triple = c.get(i + 1) == Some(&ch) && c.get(i + 2) == Some(&ch);
                let start = if triple { i + 3 } else { i + 1 };
                let mut k = i;
                let mut word = String::new();
                while k > 0 {
                    match c.get(k - 1) {
                        Some(p) if p.is_ascii_alphabetic() => {
                            word.insert(0, *p);
                            k -= 1;
                        }
                        _ => break,
                    }
                }
                let nested_f = is_prefix(&word) && word.to_ascii_lowercase().contains('f');
                match scan_str(c, start, ch, triple, nested_f, line) {
                    StrEnd::Done(next) => i = next,
                    _ => return None,
                }
            }
            '(' | '[' | '{' => {
                depth += 1;
                i += 1;
            }
            ')' | ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return None;
                }
                i += 1;
            }
            '}' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            '#' => return None,
            '\n' => {
                *line += 1;
                i += 1;
            }
            ':' if depth == 1 => return scan_spec(c, i + 1, line),
            _ => i += 1,
        }
    }
}

/// The format spec after `:` up to the `}` that closes the field.
fn scan_spec(c: &[char], mut i: usize, line: &mut usize) -> Option<usize> {
    loop {
        match *c.get(i)? {
            '}' => return Some(i + 1),
            '{' => i = scan_field(c, i + 1, line)?,
            '\n' => {
                *line += 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
}

/// A string whose quote is at `quote` (its prefix starts at `start`).
fn string_tok(c: &[char], start: usize, quote: usize, line: &mut usize, lx: &mut Lex, depth: usize) -> Option<usize> {
    let q = *c.get(quote)?;
    let triple = c.get(quote + 1) == Some(&q) && c.get(quote + 2) == Some(&q);
    let body = if triple { quote + 3 } else { quote + 1 };
    let first = *line;
    let f = c.get(start..quote).is_some_and(|p| p.iter().any(|x| x.eq_ignore_ascii_case(&'f')));
    let mut end = scan_str(c, body, q, triple, f, line);
    if matches!(end, StrEnd::Unsure) {
        lx.unsure = true;
        *line = first;
        end = scan_str(c, body, q, triple, false, line);
    }
    match end {
        StrEnd::Done(next) => {
            let s = c.get(start..next).unwrap_or(&[]).iter().collect();
            lx.toks.push(Tok { k: K::Str, s, line: first, depth });
            Some(next)
        }
        _ => {
            if f {
                lx.unsure = true;
            } else {
                let kind = if triple { "triple-quoted string" } else { "string" };
                let at = if triple { c.iter().filter(|&&x| x == '\n').count().max(first) } else { first };
                lx.hard =
                    Some(SyntaxErr { line: first, msg: format!("unterminated {kind} literal (detected at line {at})") });
            }
            None
        }
    }
}

fn lex(src: &str) -> Lex {
    let c: Vec<char> = src.chars().collect();
    let nlines = src.matches('\n').count() + usize::from(!src.is_empty() && !src.ends_with('\n'));
    let mut lx = Lex { toks: Vec::new(), hard: None, open: None, unsure: false, nlines };
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut indents: Vec<usize> = vec![0];
    let (mut i, mut line, mut line_start) = (0usize, 1usize, true);
    let fail = |line: usize, msg: String| Some(SyntaxErr { line, msg });
    let push = |lx: &mut Lex, k: K, s: String, line: usize, depth: usize| lx.toks.push(Tok { k, s, line, depth });
    'main: loop {
        if line_start && stack.is_empty() {
            let (mut col, mut j) = (0usize, i);
            while let Some(&ch) = c.get(j) {
                match ch {
                    ' ' => col += 1,
                    '\t' => col = (col / 8 + 1) * 8,
                    '\u{c}' => col = 0,
                    _ => break,
                }
                j += 1;
            }
            match c.get(j) {
                None => break 'main,
                Some('\n') => {
                    i = j + 1;
                    line += 1;
                    continue 'main;
                }
                Some('#') => {
                    while c.get(j).is_some_and(|&x| x != '\n') {
                        j += 1;
                    }
                    i = j;
                    if c.get(j) == Some(&'\n') {
                        i += 1;
                        line += 1;
                    }
                    continue 'main;
                }
                _ => {}
            }
            i = j;
            line_start = false;
            let top = indents.last().copied().unwrap_or(0);
            if col > top {
                indents.push(col);
                push(&mut lx, K::Indent, String::new(), line, 0);
            } else if col < top {
                while indents.last().is_some_and(|&t| t > col) {
                    indents.pop();
                    push(&mut lx, K::Dedent, String::new(), line, 0);
                }
                if indents.last().copied().unwrap_or(0) != col {
                    lx.hard = fail(line, "unindent does not match any outer indentation level".into());
                    break 'main;
                }
            }
        }
        let Some(&ch) = c.get(i) else { break 'main };
        let depth = stack.len();
        match ch {
            ' ' | '\t' | '\u{c}' => i += 1,
            '\n' => {
                if stack.is_empty() {
                    push(&mut lx, K::Newline, String::new(), line, 0);
                    line_start = true;
                }
                line += 1;
                i += 1;
            }
            '#' => {
                while c.get(i).is_some_and(|&x| x != '\n') {
                    i += 1;
                }
            }
            '\\' => {
                if c.get(i + 1) == Some(&'\n') && c.get(i + 2).is_some() {
                    i += 2;
                    line += 1;
                } else {
                    let msg = if c.get(i + 1).is_none_or(|&x| x == '\n') {
                        "unexpected EOF while parsing"
                    } else {
                        "unexpected character after line continuation character"
                    };
                    lx.hard = fail(line, msg.into());
                    break 'main;
                }
            }
            '(' | '[' | '{' => {
                push(&mut lx, K::Op, ch.to_string(), line, depth);
                stack.push((ch, line));
                i += 1;
            }
            ')' | ']' | '}' => {
                match stack.pop() {
                    Some((o, _)) if matches!((o, ch), ('(', ')') | ('[', ']') | ('{', '}')) => {}
                    Some((o, l)) => {
                        let on = if l == line { String::new() } else { format!(" on line {l}") };
                        lx.hard = fail(
                            line,
                            format!("closing parenthesis '{ch}' does not match opening parenthesis '{o}'{on}"),
                        );
                        break 'main;
                    }
                    None => {
                        lx.hard = fail(line, format!("unmatched '{ch}'"));
                        break 'main;
                    }
                }
                push(&mut lx, K::Op, ch.to_string(), line, stack.len());
                i += 1;
            }
            '\'' | '"' => match string_tok(&c, i, i, &mut line, &mut lx, depth) {
                Some(next) => i = next,
                None => break 'main,
            },
            _ if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) => {
                let start = i;
                let hex = ch == '0' && matches!(c.get(i + 1), Some('x' | 'X'));
                while let Some(&x) = c.get(i) {
                    let sign =
                        matches!(x, '+' | '-') && !hex && i > start && matches!(c.get(i - 1), Some('e' | 'E'));
                    if x.is_ascii_alphanumeric() || x == '_' || x == '.' || sign {
                        i += 1;
                    } else {
                        break;
                    }
                }
                let s = c.get(start..i).unwrap_or(&[]).iter().collect();
                push(&mut lx, K::Num, s, line, depth);
            }
            _ if ident_char(ch) => {
                let start = i;
                while c.get(i).is_some_and(|&x| ident_char(x)) {
                    i += 1;
                }
                let word: String = c.get(start..i).unwrap_or(&[]).iter().collect();
                if matches!(c.get(i), Some('\'' | '"')) && is_prefix(&word) {
                    match string_tok(&c, start, i, &mut line, &mut lx, depth) {
                        Some(next) => i = next,
                        None => break 'main,
                    }
                } else {
                    push(&mut lx, K::Name, word, line, depth);
                }
            }
            _ if ch.is_ascii() && !ch.is_control() => {
                let three: String = c.get(i..i + 3).unwrap_or(&[]).iter().collect();
                let two: String = c.get(i..i + 2).unwrap_or(&[]).iter().collect();
                let op = if OPS3.contains(&three.as_str()) {
                    three
                } else if OPS2.contains(&two.as_str()) {
                    two
                } else if "+-*/%@&|^~<>=:;,.".contains(ch) {
                    ch.to_string()
                } else {
                    lx.hard = fail(line, "invalid syntax".into());
                    break 'main;
                };
                i += op.len();
                push(&mut lx, K::Op, op, line, depth);
            }
            _ => {
                let cp = u32::from(ch);
                lx.hard = fail(
                    line,
                    if ch == '\u{fffd}' {
                        format!("invalid character '{ch}' (U+{cp:04X})")
                    } else {
                        format!("invalid non-printable character U+{cp:04X}")
                    },
                );
                break 'main;
            }
        }
    }
    if lx.hard.is_none() {
        if let Some(&top) = stack.last() {
            lx.open = Some(top);
        } else {
            if lx.toks.last().is_some_and(|t| t.k != K::Newline) {
                push(&mut lx, K::Newline, String::new(), line, 0);
            }
            for _ in 1..indents.len() {
                push(&mut lx, K::Dedent, String::new(), nlines.max(1), 0);
            }
        }
    }
    lx
}

// ---- statement checks ----

fn atom(t: &Tok) -> Option<char> {
    match t.k {
        K::Name if !KEYWORDS.contains(&t.s.as_str()) && !SOFT.contains(&t.s.as_str()) => Some('A'),
        K::Num => Some('N'),
        K::Str => Some('S'),
        _ => None,
    }
}

/// The first certain statement error.
fn parse_error(lx: &Lex) -> Option<SyntaxErr> {
    let toks = &lx.toks;
    let eof_line = lx.nlines.max(1);
    let err = |line: usize, msg: String| Some(SyntaxErr { line, msg });
    let mut i = 0;
    // What the block that must follow belongs to.
    let mut expect_block: Option<String> = None;
    while i < toks.len() {
        let mut indent_line: Option<usize> = None;
        while let Some(t) = toks.get(i) {
            match t.k {
                K::Indent => indent_line = Some(t.line),
                K::Dedent => {}
                _ => break,
            }
            i += 1;
        }
        match (&expect_block, indent_line) {
            (Some(what), None) => {
                return err(toks.get(i).map_or(eof_line, |t| t.line), format!("expected an indented block after {what}"));
            }
            (None, Some(l)) => return err(l, "unexpected indent".into()),
            _ => {}
        }
        expect_block = None;
        if i >= toks.len() {
            break;
        }
        let start = i;
        while toks.get(i).is_some_and(|t| t.k != K::Newline) {
            i += 1;
        }
        let lt = toks.get(start..i).unwrap_or(&[]);
        let nl_line = toks.get(i).map_or(eof_line, |t| t.line);
        let unclosed = lx.open.is_some() && i >= toks.len();
        i += 1;
        if let Some(e) = check_line(lt, nl_line, unclosed) {
            return Some(e);
        }
        if lt.last().is_some_and(|t| t.op(":") && t.depth == 0) {
            let first = lt.first();
            let head = lt.iter().find_map(|t| t.name().filter(|n| *n != "async")).unwrap_or_default();
            let what = match head {
                "def" => "function definition".to_owned(),
                "class" => "class definition".to_owned(),
                h => format!("'{h}' statement"),
            };
            expect_block = Some(format!("{what} on line {}", first.map_or(nl_line, |t| t.line)));
        }
    }
    let what = expect_block?;
    err(eof_line, format!("expected an indented block after {what}"))
}

fn check_line(lt: &[Tok], nl_line: usize, unclosed: bool) -> Option<SyntaxErr> {
    let first = lt.first()?;
    let bad = |line: usize| Some(SyntaxErr { line, msg: "invalid syntax".into() });
    for w in lt.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        // Across lines inside a bracket that never closes, Python reports the bracket.
        if unclosed && a.line != b.line {
            continue;
        }
        if b.op("=") {
            if matches!(a.k, K::Num | K::Str) {
                let msg = "cannot assign to literal here. Maybe you meant '==' instead of '='?";
                return Some(SyntaxErr { line: b.line, msg: msg.into() });
            }
            if (a.k == K::Op && TRAILING.contains(&a.s.as_str())) || a.name().is_some_and(|n| KEYWORDS.contains(&n)) {
                return bad(b.line);
            }
        }
        if (a.op("(") || a.op("{")) && b.op(":") {
            return bad(b.line);
        }
        if (a.op("(") || a.op("[") || a.op("{") || a.op(",")) && b.op(",") {
            return bad(b.line);
        }
        if a.k == K::Op && TRAILING.contains(&a.s.as_str()) && b.op(";") {
            return bad(b.line);
        }
        if let (Some(x), Some(y)) = (atom(a), atom(b))
            && matches!((x, y), (_, 'A' | 'N') | ('A' | 'N', 'S'))
        {
            let msg = if a.s == "print" {
                "Missing parentheses in call to 'print'. Did you mean print(...)?"
            } else if b.depth > 0 {
                "invalid syntax. Perhaps you forgot a comma?"
            } else {
                "invalid syntax"
            };
            return Some(SyntaxErr { line: b.line, msg: msg.into() });
        }
    }
    if unclosed {
        return None;
    }
    if first.name() == Some("from") && !lt.iter().any(|t| t.name() == Some("import")) {
        return bad(nl_line);
    }
    let head = if first.name() == Some("async") { lt.get(1) } else { Some(first) };
    if let Some(h) = head.and_then(Tok::name).filter(|h| COMPOUND.contains(h)) {
        let mut pending = 0usize;
        let mut found = false;
        for t in lt.iter().filter(|t| t.depth == 0) {
            if t.name() == Some("lambda") {
                pending += 1;
            } else if t.op(":") {
                if pending > 0 {
                    pending -= 1;
                } else {
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return Some(SyntaxErr { line: nl_line, msg: "expected ':'".into() });
        }
        let assign = lt.iter().filter(|t| t.depth == 0).take_while(|t| !t.op(":")).find(|t| t.op("="));
        if let Some(eq) = assign.filter(|_| matches!(h, "if" | "elif" | "while")) {
            let msg = "invalid syntax. Maybe you meant '==' or ':=' instead of '='?";
            return Some(SyntaxErr { line: eq.line, msg: msg.into() });
        }
        if h == "def" || h == "class" {
            let at = usize::from(first.name() == Some("async"));
            if let Some(n) = lt.get(at + 1)
                && n.plain_name().is_none()
            {
                return bad(n.line);
            }
        }
    }
    let last = lt.last()?;
    let open_end = last.k == K::Op && TRAILING.contains(&last.s.as_str());
    if open_end || last.name().is_some_and(|n| NEEDS_MORE.contains(&n) || n == "or") {
        return bad(nl_line);
    }
    None
}

// ---- string literals ----

enum Part {
    Lit(String),
    Field(String),
}

struct Literal {
    bytes: bool,
    f: bool,
    parts: Vec<Part>,
}

/// One escape after `\` at `body[i]`; pushes its text and returns the next index.
fn escape(body: &[char], i: usize, bytes: bool, out: &mut String) -> usize {
    let Some(&c) = body.get(i) else {
        out.push('\\');
        return i;
    };
    let simple = match c {
        '\\' | '\'' | '"' => Some(c),
        'a' => Some('\u{7}'),
        'b' => Some('\u{8}'),
        'f' => Some('\u{c}'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        'v' => Some('\u{b}'),
        _ => None,
    };
    if let Some(s) = simple {
        out.push(s);
        return i + 1;
    }
    if c == '\n' {
        return i + 1;
    }
    let (start, radix, max) = match c {
        '0'..='7' => (i, 8, 3),
        'x' => (i + 1, 16, 2),
        'u' if !bytes => (i + 1, 16, 4),
        'U' if !bytes => (i + 1, 16, 8),
        _ => (i, 8, 0),
    };
    let digits: String =
        body.iter().skip(start).take(max).take_while(|d| d.is_digit(radix)).collect();
    match u32::from_str_radix(&digits, radix).ok().and_then(char::from_u32) {
        Some(x) => {
            out.push(x);
            start + digits.len()
        }
        None => {
            out.push('\\');
            out.push(c);
            i + 1
        }
    }
}

/// Text of an f-string or a plain literal body as literal runs and replacement fields.
fn split_body(body: &[char], raw: bool, bytes: bool, f: bool) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut lit = String::new();
    let mut i = 0;
    while let Some(&c) = body.get(i) {
        if c == '\\' && !raw {
            i = escape(body, i + 1, bytes, &mut lit);
            continue;
        }
        if f && (c == '{' || c == '}') {
            if body.get(i + 1) == Some(&c) {
                lit.push(c);
                i += 2;
                continue;
            }
            let mut line = 0;
            if c == '{'
                && let Some(end) = scan_field(body, i + 1, &mut line)
            {
                parts.push(Part::Lit(std::mem::take(&mut lit)));
                parts.push(Part::Field(body.get(i + 1..end - 1).unwrap_or(&[]).iter().collect()));
                i = end;
                continue;
            }
        }
        lit.push(c);
        i += 1;
    }
    parts.push(Part::Lit(lit));
    parts
}

fn literal(s: &str) -> Literal {
    let c: Vec<char> = s.chars().collect();
    let at = c.iter().position(|&x| x == '\'' || x == '"').unwrap_or(0);
    let prefix: String = c.get(..at).unwrap_or(&[]).iter().collect::<String>().to_ascii_lowercase();
    let n = if c.len() >= at + 6 && c.get(at) == c.get(at + 1) && c.get(at) == c.get(at + 2) { 3 } else { 1 };
    let body = c.get(at + n..c.len().saturating_sub(n)).unwrap_or(&[]);
    let (bytes, f) = (prefix.contains('b'), prefix.contains('f'));
    Literal { bytes, f, parts: split_body(body, prefix.contains('r'), bytes, f) }
}

/// Cut a replacement field into `(expression, format spec, "expr=" text)`.
fn field_parts(field: &str) -> (String, String, String) {
    let c: Vec<char> = field.chars().collect();
    let (mut i, mut depth) = (0, 0usize);
    let mut cut = c.len();
    let mut spec = c.len();
    while let Some(&x) = c.get(i) {
        match x {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '\'' | '"' => {
                let mut line = 0;
                if let StrEnd::Done(next) = scan_str(&c, i + 1, x, false, false, &mut line) {
                    i = next;
                    continue;
                }
            }
            ':' if depth == 0 => {
                (cut, spec) = (cut.min(i), i + 1);
                break;
            }
            '!' if depth == 0 && c.get(i + 1) != Some(&'=') => cut = cut.min(i),
            _ => {}
        }
        i += 1;
    }
    let mut expr: String = c.get(..cut).unwrap_or(&[]).iter().collect();
    let mut echo = String::new();
    let t = expr.trim_end();
    if t.ends_with('=') && !["==", "!=", "<=", ">="].iter().any(|op| t.ends_with(op)) {
        echo = expr.clone();
        expr = t.trim_end_matches('=').to_owned();
    }
    (expr, c.get(spec..).unwrap_or(&[]).iter().collect(), echo)
}

/// The constants of one run of adjacent string tokens (implicit concatenation; a `JoinedStr` when one is `f`).
fn string_group(group: &[Tok], facts: &mut Facts, depth: usize) {
    let lits: Vec<Literal> = group.iter().map(|t| literal(&t.s)).collect();
    if lits.iter().any(|l| l.bytes) {
        return;
    }
    let joined = lits.iter().any(|l| l.f);
    let mut run = String::new();
    for part in lits.into_iter().flat_map(|l| l.parts) {
        match part {
            Part::Lit(s) => run.push_str(&s),
            Part::Field(field) => {
                let (expr, spec, echo) = field_parts(&field);
                run.push_str(&echo);
                if !run.is_empty() {
                    facts.consts.push(std::mem::take(&mut run));
                }
                if depth < 20 {
                    let inner = lex(&format!("({expr})"));
                    collect(&inner.toks, &HashSet::new(), facts, depth + 1);
                    for p in split_body(&spec.chars().collect::<Vec<_>>(), false, false, true) {
                        match p {
                            Part::Lit(s) if !s.is_empty() => facts.consts.push(s),
                            Part::Field(f) => collect(&lex(&format!("({f})")).toks, &HashSet::new(), facts, depth + 1),
                            Part::Lit(_) => {}
                        }
                    }
                }
            }
        }
    }
    if !(joined && run.is_empty()) {
        facts.consts.push(run);
    }
}

// ---- calls ----

enum Const {
    Str(String),
    /// `0`, `0.0`, `None`, `False`.
    Falsy,
    Other,
}

/// The value of an argument when `ast` would give an `ast.Constant`.
fn constant(mut a: &[Tok]) -> Option<Const> {
    while a.len() > 2
        && a.first().is_some_and(|t| t.op("("))
        && a.last().is_some_and(|t| t.op(")"))
        && a.iter().skip(1).rev().skip(1).all(|t| t.depth > a.first().map_or(0, |f| f.depth))
    {
        a = a.get(1..a.len() - 1)?;
    }
    if a.iter().all(|t| t.k == K::Str) {
        let lits: Vec<Literal> = a.iter().map(|t| literal(&t.s)).collect();
        if lits.iter().any(|l| l.f) {
            return None;
        }
        if lits.iter().any(|l| l.bytes) {
            return Some(Const::Other);
        }
        let s = lits
            .iter()
            .flat_map(|l| &l.parts)
            .filter_map(|p| if let Part::Lit(s) = p { Some(s.as_str()) } else { None })
            .collect();
        return Some(Const::Str(s));
    }
    let [t] = a else { return None };
    match t.k {
        K::Num => {
            let s = t.s.to_ascii_lowercase().replace('_', "");
            let zero = match s.get(..2) {
                Some("0x" | "0o" | "0b") => s.chars().skip(2).all(|c| c == '0'),
                _ => s.trim_end_matches('j').parse::<f64>() == Ok(0.0),
            };
            Some(if zero { Const::Falsy } else { Const::Other })
        }
        K::Name if t.s == "None" || t.s == "False" => Some(Const::Falsy),
        K::Name if t.s == "True" => Some(Const::Other),
        K::Op if t.s == "..." => Some(Const::Other),
        _ => None,
    }
}

/// The arguments of the call whose `(` is at `open`, split at its commas.
fn call_args(toks: &[Tok], open: usize) -> Vec<&[Tok]> {
    let depth = toks.get(open).map_or(0, |t| t.depth);
    let mut args = Vec::new();
    let mut start = open + 1;
    let mut i = start;
    while let Some(t) = toks.get(i) {
        let close = t.depth == depth && t.op(")");
        if close || (t.depth == depth + 1 && t.op(",")) {
            if i > start {
                args.push(toks.get(start..i).unwrap_or(&[]));
            }
            start = i + 1;
        }
        if close {
            break;
        }
        i += 1;
    }
    args
}

fn call(toks: &[Tok], open: usize, facts: &mut Facts) {
    let back = |n: usize| open.checked_sub(n).and_then(|i| toks.get(i));
    let Some(func) = back(1).and_then(Tok::plain_name) else { return };
    if back(2).and_then(Tok::name).is_some_and(|n| n == "def" || n == "class") {
        return;
    }
    let dotted = back(2).is_some_and(|t| t.op("."));
    let (name, attr) = if dotted { ("", func) } else { (func, "") };
    let owner = if dotted && !back(4).is_some_and(|t| t.op(".")) {
        back(3).and_then(Tok::plain_name).unwrap_or_default()
    } else {
        ""
    };
    let exits = matches!(name, "exit" | "quit" | "SystemExit") || (owner == "sys" && attr == "exit");
    let opens = name == "open" || attr == "open";
    if !exits && !opens {
        let writer = matches!(attr, "write_text" | "write_bytes" | "unlink" | "rmtree" | "move" | "rename" | "remove");
        if writer && (matches!(attr, "write_text" | "write_bytes" | "unlink") || matches!(owner, "os" | "shutil")) {
            facts.writes.push(String::new());
        }
        return;
    }
    let mut positional = Vec::new();
    let mut mode_kw = None;
    for a in call_args(toks, open) {
        let keyword = a.first().and_then(Tok::name).filter(|_| a.get(1).is_some_and(|t| t.op("=")));
        if let Some(k) = keyword {
            if k == "mode"
                && let Some(v) = constant(a.get(2..).unwrap_or(&[]))
            {
                mode_kw = Some(v);
            }
        } else if !a.first().is_some_and(|t| t.op("**")) {
            positional.push(a);
        }
    }
    if exits
        && let Some(first) = positional.first()
        && !matches!(constant(first), Some(Const::Falsy))
    {
        facts.nonzero_exit = true;
    }
    if opens {
        // `Path(...).open("w")` against `open(path, "w")`.
        let at = usize::from(!dotted);
        let by_place = positional.get(at).and_then(|a| constant(a));
        if let Some(Const::Str(mode)) = mode_kw.or(by_place)
            && mode.contains(['w', 'a', 'x'])
        {
            facts.writes.push(mode);
        }
    }
}

// ---- walk ----

/// The index of the string that is the whole statement starting at `i`.
fn docstring_at(toks: &[Tok], mut i: usize) -> Option<usize> {
    while toks.get(i).is_some_and(|t| matches!(t.k, K::Newline | K::Indent)) {
        i += 1;
    }
    let mut parens = 0;
    while toks.get(i).is_some_and(|t| t.op("(")) {
        parens += 1;
        i += 1;
    }
    let start = i;
    while let Some(t) = toks.get(i).filter(|t| t.k == K::Str) {
        let l = literal(&t.s);
        if l.f || l.bytes {
            return None;
        }
        i += 1;
    }
    if i == start {
        return None;
    }
    while parens > 0 && toks.get(i).is_some_and(|t| t.op(")")) {
        parens -= 1;
        i += 1;
    }
    (parens == 0 && toks.get(i).is_none_or(|t| t.k == K::Newline || t.op(";"))).then_some(start)
}

fn docstrings(toks: &[Tok]) -> HashSet<usize> {
    let mut set: HashSet<usize> = docstring_at(toks, 0).into_iter().collect();
    for (i, t) in toks.iter().enumerate() {
        if !matches!(t.name(), Some("def" | "class")) {
            continue;
        }
        let colon = toks.iter().enumerate().skip(i).find(|(_, x)| x.depth == t.depth && x.op(":"));
        if let Some((k, _)) = colon {
            set.extend(docstring_at(toks, k + 1));
        }
    }
    set
}

fn collect(toks: &[Tok], skip: &HashSet<usize>, facts: &mut Facts, depth: usize) {
    let mut i = 0;
    while let Some(t) = toks.get(i) {
        if t.k == K::Str {
            let n = toks.iter().skip(i).take_while(|x| x.k == K::Str).count();
            if !skip.contains(&i) {
                string_group(toks.get(i..i + n).unwrap_or(&[]), facts, depth);
            }
            i += n;
            continue;
        }
        if t.op("(") {
            call(toks, i, facts);
        }
        i += 1;
    }
}

/// `ast.parse` plus the walk of `analyse()`.
pub(super) fn analyse(source: &str) -> Result<Facts, SyntaxErr> {
    if source.contains('\0') {
        return Err(SyntaxErr { line: 0, msg: "source code string cannot contain null bytes".into() });
    }
    let norm = qlib::fs::universal_newlines(source);
    let mut lx = lex(&norm);
    if !lx.unsure {
        if let Some(hard) = lx.hard.take() {
            // CPython reports an earlier indentation error of the parser before a later tokenizer error.
            let indent = parse_error(&lx).filter(|e| e.msg == "unexpected indent" && e.line < hard.line);
            return Err(indent.unwrap_or(hard));
        }
        if let Some(e) = parse_error(&lx) {
            return Err(e);
        }
        if let Some((c, line)) = lx.open {
            return Err(SyntaxErr { line, msg: format!("'{c}' was never closed") });
        }
    }
    let mut facts = Facts::default();
    collect(&lx.toks, &docstrings(&lx.toks), &mut facts, 0);
    Ok(facts)
}
