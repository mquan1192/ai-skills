//! Comments and literals of C, C++, C#, TypeScript, JavaScript and PowerShell → spaces, so that no literal content
//! reaches a signature. Line ends and quotes stay; every character keeps its place.

use super::util::{is_alnum, is_word};
use qlib::re::Match;
use qlib::re::flags::S;
use qlib::re_static;

re_static!(
    pub CS_TOKENS,
    r#"//[^\n]*|/\*.*?(?:\*/|\Z)|"""(?:.|\n)*?"""|(?:\$@|@\$|@)"(?:""|[^"])*"|\$?"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?"#,
    S
);
re_static!(
    pub PS_TOKENS,
    r#"@\"\r?\n.*?\r?\n\"@|@'\r?\n.*?\r?\n'@|<#.*?(?:#>|\Z)|#[^\n]*|\"(?:`.|[^\"`])*\"?|'(?:''|[^'])*'?"#,
    S
);

/// One token: a comment keeps its line ends, a literal also its quotes.
fn keep_quotes(m: &Match<'_>) -> String {
    let s = m.as_str();
    let comment = s.starts_with("//") || s.starts_with("/*");
    s.chars().map(|c| if c == '\n' || (!comment && matches!(c, '"' | '\'' | '`')) { c } else { ' ' }).collect()
}

pub fn cs(text: &str) -> String {
    CS_TOKENS.get().map(|r| r.sub_fn(text, 0, keep_quotes)).unwrap_or_default()
}

pub fn powershell(text: &str) -> String {
    PS_TOKENS.get().map(|r| r.sub_fn(text, 0, keep_quotes)).unwrap_or_default()
}

/// Python: comments and the content of strings, triple quoted ones included. The code inside an f-string stays.
pub fn python(text: &str) -> String {
    python_code(text, 0)
}

/// f-strings inside f-strings deeper than this are blank.
const MAX_F: usize = 6;

fn python_code(text: &str, depth: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let end = match c {
            '#' => rest.find('\n').unwrap_or(rest.len()),
            '"' | '\'' => {
                let triple = if c == '"' { "\"\"\"" } else { "'''" };
                let quote = if rest.starts_with(triple) { triple } else { triple.get(..1).unwrap_or("") };
                let head: Vec<char> = text.get(..text.len() - rest.len()).unwrap_or("").chars().rev().take(3).take_while(|c| is_word(*c)).collect();
                let format = head.len() < 3 && head.iter().any(|c| matches!(c, 'f' | 'F' | 't' | 'T')) && head.iter().all(|c| "fFtTrR".contains(*c));
                if format && depth < MAX_F
                    && let Some((end, kept)) = format_string(rest, quote, depth)
                {
                    out.push_str(&kept);
                    rest = rest.get(end..).unwrap_or("");
                    continue;
                }
                python_string(rest, quote)
            }
            _ => 0,
        };
        let taken = rest.get(..end).unwrap_or("");
        if end == 0 {
            out.push(c);
        } else {
            out.extend(taken.chars().map(|x| if x == '\n' || c != '#' && x == c { x } else { ' ' }));
        }
        rest = rest.get(end.max(c.len_utf8())..).unwrap_or("");
    }
    out
}

/// An f-string that `t` starts with: its length, and its text with only the code left, in round brackets.
fn format_string(t: &str, quote: &str, depth: usize) -> Option<(usize, String)> {
    let blank = |s: &str| s.chars().map(|c| if c == '\n' { c } else { ' ' }).collect::<String>();
    let mut out = quote.to_owned();
    let mut k = quote.len();
    loop {
        let rest = t.get(k..)?;
        let c = rest.chars().next()?;
        if rest.starts_with(quote) {
            out.push_str(quote);
            return Some((k + quote.len(), out));
        }
        if quote.len() == 1 && c == '\n' {
            return None;
        }
        let pair = c == '\\' || rest.starts_with("{{") || rest.starts_with("}}");
        if c != '{' || pair {
            let len = c.len_utf8() + if pair { rest.chars().nth(1).map_or(0, char::len_utf8) } else { 0 };
            out.push_str(&blank(rest.get(..len)?));
            k += len;
            continue;
        }
        let (code, whole) = format_code(rest)?;
        out.push('(');
        out.push_str(&python_code(rest.get(1..code)?, depth + 1));
        // `{total:>{width()}}`: the part that says how it is written can hold code as well
        let mut told = rest.get(code..whole - 1)?;
        while let Some((plain, inner)) = told.split_once('{') {
            let Some((end, all)) = format_code(told.get(plain.len()..)?) else { break };
            out.push_str(&blank(plain));
            out.push('(');
            out.push_str(&python_code(inner.get(..end - 1)?, depth + 1));
            out.push_str(&blank(inner.get(end - 1..all - 2)?));
            out.push(')');
            told = told.get(plain.len() + all..)?;
        }
        out.push_str(&blank(told));
        out.push(')');
        k += whole;
    }
}

