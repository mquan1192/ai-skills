//! Names that a function gives to its own values: a parameter `render` hides the function `render` of the same file, so a
//! call of it says nothing about that function. Read from the brackets and a few words, for the languages whose call sites
//! can be answered as proven.

use super::scan::Tok;
use super::{Lang, Sym};
use std::collections::{HashMap, HashSet};

/// Tokens between a list of parameters and its body that are looked at: a type of the result.
const TO_BODY: usize = 40;

pub struct Locals<'a> {
    /// First and last token where the name means a value of the function.
    at: HashMap<&'a str, Vec<(usize, usize)>>,
}

impl Locals<'_> {
    pub fn hides(&self, name: &str, i: usize) -> bool {
        self.at.get(name).is_some_and(|list| list.iter().any(|(a, b)| (*a..=*b).contains(&i)))
    }
}

struct Finder<'a, 'b> {
    t: &'a [Tok<'a>],
    close: &'b HashMap<usize, usize>,
    /// Only these matter: functions of the file and imported names.
    names: &'b HashSet<&'a str>,
    defined: &'b HashSet<(usize, &'a str)>,
    /// The innermost bracket around each token, and the innermost `{`.
    outer: Vec<Option<usize>>,
    block: Vec<Option<usize>>,
    out: Locals<'a>,
}