/// Where the code of a `{…}` ends, and where the bracket ends: `{total(x)!r:>10}`.
fn format_code(t: &str) -> Option<(usize, usize)> {
    let (mut open, mut code, mut k) = (0_usize, None, 0);
    while let Some(c) = t.get(k..)?.chars().next() {
        match c {
            '"' | '\'' if code.is_none() => {
                let rest = t.get(k..)?;
                let triple = if c == '"' { "\"\"\"" } else { "\'\'\'" };
                k += python_string(rest, if rest.starts_with(triple) { triple } else { rest.get(..1)? });
                continue;
            }
            '(' | '[' | '{' => open += 1,
            ')' | ']' | '}' => {
                open = open.checked_sub(1)?;
                if open == 0 {
                    return Some((code.unwrap_or(k), k + 1));
                }
            }
            ':' | '!' if open == 1 && !t.get(k + 1..)?.starts_with('=') => {
                code.get_or_insert(k);
            }
            _ => {}
        }
        k += c.len_utf8();
    }
    None
}

/// Length of the string literal that `t` starts with.
fn python_string(t: &str, quote: &str) -> usize {
    let mut skip = false;
    for (k, c) in t.char_indices().skip(quote.len()) {
        if skip {
            skip = false;
        } else if c == '\\' {
            skip = true;
        } else if quote.len() == 1 && c == '\n' {
            return k;
        } else if t.get(k..).is_some_and(|r| r.starts_with(quote)) {
            return k + quote.len();
        }
    }
    t.len()
}

/// Position after a `"…"` or `'…'` that starts at `i` and ends at its quote, a line end or the end of the text.
fn quoted(t: &[char], i: usize) -> usize {
    let quote = t.get(i).copied();
    let mut j = i + 1;
    while let Some(c) = t.get(j).copied() {
        if Some(c) == quote {
            return j + 1;
        }
        if c == '\n' || (c == '\\' && j + 1 >= t.len()) {
            return j;
        }
        j += if c == '\\' { 2 } else { 1 };
    }
    j.min(t.len())
}

/// Position after a comment that starts at `i`.
fn comment(t: &[char], i: usize) -> Option<usize> {
    if t.get(i) != Some(&'/') {
        return None;
    }
    let rest = t.get(i + 2..)?;
    match t.get(i + 1)? {
        '/' => Some(rest.iter().position(|c| *c == '\n').map_or(t.len(), |k| i + 2 + k)),
        '*' => Some(rest.windows(2).position(|w| w == ['*', '/']).map_or(t.len(), |k| i + 4 + k)),
        _ => None,
    }
}

/// Position after a raw string `u8R"x(…)x"` that starts at `i`.
fn raw_string(t: &[char], i: usize) -> Option<usize> {
    if i.checked_sub(1).and_then(|k| t.get(k)).is_some_and(|c| is_word(*c)) {
        return None;
    }
    let head: String = t.get(i..(i + 4).min(t.len()))?.iter().collect();
    let prefix = ["u8R\"", "uR\"", "UR\"", "LR\"", "R\""].iter().find(|p| head.starts_with(**p))?;
    let from = i + prefix.len();
    let len = t.get(from..)?.iter().take(17).position(|c| *c == '(')?;
    let delimiter = t.get(from..from + len)?;
    if delimiter.iter().any(|c| matches!(c, ')' | '\\' | '"') || qlib::text::is_space(*c)) {
        return None;
    }
    let mut end = vec![')'];
    end.extend(delimiter);
    end.push('"');
    let body = from + len + 1;
    t.get(body..)?.windows(end.len()).position(|w| w == end.as_slice()).map(|k| body + k + end.len())
}

pub fn cpp(text: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(c) = t.get(i).copied() {
        let (end, literal) = if let Some(e) = comment(&t, i) {
            (e, false)
        } else if let Some(e) = matches!(c, 'u' | 'U' | 'L' | 'R').then(|| raw_string(&t, i)).flatten() {
            (e, true)
        } else if c == '"' || (c == '\'' && !i.checked_sub(1).and_then(|k| t.get(k)).is_some_and(char::is_ascii_digit)) {
            (quoted(&t, i), true)
        } else {
            out.push(c);
            i += 1;
            continue;
        };
        for c in t.get(i..end).unwrap_or_default() {
            out.push(if *c == '\n' || (literal && matches!(c, '"' | '\'' | '`')) { *c } else { ' ' });
        }
        i = end;
    }
    out
}

/// Template literals inside templates deeper than this: the file is given up, as Python does at its recursion limit.
const MAX_NESTED: usize = 490;

struct Js {
    t: Vec<char>,
    too_deep: bool,
    /// Text of templates, and comments and literals in their code; only what stands outside is code.
    text: Vec<(usize, usize)>,
    /// The brackets of the code: `${` and `}`.
    code: Vec<(usize, usize)>,
}

impl Js {
    fn at(&self, i: usize) -> Option<char> {
        self.t.get(i).copied()
    }

    /// Can a `/` at `i` start a regular expression, going by what stands before it?
    fn regex_place(&self, i: usize) -> bool {
        let before = self.t.get(..i).unwrap_or_default();
        let Some(j) = before.iter().rposition(|c| !matches!(c, ' ' | '\t' | '\r' | '\n')) else { return true };
        let Some(last) = self.at(j) else { return true };
        if !(is_alnum(last) || matches!(last, '_' | '$')) {
            return "(,=:[!&|?{};+-*%~^".contains(last);
        }
        let start = before.get(..=j).unwrap_or_default().iter().rposition(|c| !(is_alnum(*c) || matches!(c, '_' | '$')));
        let word: String = before.get(start.map_or(0, |k| k + 1)..=j).unwrap_or_default().iter().collect();
        ["return", "typeof", "case", "do", "else", "in", "of", "yield", "await", "void", "delete", "instanceof"]
            .contains(&word.as_str())
    }

    /// Position after a regular expression that starts at `i`.
    fn regex_end(&self, i: usize) -> Option<usize> {
        if !self.regex_place(i) {
            return None;
        }
        let mut j = i + 1;
        let mut class = false;
        while let Some(c) = self.at(j).filter(|c| *c != '\n') {
            match c {
                '\\' => j += 1,
                '[' => class = true,
                ']' => class = false,
                '/' if !class => return Some(j + 1),
                _ => {}
            }
            j += 1;
        }
        None
    }

    fn string(&self, i: usize) -> usize {
        let quote = self.at(i);
        let mut j = i + 1;
        while let Some(c) = self.at(j) {
            if c == '\\' {
                j += 2;
                continue;
            }
            if Some(c) == quote {
                return j + 1;
            }
            if c == '\n' {
                return j;
            }
            j += 1;
        }
        self.t.len()
    }

    /// Position after the template literal that starts at `i`.
    fn template(&mut self, i: usize, depth: usize) -> usize {
        if depth > MAX_NESTED {
            self.too_deep = true;
            return self.t.len();
        }
        let (mut j, mut from) = (i + 1, i + 1);
        while let Some(c) = self.at(j) {
            match c {
                '\\' => j += 2,
                '`' => {
                    self.text.push((from, j));
                    return j + 1;
                }
                '$' if self.at(j + 1) == Some('{') => {
                    self.text.push((from, j));
                    let open = j;
                    j = self.code(j + 2, depth);
                    self.code.push((open, j - 1));
                    from = j;
                }
                _ => j += 1,
            }
        }
        self.text.push((from, self.t.len()));
        self.t.len()
    }