pub fn find<'a>(t: &'a [Tok<'a>], lang: Lang, syms: &[Sym], close: &HashMap<usize, usize>, names: &HashSet<&'a str>, defined: &HashSet<(usize, &'a str)>) -> Locals<'a> {
    let (mut outer, mut block, mut open) = (Vec::with_capacity(t.len()), Vec::with_capacity(t.len()), Vec::<usize>::new());
    let mut blocks: Vec<usize> = Vec::new();
    for (i, tok) in t.iter().enumerate() {
        if matches!(tok.text, ")" | "]" | "}") && open.pop().is_some_and(|o| blocks.last() == Some(&o)) {
            blocks.pop();
        }
        outer.push(open.last().copied());
        block.push(blocks.last().copied());
        if matches!(tok.text, "(" | "[" | "{") {
            open.push(i);
            if tok.text == "{" {
                blocks.push(i);
            }
        }
    }
    let mut f = Finder { t, close, names, defined, outer, block, out: Locals { at: HashMap::new() } };
    if !names.is_empty() {
        match lang {
            Lang::Js => f.js(),
            Lang::Py => f.python(syms),
            Lang::Go => f.go(),
            Lang::Rust => f.rust(),
            _ => {}
        }
    }
    f.out
}

impl<'a> Finder<'a, '_> {
    fn at(&self, i: usize, k: isize) -> &'a str {
        i.checked_add_signed(k).and_then(|i| self.t.get(i)).map_or("", |t| t.text)
    }

    fn add(&mut self, i: usize, span: (usize, usize)) {
        let Some(t) = self.t.get(i).filter(|t| t.is_name() && self.names.contains(t.text) && !self.defined.contains(&(t.line, t.text))) else { return };
        self.out.at.entry(t.text).or_default().push(span);
    }

    fn last(&self) -> usize {
        self.t.len().saturating_sub(1)
    }

    /// The end of the bracket around `i`.
    fn end_of(&self, around: Option<usize>) -> usize {
        around.and_then(|o| self.close.get(&o)).copied().unwrap_or_else(|| self.last())
    }

    /// The first token on a later line: `let x = x();` still calls the function.
    fn next_line(&self, i: usize) -> usize {
        let line = self.t.get(i).map_or(0, |t| t.line);
        self.t.partition_point(|t| t.line <= line)
    }

    /// The `{` of the body behind the token `from`, past the type of the result.
    fn body(&self, from: usize) -> Option<usize> {
        let mut k = from;
        while k < from + TO_BODY {
            match self.at(k, 0) {
                "{" => return Some(k),
                "" | ";" | ")" | "}" | "," => return None,
                "(" | "[" => k = self.close.get(&k)? + 1,
                _ => k += 1,
            }
        }
        None
    }

    /// Names that a pattern or a list of parameters binds. `{ a: b }` binds `b`, `(a: T)` binds `a`.
    fn pattern(&mut self, open: usize, span: (usize, usize)) {
        let Some(end) = self.close.get(&open).copied() else { return };
        for k in open + 1..end {
            let braces = self.outer.get(k).copied().flatten().is_some_and(|o| self.at(o, 0) == "{");
            let binds = match self.at(k, -1) {
                "(" | "," | "{" | "[" | "." | "*" => !(braces && self.at(k, 1) == ":"),
                ":" => braces,
                _ => false,
            };
            if binds {
                self.add(k, span);
            }
        }
    }

    fn js(&mut self) {
        let opens: HashMap<usize, usize> = self.close.iter().map(|(a, b)| (*b, *a)).collect();
        for i in 0..self.t.len() {
            match self.at(i, 0) {
                "=" if self.at(i, 1) == ">" => {
                    let end = if self.at(i, 2) == "{" { self.close.get(&(i + 2)).copied() } else { None };
                    let end = end.unwrap_or_else(|| self.end_of(self.outer.get(i).copied().flatten()));
                    let Some(before) = i.checked_sub(1) else { continue };
                    match opens.get(&before) {
                        Some(open) if self.at(*open, 0) == "(" => self.pattern(*open, (*open, end)),
                        _ => self.add(before, (before, end)),
                    }
                }
                // `function f(a) {`, `method(a) {`, `catch (a) {`
                "(" if !matches!(self.at(i, -1), "if" | "for" | "while" | "switch" | "with" | "") => {
                    let Some(after) = self.close.get(&i).map(|c| c + 1).filter(|c| matches!(self.at(*c, 0), "{" | ":")) else { continue };
                    let named = i.checked_sub(1).and_then(|k| self.t.get(k)).is_some_and(|t| t.is_word() || t.text == ">");
                    if let Some(end) = self.body(after).filter(|_| named).and_then(|b| self.close.get(&b)).copied() {
                        self.pattern(i, (i, end));
                    }
                }
                "const" | "let" | "var" => {
                    let Some(around) = self.block.get(i).copied().flatten() else { continue };
                    let span = (around, self.end_of(Some(around)));
                    if matches!(self.at(i, 1), "{" | "[") { self.pattern(i + 1, span) } else { self.add(i + 1, span) }
                }
                _ => {}
            }
        }
    }

    fn python(&mut self, syms: &[Sym]) {
        let tokens = |s: &Sym, t: &[Tok<'_>]| (t.partition_point(|x| x.line < s.begin), t.partition_point(|x| x.line <= s.end).saturating_sub(1));
        // the whole function: Python has no smaller scope
        let functions: Vec<(usize, usize, usize)> = syms.iter().filter(|s| matches!(&*s.kind, "func" | "method" | "ctor" | "property")).map(|s| {
            let (a, b) = tokens(s, self.t);
            (s.line, a, b)
        }).collect();
        let around = |i: usize| functions.iter().filter(|f| (f.1..=f.2).contains(&i)).min_by_key(|f| f.2 - f.1).map(|f| (f.1, f.2));
        for i in 0..self.t.len() {
            let line = self.t.get(i).map_or(0, |t| t.line);
            let first = i == 0 || i.checked_sub(1).and_then(|k| self.t.get(k)).is_some_and(|b| b.line < line);
            match self.at(i, 0) {
                "def" => {
                    let open = (i + 2..i + TO_BODY).find(|k| self.at(*k, 0) == "(");
                    let span = functions.iter().find(|f| f.0 == line).map(|f| (f.1, f.2));
                    let (Some(open), Some(span)) = (open, span) else { continue };
                    let end = self.close.get(&open).copied().unwrap_or(open);
                    for k in open + 1..end {
                        if self.outer.get(k) == Some(&Some(open)) && matches!(self.at(k, -1), "(" | "," | "*") {
                            self.add(k, span);
                        }
                    }
                }
                "lambda" => {
                    let end = self.next_line(i).saturating_sub(1);
                    let stop = (i + 1..=end).find(|k| self.at(*k, 0) == ":").unwrap_or(end);
                    for k in i + 1..stop {
                        if matches!(self.at(k, -1), "lambda" | "," | "*") {
                            self.add(k, (i, end));
                        }
                    }
                }
                "as" | "for" => {
                    if let Some(span) = around(i) {
                        self.add(i + 1, span);
                    }
                }
                _ if first && self.at(i, 1) == "=" && self.at(i, 2) != "=" && self.outer.get(i) == Some(&None) => {
                    if let Some(span) = around(i) {
                        self.add(i, span);
                    }
                }
                _ => {}
            }
        }
    }

    fn go(&mut self) {
        for i in 0..self.t.len() {
            match self.at(i, 0) {
                "func" => {
                    // `func (r T) name(a, b int)`, `func(a int)`
                    let mut open = i + 1;
                    if self.at(open, 0) == "(" && self.close.get(&open).is_some_and(|c| self.t.get(c + 1).is_some_and(Tok::is_name) && self.at(*c, 2) == "(") {
                        open = self.close.get(&open).map_or(open, |c| c + 2);
                    } else if self.at(open, 0) != "(" {
                        open += 1;
                    }
                    let Some(end) = self.close.get(&open).copied().filter(|_| self.at(open, 0) == "(") else { continue };
                    let Some(last) = self.body(end + 1).and_then(|b| self.close.get(&b)).copied() else { continue };
                    for k in open + 1..end {
                        if self.outer.get(k) == Some(&Some(open)) && matches!(self.at(k, -1), "(" | ",") && self.at(k, 1) != "." {
                            self.add(k, (open, last));
                        }
                    }
                }
                ":" if self.at(i, 1) == "=" => {
                    let span = (self.next_line(i), self.end_of(self.block.get(i).copied().flatten()));
                    let mut k = i;
                    while let Some(name) = k.checked_sub(1) {
                        self.add(name, span);
                        if self.at(name, -1) != "," {
                            break;
                        }
                        k = name - 1;
                    }
                }
                "var" if self.block.get(i).copied().flatten().is_some() => {
                    let span = (self.next_line(i), self.end_of(self.block.get(i).copied().flatten()));
                    self.add(i + 1, span);
                }
                _ => {}
            }
        }
    }

    fn rust(&mut self) {
        for i in 0..self.t.len() {
            match self.at(i, 0) {
                "fn" => {
                    let Some(open) = (i + 2..i + TO_BODY).find(|k| self.at(*k, 0) == "(") else { continue };
                    let Some(end) = self.close.get(&open).copied() else { continue };
                    let Some(last) = self.body(end + 1).and_then(|b| self.close.get(&b)).copied() else { continue };
                    for k in open + 1..end {
                        if self.outer.get(k) == Some(&Some(open)) && self.at(k, 1) == ":" && self.at(k, 2) != ":" && matches!(self.at(k, -1), "(" | "," | "mut") {
                            self.add(k, (open, last));
                        }
                    }
                }
                "let" => {
                    let span = (self.next_line(i), self.end_of(self.block.get(i).copied().flatten()));
                    let stop = (i + 1..i + TO_BODY).find(|k| matches!(self.at(*k, 0), "=" | ";" | ":" | "")).unwrap_or(i);
                    for k in i + 1..stop {
                        if self.at(k, 1) != "(" {
                            self.add(k, span);
                        }
                    }
                }
                "|" if matches!(self.at(i, -1), "(" | "," | "=" | "move" | "{") => {
                    let end = self.end_of(self.outer.get(i).copied().flatten());
                    let stop = (i + 1..i + TO_BODY).find(|k| self.at(*k, 0) == "|").unwrap_or(i);
                    for k in i + 1..stop {
                        if matches!(self.at(k, -1), "|" | "," | "(" | "&" | "mut") {
                            self.add(k, (i, end));
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