    /// Position after the `}` that closes a `${` whose code starts at `i`.
    fn code(&mut self, i: usize, depth: usize) -> usize {
        let mut braces = 0usize;
        let mut j = i;
        while let Some(c) = self.at(j) {
            match c {
                '/' => {
                    if let Some(e) = comment(&self.t, j) {
                        self.text.push((j, e));
                        j = e;
                        continue;
                    }
                    if j + 1 < self.t.len()
                        && let Some(e) = self.regex_end(j)
                    {
                        self.text.push((j + 1, e - 1));
                        j = e;
                        continue;
                    }
                }
                '\'' | '"' => {
                    let e = self.string(j);
                    self.text.push((j + 1, e.saturating_sub(1).max(j + 1)));
                    j = e;
                    continue;
                }
                '`' => {
                    j = self.template(j, depth + 1);
                    continue;
                }
                '{' => braces += 1,
                '}' => {
                    if braces == 0 {
                        return j + 1;
                    }
                    braces -= 1;
                }
                _ => {}
            }
            j += 1;
        }
        self.t.len()
    }
}

/// `None`: templates nested too deep.
pub fn js(text: &str) -> Option<String> {
    js_blank(text, false)
}

/// The same, but the code in `${…}` stays, in round brackets: calls stand there too.
pub fn js_with_code(text: &str) -> Option<String> {
    js_blank(text, true)
}

fn js_blank(text: &str, with_code: bool) -> Option<String> {
    let mut s = Js { t: text.chars().collect(), too_deep: false, text: Vec::new(), code: Vec::new() };
    let mut out = s.t.clone();
    let mut brackets: Vec<(usize, usize)> = Vec::new();
    let mut wipe = |a: usize, b: usize| {
        for c in out.iter_mut().take(b).skip(a) {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while let Some(c) = s.at(i) {
        if let Some(e) = comment(&s.t, i) {
            wipe(i, e);
            i = e;
            continue;
        }
        match c {
            // an apostrophe in JSX text (don't) starts no string
            '\'' if i.checked_sub(1).and_then(|k| s.at(k)).is_some_and(is_alnum) => i += 1,
            '\'' | '"' => {
                let e = s.string(i);
                wipe(i + 1, if e > i + 1 && s.at(e - 1) == Some(c) { e - 1 } else { e });
                i = e;
            }
            '`' => {
                s.text.clear();
                s.code.clear();
                let e = s.template(i, 0);
                if with_code {
                    s.text.iter().for_each(|(a, b)| wipe(*a, *b));
                    brackets.append(&mut s.code);
                } else {
                    wipe(i + 1, e.saturating_sub(1));
                }
                i = e;
            }
            '/' => match s.regex_end(i) {
                Some(e) => {
                    wipe(i + 1, e - 1);
                    i = e;
                }
                None => i += 1,
            },
            _ => i += 1,
        }
    }
    for (open, close) in brackets {
        for (at, c) in [(open, ' '), (open + 1, '('), (close, ')')] {
            if let Some(slot) = out.get_mut(at) {
                *slot = c;
            }
        }
    }
    if s.too_deep { None } else { Some(out.into_iter().collect()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    // expected values: blank_cpp, blank_cs, blank_js, PS_TOKENS of codemap.py
    #[test]
    fn literals_and_comments() {
        assert_eq!(cpp("a\"b\\\"c\" // x\n'd' 1'000 /* e\nf */ R\"q(a)\"b)q\" z"), "a\"  \" \"     \n' ' 1'000     \n      \"    \"   \" z");
        assert_eq!(cpp("xR\"(a\")"), "xR\"  \")");
        assert_eq!(cs("@\"a\\\" $\"b{c}\" \"\"\"x\"y\"\"\""), " \"  \"  \"    \" \"\"\" \" \"\"\"");
        assert_eq!(js("a = /[/]x/g; b = c / d / e; `x${`y${\"}\"}`}z` + 'q'").as_deref(), Some("a = /    /g; b = c / d / e; `              ` + ' '"));
        assert_eq!(js("<p>don't</p> // it's").as_deref(), Some("<p>don't</p>        "));
        assert_eq!(powershell("\"a`\"b\" # don't\n@'\nx\n'@"), "\" `\" \"      ' \n '\n \n' ");
        assert_eq!(js(&"`${".repeat(2000)), None);
    }
}
