//! Call sites of Java, Kotlin and PHP. These languages write the types of parameters, fields and many variables in the
//! text, so the type of the value in front of a call is noted with it: `<FileDao>dao` of `dao.find(1)`.

use super::calls::{Form, Found, short};
use super::scan::Tok;
use super::{Lang, Sym, jvm, php};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// Words in front of a `(` that are no function.
const JAVA_WORDS: [&str; 18] = [
    "if", "for", "while", "switch", "catch", "return", "synchronized", "try", "assert", "throw", "new", "super", "this", "do", "else", "case", "yield",
    "instanceof",
];
const KOTLIN_WORDS: [&str; 27] = [
    "if", "for", "while", "when", "catch", "return", "try", "throw", "super", "this", "do", "else", "in", "is", "as", "by", "where", "class", "interface",
    "object", "fun", "val", "var", "true", "false", "null", "constructor",
];
const PHP_WORDS: [&str; 44] = [
    "if", "for", "while", "switch", "catch", "return", "try", "throw", "new", "do", "else", "case", "yield", "function", "fn", "array", "list", "isset",
    "empty", "unset", "echo", "print", "exit", "die", "include", "include_once", "require", "require_once", "match", "declare", "elseif", "foreach", "use",
    "and", "or", "xor", "clone", "instanceof", "static", "class", "true", "false", "null", "from",
];

fn is_keyword(lang: Lang, word: &str) -> bool {
    match lang {
        Lang::Kt => KOTLIN_WORDS.contains(&word),
        Lang::Php => PHP_WORDS.contains(&word),
        _ => JAVA_WORDS.contains(&word),
    }
}
/// Words that stand in front of a call, and never in front of a name that is declared.
const BEFORE_CALL: [&str; 20] = [
    "return", "throw", "else", "do", "case", "assert", "yield", "new", "in", "is", "as", "by", "echo", "print", "and", "or", "xor", "clone", "instanceof",
    "to",
];
const DECLARERS: [&str; 10] = ["fun", "class", "interface", "object", "enum", "record", "trait", "function", "typealias", "namespace"];
/// Calls in a row that are followed.
const MAX_CHAIN: usize = 8;
/// Variables whose value comes from the next variable: `a = b.x(); c = a.y();`.
const MAX_STEPS: usize = 4;

/// What a declared name holds.
#[derive(Clone, Copy)]
enum Value<'a> {
    Type(&'a str),
    /// What the call gives whose `)` stands here.
    Call(usize),
    /// Something else than before, and nothing says of which type.
    Unknown,
}

/// A name and what it holds between two places.
struct Given<'a> {
    at: usize,
    until: usize,
    value: Value<'a>,
}

/// What stands in front of the type parameters of a function in Java.
const BEFORE_PARAMETERS: [&str; 14] = [
    "public", "private", "protected", "static", "final", "abstract", "default", "synchronized", "native", "strictfp", ";", "{", "}", ")",
];
const VISIBILITY: [&str; 5] = ["public", "protected", "private", "readonly", "final"];
/// Words of the value of an assignment that are looked at to find its end.
const MAX_VALUE: usize = 4000;
/// Types without functions of a project.
const PLAIN_TYPES: [&str; 16] = [
    "int", "long", "boolean", "double", "float", "char", "byte", "short", "string", "bool", "array", "iterable", "void", "false", "null", "never",
];

pub fn scan(text: &str, lang: Lang) -> jvm::Scanned {
    if lang == Lang::Php { php::scan(text) } else { jvm::scan(text, lang == Lang::Kt) }
}

/// The names that a symbol declares: where, and with which type.
type Declared<'a> = HashMap<(Option<usize>, &'a str), Vec<Given<'a>>>;

pub struct Reader<'a> {
    /// The file as it is, with comments.
    code: &'a str,
    t: &'a [Tok<'a>],
    lang: Lang,
    syms: &'a [Sym],
    close: HashMap<usize, usize>,
    open: HashMap<usize, usize>,
    /// The bracket around each token.
    inside: Vec<Option<usize>>,
    /// The innermost symbol of every line, and the symbol around each symbol.
    owner: &'a [Option<usize>],
    outer: Vec<Option<usize>>,
    defined: HashSet<(usize, &'a str)>,
    constants: HashSet<(usize, &'a str)>,
    /// Declared names by the symbol they stand in: the place and the type.
    types: Declared<'a>,
    /// Type parameters of the classes and functions of the file, with the type that they must be of.
    parameters: HashMap<&'a str, Option<&'a str>>,
    /// The type that the anonymous class around each token extends: empty when it names none.
    unnamed: Vec<Option<&'a str>>,
    steps: Cell<usize>,
    /// Calls in a row, going back from the one asked for.
    links: Cell<usize>,
}

impl<'a> Reader<'a> {
    pub fn new(code: &'a str, t: &'a [Tok<'a>], lang: Lang, syms: &'a [Sym], owner: &'a [Option<usize>]) -> Reader<'a> {
        let (mut close, mut open, mut stack) = (HashMap::new(), HashMap::new(), Vec::new());
        let mut inside = Vec::with_capacity(t.len());
        for (i, tok) in t.iter().enumerate() {
            if matches!(tok.text, ")" | "]" | "}")
                && let Some(from) = stack.pop()
            {
                close.insert(from, i);
                open.insert(i, from);
            }
            inside.push(stack.last().copied());
            if matches!(tok.text, "(" | "[" | "{") {
                stack.push(i);
            }
        }
        let by_name: HashMap<&str, usize> = syms.iter().enumerate().filter(|s| is_type(&s.1.kind)).map(|(i, s)| (s.name.as_str(), i)).collect();
        let container = |name: &'a str| name.get(..name.len() - short(name).len()).unwrap_or("").trim_end_matches([':', '.']);
        let outer = syms.iter().map(|s| by_name.get(container(&s.name)).copied()).collect();
        let defined = syms.iter().map(|s| (s.line, short(&s.name))).collect();
        let constants = syms.iter().filter(|s| s.kind == "const").map(|s| (s.line, short(&s.name))).collect();
        let mut r = Reader {
            code, t, lang, syms, close, open, inside, owner, outer, defined, constants, types: HashMap::new(), parameters: HashMap::new(), unnamed: Vec::new(),
            steps: Cell::new(0), links: Cell::new(0),
        };
        r.parameters = r.type_parameters();
        r.unnamed = r.unnamed_classes();
        let said = if lang == Lang::Php { r.documented() } else { HashSet::new() };
        let lambdas = r.lambdas();
        for i in 0..t.len() {
            let until = lambdas.get(&i).copied();
            let given = r.declared(i).map(|(name, of)| (name, Value::Type(of))).or_else(|| r.assigned(i));
            let given = given.or_else(|| (until.is_some() || r.unreadable(i)).then(|| (r.at(i).trim_start_matches('$'), Value::Unknown)));
            let Some((name, value)) = given else { continue };
            // a comment in front says more than the value
            if !matches!(value, Value::Type(_)) && said.contains(&i) {
                continue;
            }
            let scope = r.symbol_at(i);
            // in PHP a variable changes its type with its value, after the value was read
            let at = if lang == Lang::Php && r.at(i + 1) == "=" { r.value_end(i + 2) } else { i };
            if r.promoted(i) {
                let class = scope.and_then(|s| r.outer.get(s).copied().flatten());
                r.types.entry((class, name)).or_default().push(Given { at, until: usize::MAX, value });
            }
            r.types.entry((scope, name)).or_default().push(Given { at, until: until.unwrap_or(usize::MAX), value });
        }
        r
    }

    /// `private Order $order` among the parameters of a PHP constructor is a property as well.
    fn promoted(&self, i: usize) -> bool {
        if self.lang != Lang::Php || self.inside.get(i).copied().flatten().is_none_or(|b| self.at(b) != "(") {
            return false;
        }
        let words = (1..12).map(|k| self.back(i, k)).take_while(|w| matches!(*w, "\\" | "?" | "|" | "&") || w.starts_with(|c: char| c.is_alphabetic()));
        words.into_iter().any(|w| VISIBILITY.contains(&w))
    }

    /// The place after the value that starts at `from`.
    fn value_end(&self, from: usize) -> usize {
        let mut k = from;
        while k < self.t.len() && k - from < MAX_VALUE {
            match self.at(k) {
                "(" | "[" | "{" => k = self.close.get(&k).copied().unwrap_or(k),
                ";" | "," | ")" | "]" | "}" => break,
                "<" if self.lang == Lang::Java => {
                    if let Some(end) = self.angle_close(k) {
                        k = end;
                        continue;
                    }
                }
                _ => {}
            }
            k += 1;
        }
        k
    }

    /// The parameters of functions without a name, each with the place where it ends: `x -> x.pay()`, `{ a, b -> … }`,
    /// `fn($x) => …`.
    fn lambdas(&self) -> HashMap<usize, usize> {
        let mut out = HashMap::new();
        for i in 0..self.t.len() {
            if self.lang == Lang::Php {
                if !matches!(self.at(i), "fn" | "function") {
                    continue;
                }
                let open = if self.at(i + 1) == "&" { i + 2 } else { i + 1 };
                let Some(close) = self.close.get(&open).copied().filter(|_| self.at(open) == "(") else { continue };
                let mut k = close + 1;
                let end = loop {
                    match self.at(k) {
                        "(" => k = self.close.get(&k).copied().unwrap_or(k),
                        "{" => break self.close.get(&k).copied(),
                        "=" if self.at(k + 1) == ">" => break Some(self.value_end(k + 2)),
                        ";" | "" => break None,
                        _ => {}
                    }
                    k += 1;
                };
                let own = (open + 1..close).filter(|k| self.at(*k).starts_with('$') && self.inside.get(*k) == Some(&Some(open)));
                out.extend(own.filter_map(|k| Some((k, end?))));
                continue;
            }
            if self.at(i) != "-" || self.at(i + 1) != ">" || i == 0 {
                continue;
            }
            if self.lang == Lang::Kt {
                let Some(open) = self.inside.get(i).copied().flatten().filter(|o| self.at(*o) == "{" && i - o < 60) else { continue };
                let before = if self.back(open, 1) == ")" { self.open.get(&(open - 1)).map_or("", |o| self.back(*o, 1)) } else { self.back(open, 1) };
                let Some(end) = self.close.get(&open).copied().filter(|_| before != "when") else { continue };
                let own = (open + 1..i).filter(|k| self.is_name(*k) && matches!(self.back(*k, 1), "{" | "," | "(") && (matches!(self.at(k + 1), "," | ":" | ")") || k + 1 == i));
                out.extend(own.map(|k| (k, end)));
                continue;
            }
            let end = if self.at(i + 2) == "{" { self.close.get(&(i + 2)).copied().unwrap_or(i) } else { self.value_end(i + 2) };
            if self.is_name(i - 1) && !is_keyword(self.lang, self.at(i - 1)) && self.back(i, 2) != "case" {
                out.insert(i - 1, end);
            } else if let Some(open) = self.open.get(&(i - 1)).copied().filter(|o| self.at(*o) == "(" && !(o.checked_sub(1).is_some_and(|k| self.is_name(k)) && !BEFORE_CALL.contains(&self.back(*o, 1)))) {
                out.extend((open + 1..i - 1).filter(|k| self.is_name(*k) && self.inside.get(*k) == Some(&Some(open)) && matches!(self.at(k + 1), "," | ")")).map(|k| (k, end)));
            }
        }
        out
    }

    /// Does the name at `i` get a value here whose type cannot be read?
    fn unreadable(&self, i: usize) -> bool {
        if !self.is_name(i) {
            return false;
        }
        let (word, before, next) = (self.at(i), self.back(i, 1), self.at(i + 1));
        match self.lang {
            Lang::Kt => {
                let names = is_keyword(self.lang, word) || DECLARERS.contains(&before);
                let among = before == "(" || before == ",";
                let taken = || self.inside.get(i).copied().flatten().is_some_and(|b| self.at(b) == "(" && matches!(self.back(b, 1), "val" | "var" | "for"));
                !names && (matches!(before, "val" | "var") || next == ":" && self.at(i + 2) != ":" && before != ":" || among && (next == "in" || matches!(next, "," | ")")) && taken())
            }
            Lang::Php => {
                if !word.starts_with('$') {
                    return false;
                }
                if next == "=" && !matches!(self.at(i + 2), "=" | ">") {
                    // a copy is of the same type
                    return !(self.at(i + 2) == "clone" && self.at(i + 3) == word);
                }
                // one of two types
                if matches!(next, "," | ")" | "=") && self.known(before).is_some() {
                    return true;
                }
                let before = if before == "&" { self.back(i, 2) } else { before };
                let mut around = self.inside.get(i).copied().flatten();
                let each = |k: usize| self.inside.get(k).copied().flatten().is_some_and(|b| self.back(b, 1) == "foreach");
                if before == "as" || before == ">" && each(i) {
                    return true;
                }
                // `[$a, [$b]] = …`, `list($a) = …`, `foreach ($all as [$a, $b])`
                for _ in 0..3 {
                    let Some(open) = around.filter(|b| self.at(*b) == "[" && !b.checked_sub(1).is_some_and(|k| self.is_name(k) && !is_keyword(self.lang, self.at(k)) || matches!(self.at(k), ")" | "]")) || self.back(*b, 1) == "list") else { return false };
                    let after = self.close.get(&open).copied().unwrap_or(open);
                    if self.at(after + 1) == "=" && !matches!(self.at(after + 2), "=" | ">") || self.back(open, 1) == "as" || self.back(open, 1) == ">" && each(open) {
                        return true;
                    }
                    around = self.inside.get(open).copied().flatten();
                }
                false
            }
            _ => {
                let named = i.checked_sub(1).is_some_and(|k| self.is_name(k) && !BEFORE_CALL.contains(&before) && !matches!(before, "package" | "import" | "break" | "continue"));
                named && (before == "var" || !is_keyword(self.lang, before)) && matches!(next, "=" | ";" | "," | ")" | ":")
            }
        }
    }

    /// `T extends Order` of `class Box<T extends Order>`, `<T : Order>` of a Kotlin function.
    fn type_parameters(&self) -> HashMap<&'a str, Option<&'a str>> {
        let mut out: HashMap<&str, Option<&str>> = HashMap::new();
        if self.lang == Lang::Php {
            return out;
        }
        for i in 0..self.t.len() {
            let before = self.back(i, 1);
            let declares = DECLARERS.contains(&self.back(i, 2)) || before == "fun" || self.lang == Lang::Java && (i == 0 || BEFORE_PARAMETERS.contains(&before));
            let Some(end) = (self.at(i) == "<" && declares).then(|| self.angle_close(i)).flatten() else { continue };
            let mut depth = 0_usize;
            for k in i..end {
                match self.at(k) {
                    "<" => depth += 1,
                    ">" if self.back(k, 1) != "-" => depth = depth.saturating_sub(1),
                    name if depth == 1 && self.is_name(k) && matches!(self.back(k, 1), "<" | "," | "in" | "out" | "reified") && !matches!(name, "in" | "out" | "reified") => {
                        let mut last = k + 2;
                        while self.at(last + 1) == "." && self.is_name(last + 2) {
                            last += 2;
                        }
                        // more than one type is asked for: `T extends A & B`
                        let bound = Some(last).filter(|l| matches!(self.at(k + 1), "extends" | ":") && self.at(l + 1) != "&").and_then(|l| known(self.at(l)));
                        out.entry(name).and_modify(|b| if *b != bound { *b = None }).or_insert(bound);
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// A type that the file names, or the type that a type parameter must be of.
    fn known(&self, name: &'a str) -> Option<&'a str> {
        match self.parameters.get(name) {
            Some(bound) => bound.filter(|b| !self.parameters.contains_key(b)),
            None => known(name),
        }
    }

    /// For each token the type that the anonymous class around it extends.
    fn unnamed_classes(&self) -> Vec<Option<&'a str>> {
        let mut out: Vec<Option<&str>> = Vec::with_capacity(self.t.len());
        for open in &self.inside {
            let of = open.and_then(|o| self.unnamed_class(o).or_else(|| out.get(o).copied().flatten()));
            out.push(of);
        }
        out
    }

    /// `Panel` when `new Panel() {`, `object : Panel() {` or `new class extends Panel {` opens here.
    fn unnamed_class(&self, open: usize) -> Option<&'a str> {
        if self.at(open) != "{" {
            return None;
        }
        let mut k = open.checked_sub(1)?;
        if self.lang == Lang::Java {
            k = self.open.get(&k).filter(|_| self.at(k) == ")")?.checked_sub(1)?;
            if self.at(k) == ">" {
                k = self.angle_open(k)?.checked_sub(1)?;
            }
            return (self.is_name(k) && self.made_with_new(k)).then(|| self.with_holder(k, self.at(k)));
        }
        let mut first = None;
        for _ in 0..40 {
            match self.at(k) {
                ")" => k = *self.open.get(&k)?,
                ">" => k = self.angle_open(k)?,
                "class" if self.lang == Lang::Php => return (self.back(k, 1) == "new" || self.back(k, 2) == "new").then_some(first.unwrap_or("")),
                "object" if self.lang == Lang::Kt => return matches!(self.at(k + 1), ":" | "{").then_some(first.unwrap_or("")).filter(|_| self.back(k, 1) != "companion"),
                "extends" => {
                    let mut last = k + 1;
                    while self.at(last + 1) == "\\" || self.at(last) == "\\" {
                        last += 1;
                    }
                    first = Some(self.with_holder(last, self.at(last)));
                }
                ":" if self.lang == Lang::Kt => {
                    let mut last = k + 1;
                    while self.at(last + 1) == "." {
                        last += 2;
                    }
                    first = Some(self.with_holder(last, self.at(last)));
                }
                "," | "." | "\\" => {}
                _ if self.is_name(k) && !is_keyword(self.lang, self.at(k)) => {}
                _ => return None,
            }
            k = k.checked_sub(1)?;
        }
        None
    }

    fn unnamed_at(&self, i: usize) -> Option<&'a str> {
        self.unnamed.get(i).copied().flatten()
    }

    /// `@var Order`, `@param Order $order`: much PHP says its types only in the comments.
    /// Gives the places of the names that a comment told the type of.
    fn documented(&mut self) -> HashSet<usize> {
        let (mut next, mut said) = (0, HashSet::new());
        for (at, _) in self.code.match_indices("@var ").chain(self.code.match_indices("@param ")) {
            let line = self.code.get(at..).and_then(|c| c.lines().next()).unwrap_or("");
            let mut words = line.split_whitespace().skip(1);
            let Some(of) = words.next().and_then(documented_type) else { continue };
            let named = words.next().filter(|w| w.starts_with('$')).map(|w| w.trim_end_matches("*/").trim_start_matches('$'));
            if self.t.get(next).is_none_or(|t| t.at > at) {
                next = 0;
            }
            next += self.t.get(next..).map_or(0, |t| t.partition_point(|t| t.at < at));
            // the property, or the function that has the parameter
            let mut k = next;
            while matches!(self.at(k), "public" | "protected" | "private" | "static" | "final" | "abstract" | "readonly" | "var" | "function" | "&") || line.starts_with("@var") && self.at(k) == "?" {
                k += 1;
            }
            let name = match (named, self.at(k).strip_prefix('$')) {
                (Some(name), _) => name,
                (None, Some(name)) if line.starts_with("@var") => name,
                _ => continue,
            };
            // the name itself, a little farther on
            let own = |k: &usize| self.at(*k).strip_prefix('$') == Some(name);
            let at = (next..next + 60).take_while(|k| !matches!(self.at(*k), ";" | "")).find(own).unwrap_or(next);
            let scope = self.symbol_at(k);
            said.insert(at);
            let at = if self.at(at + 1) == "=" { self.value_end(at + 2) } else { at };
            self.types.entry((scope, name)).or_default().push(Given { at, until: usize::MAX, value: Value::Type(of) });
        }
        said
    }

    /// `x = order.lines();`: the name, and the call that gives the value.
    fn assigned(&self, i: usize) -> Option<(&'a str, Value<'a>)> {
        let word = self.t.get(i).filter(|t| t.is_name())?.text;
        let (var, member) = match self.lang {
            Lang::Php => (word.starts_with('$'), "-"),
            Lang::Kt => (matches!(self.back(i, 1), "val" | "var"), "."),
            _ => (self.back(i, 1) == "var", "."),
        };
        if !var || self.at(i + 1) != "=" || self.at(i + 2) == "=" {
            return None;
        }
        let (mut k, mut last) = (i + 2, None);
        loop {
            match self.at(k) {
                "(" => {
                    last = self.close.get(&k).copied();
                    k = last?;
                }
                "<" => k = self.angle_close(k)? - 1,
                "-" if self.lang == Lang::Php && self.at(k + 1) == ">" => k += 1,
                "?" if self.at(k + 1) == member => {}
                "." if self.lang == Lang::Php => return None,
                "." | ":" | "!" | "\\" | "{" if self.at(k) != "{" => {}
                _ if self.is_name(k) && (last.is_none() || !matches!(self.back(k, 1), ")")) => {}
                _ => break,
            }
            k += 1;
        }
        let end = last.filter(|e| e + 1 == k)?;
        let ends = match self.lang {
            Lang::Kt => self.t.get(k).is_none_or(|t| self.t.get(end).is_some_and(|e| e.line < t.line)) || self.at(k) == ";",
            _ => self.at(k) == ";",
        };
        ends.then_some((word.trim_start_matches('$'), Value::Call(end)))
    }

    fn symbol_at(&self, i: usize) -> Option<usize> {
        self.t.get(i).and_then(|t| self.owner.get(t.line)).copied().flatten()
    }

    /// The text at a place; empty outside.
    fn at(&self, i: usize) -> &'a str {
        self.t.get(i).map_or("", |t| t.text)
    }

    /// The text `k` places before `i`.
    fn back(&self, i: usize, k: usize) -> &'a str {
        i.checked_sub(k).map_or("", |i| self.at(i))
    }

    fn is_name(&self, i: usize) -> bool {
        self.t.get(i).is_some_and(Tok::is_name)
    }

    /// The `<` that belongs to the `>` at `i`.
    fn angle_open(&self, i: usize) -> Option<usize> {
        let (mut depth, mut k) = (0_usize, i);
        loop {
            match self.at(k) {
                ">" if self.back(k, 1) != "-" => depth += 1,
                "<" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(k);
                    }
                }
                ";" | "{" | "}" => return None,
                _ => {}
            }
            k = k.checked_sub(1).filter(|k| i - k < 80)?;
        }
    }

    /// The place after the `>` that belongs to the `<` at `i`, when only types stand between.
    fn angle_close(&self, i: usize) -> Option<usize> {
        let mut depth = 0_usize;
        for k in i..i + 80 {
            match self.at(k) {
                "<" => depth += 1,
                ">" if self.back(k, 1) == "-" => {}
                ">" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(k + 1);
                    }
                }
                "," | "." | "?" | "[" | "]" | "*" | "&" | "@" | ":" | "-" | "(" | ")" => {}
                _ if self.is_name(k) => {}
                _ => return None,
            }
        }
        None
    }

    /// The name declared at `i` with its type.
    fn declared(&self, i: usize) -> Option<(&'a str, &'a str)> {
        let word = self.t.get(i).filter(|t| t.is_name())?.text;
        let plain = word.trim_start_matches('$');
        // `x = new Order(…)`, `val x = Order(…)`
        let made = |k: usize| {
            let k = if self.at(k) == "new" { k + 1 } else if self.lang == Lang::Kt { k } else { return None };
            let mut last = k;
            while matches!(self.at(last + 1), "." | "\\") && self.is_name(last + 2) {
                last += 2;
            }
            let after = if self.at(last + 1) == "<" { self.angle_close(last + 1)? } else { last + 1 };
            let whole = self.lang != Lang::Kt || self.at(after) == "(" && self.close.get(&(after)).is_some_and(|c| self.at(c + 1) != "." && self.at(c + 1) != "?");
            known(self.at(last)).filter(|_| whole)
        };
        match self.lang {
            Lang::Kt => {
                if DECLARERS.contains(&self.back(i, 1)) || is_keyword(self.lang, word) {
                    return None;
                }
                if self.at(i + 1) == ":" && self.at(i + 2) != ":" {
                    let mut k = i + 2;
                    while self.at(k + 1) == "." && self.is_name(k + 2) {
                        k += 2;
                    }
                    return self.known(self.at(k)).map(|of| (plain, self.with_holder(k, of)));
                }
                (matches!(self.back(i, 1), "val" | "var") && self.at(i + 1) == "=").then(|| made(i + 2)).flatten().map(|of| (plain, of))
            }
            Lang::Php => {
                if !word.starts_with('$') {
                    return None;
                }
                let mut k = i;
                while matches!(self.back(k, 1), "&" | ".") {
                    k -= 1;
                }
                let before = self.back(k, 1);
                // `A|B $x` is one of two types
                if known(before).is_some() && !(self.back(k, 2) == "|" && self.back(k, 3) != "null") {
                    return known(before).map(|of| (plain, self.with_holder(k - 1, of)));
                }
                (self.at(i + 1) == "=").then(|| made(i + 2)).flatten().map(|of| (plain, of))
            }
            _ => {
                // `case Order o -> …`
                let arrow = self.at(i + 1) == "-" && self.at(i + 2) == ">" && i.checked_sub(1).is_some_and(|k| self.is_name(k));
                if !arrow && !matches!(self.at(i + 1), "=" | ";" | "," | ")" | ":" | "[" | "&") {
                    return None;
                }
                let mut k = i.checked_sub(1)?;
                if self.at(k) == "var" {
                    return (self.at(i + 1) == "=").then(|| made(i + 2)).flatten().map(|of| (plain, of));
                }
                // `Order[] x`, `Order... x`
                if self.at(k) == "]" || self.at(k) == "." && self.back(k, 1) == "." {
                    return Some((plain, "array"));
                }
                if self.at(k) == ">" {
                    k = self.angle_open(k)?.checked_sub(1)?;
                }
                self.known(self.at(k)).map(|of| (plain, self.with_holder(k, of)))
            }
        }
    }

    /// `Map.Entry` for the `Entry` at `k`: a type inside another one is known by both.
    fn with_holder(&self, k: usize, name: &'a str) -> &'a str {
        if self.parameters.contains_key(self.at(k)) {
            return name;
        }
        let mut from = k;
        let sign = if self.lang == Lang::Php { "\\" } else { "." };
        // `new \App\Order`: the word in front of the first sign is not a part of the name
        let joined = |k: usize| self.t.get(k).zip(self.t.get(k + 1)).is_some_and(|(a, b)| a.end() == b.at);
        while self.back(from, 1) == sign && from >= 2 && self.is_name(from - 2) && joined(from - 2) {
            from -= 2;
        }
        // `\App\Order` is the full name
        if sign == "\\" && self.back(from, 1) == sign {
            from -= 1;
        }
        let text = self.t.get(from).zip(self.t.get(k)).and_then(|(a, b)| self.code.get(a.at..b.end())).unwrap_or(name);
        if text.contains(char::is_whitespace) { name } else { text }
    }

    /// `=\App\Order` for the `Order` of `new \App\Order()`: the name as it is written; empty for a name alone.
    fn path_before(&self, i: usize) -> String {
        let name = self.at(i);
        let written = if matches!(self.back(i, 1), "." | "\\") { self.with_holder(i, name) } else { name };
        if written == name { String::new() } else { format!("={written}") }
    }

    /// The type that a name was declared with, as seen from `i`.
    fn type_of(&self, name: &str, i: usize, field: bool) -> Option<Value<'a>> {
        let mut scope = self.symbol_at(i);
        let mut first = true;
        for _ in 0..12 {
            if let Some(list) = self.types.get(&(scope, name)).filter(|_| !(field && first)) {
                // the value of `x = x.next()` comes from the `x` before
                let ready = |x: &&Given<'a>| !matches!(x.value, Value::Call(end) if end >= i);
                let before = list.iter().filter(|x| x.at <= i && i <= x.until).filter(ready).max_by_key(|x| x.at);
                // the fields of a class may stand below its functions
                let class = scope.is_none_or(|s| self.syms.get(s).is_some_and(|s| is_type(&s.kind)));
                let later = || list.iter().filter(|x| class && x.until == usize::MAX).find(ready);
                if let Some(found) = before.or_else(later) {
                    return Some(found.value).filter(|v| !matches!(v, Value::Unknown));
                }
            }
            // a property is only reached by `$this->`
            if self.lang == Lang::Php && !field {
                return None;
            }
            first = false;
            scope = Some(self.outer.get(scope?).copied().flatten()?);
        }
        None
    }

    /// The place of the `(` or, in Kotlin, the `{` of a call whose name stands at `i`.
    fn call(&self, i: usize) -> Option<usize> {
        let mut k = i + 1;
        if self.at(k) == "<" && self.lang != Lang::Php {
            k = self.angle_close(k)?;
        }
        let same_line = || self.t.get(k).zip(self.t.get(i)).is_some_and(|(a, b)| a.line == b.line);
        match self.at(k) {
            "(" if self.lang != Lang::Kt || same_line() => Some(k),
            "{" if self.lang == Lang::Kt && same_line() && !self.names_type(i) => Some(k),
            _ => None,
        }
    }

    /// Is the name in front of a `{` a type: `: Order {`, `class A : B(), C {`?
    fn names_type(&self, i: usize) -> bool {
        let mut k = i;
        while self.back(k, 1) == "." && k >= 2 && self.is_name(k - 2) {
            k -= 2;
        }
        let around = self.inside.get(i).copied().flatten();
        match self.back(k, 1) {
            ":" => self.back(k, 2) != ":",
            "," => around.is_none_or(|b| self.at(b) == "{"),
            ">" => self.back(k, 2) == "-",
            "?" | "else" | "try" | "finally" | "do" => false,
            before => DECLARERS.contains(&before),
        }
    }

    pub fn run(&self, out: &mut Found) {
        for (i, t) in self.t.iter().enumerate() {
            if t.is_name() && !t.text.starts_with('$') {
                self.name(i, *t, out);
            }
        }
    }

    fn name(&self, i: usize, t: Tok<'a>, out: &mut Found) {
        let before = self.back(i, 1);
        if matches!(before, "package" | "import" | "namespace") || self.defines(i, t) {
            return;
        }
        let call = self.call(i);
        let upper = t.text.starts_with(|c: char| c.is_ascii_uppercase());
        let two = self.back(i, 2);
        // `Order.class`, `Order::class`, `Order::new`
        let class = |k: usize| matches!(self.at(k), "class" | "new");
        if (t.text == "class" || t.text == "new" && self.lang != Lang::Php) && matches!(before, "." | ":") {
            return;
        }
        // `return@each`, `this@Order`
        if before == "@" && self.lang == Lang::Kt && i.checked_sub(2).and_then(|k| Some(self.t.get(k)?.end() + 1)) == Some(t.at) {
            return;
        }
        if before == ":" && two == ":" {
            let sign = i - 2;
            let form = match (call.is_some(), self.lang) {
                (true, _) => Form::Path,
                (false, Lang::Php) if !upper => return,
                (false, _) => Form::PathValue,
            };
            let qual = self.receiver(sign, i);
            if qual.is_empty() { out.add(t.text, "", Form::Value, t.line) } else { out.add(t.text, &qual, form, t.line) }
            return;
        }
        let arrow = self.lang == Lang::Php && before == ">" && two == "-";
        // `list.<Order>map(…)`
        let typed = if before == ">" && self.lang == Lang::Java { i.checked_sub(1).and_then(|k| self.angle_open(k)).filter(|k| self.back(*k, 1) == ".") } else { None };
        if arrow || before == "." && two != "." && self.lang != Lang::Php || typed.is_some() {
            if call.is_some() {
                let sign = typed.map_or(i - if arrow { 2 } else { 1 }, |k| k - 1);
                if self.made_with_new(i) {
                    out.add(t.text, &self.path_before(i), Form::New, t.line);
                } else {
                    out.add(t.text, &self.receiver(sign, i), Form::Member, t.line);
                }
            } else if upper && !arrow {
                out.add(t.text, &self.receiver(i - 1, i), Form::MemberValue, t.line);
            }
            return;
        }
        // `new self()`
        if self.lang == Lang::Php && matches!(t.text, "self" | "static") && before == "new" {
            let mut own = self.symbol_at(i);
            while let Some(s) = own.and_then(|o| self.syms.get(o)).filter(|s| !is_type(&s.kind)) {
                own = self.outer.get(own.unwrap_or(0)).copied().flatten().filter(|_| !s.name.is_empty());
            }
            if let Some(s) = own.and_then(|o| self.syms.get(o)) {
                out.add(short(&s.name), "", Form::New, t.line);
            }
            return;
        }
        // `@org.junit.Test`, `@get:Name`: the last name counts; `get() = …` is an accessor
        if is_keyword(self.lang, t.text) || before == "@" && matches!(self.at(i + 1), "." | ":") || self.accessor(i, call) {
            return;
        }
        if self.made_with_new(i) {
            out.add(t.text, &self.path_before(i), Form::New, t.line);
            return;
        }
        let annotation = before == "@" || before == "[" && two == "#";
        if annotation || before == ":" && self.back(i, 3) == "@" && self.lang == Lang::Kt {
            out.add(t.text, "", Form::New, t.line);
            return;
        }
        if call.is_some() && (self.lang != Lang::Java || !self.after_type(i)) {
            let path = self.path_before(i);
            // `f()` inside `new Panel() { … }` asks `Panel` first
            match self.unnamed_at(i).filter(|_| path.is_empty() && !upper && self.lang != Lang::Php) {
                Some(of) => out.add(t.text, &format!("<{of}>^"), Form::Free, t.line),
                None => out.add(t.text, &path, Form::Free, t.line),
            }
        } else if upper && (class(i + 2) || !matches!(self.at(i + 1), "=" | ":") || self.at(i + 2) == ":") {
            self.constant(i, t, out);
        }
    }

    /// A type or constant that is named, not called.
    fn constant(&self, i: usize, t: Tok<'a>, out: &mut Found) {
        // the name of a module in front of a type: `App\Order`
        if t.text.starts_with(|c: char| c.is_ascii_uppercase()) && self.at(i + 1) != "\\" && t.text.len() > 1 {
            out.add(t.text, &self.path_before(i), Form::Value, t.line);
        }
    }

    /// `get() = 1`, `set(value) {`, `init {` in Kotlin.
    fn accessor(&self, i: usize, call: Option<usize>) -> bool {
        let Some(open) = call.filter(|_| self.lang == Lang::Kt) else { return false };
        match self.at(i) {
            "init" => self.at(open) == "{",
            "get" | "set" => self.close.get(&open).is_some_and(|c| matches!(self.at(c + 1), "=" | "{" | ":") && self.at(c + 2) != "="),
            _ => false,
        }
    }

    /// Does `new` stand in front of the name, or of the path that ends with it?
    fn made_with_new(&self, i: usize) -> bool {
        let mut k = i;
        while matches!(self.back(k, 1), "." | "\\") && k >= 1 {
            k -= 1;
            if self.is_name(k.wrapping_sub(1)) && self.back(k, 1) != "new" {
                k -= 1;
            }
        }
        self.back(k, 1) == "new" && !matches!(self.at(i + 1), "." | "\\" | "[") && !matches!(self.at(i), "class")
    }

    /// `Type name(`: a declaration of a class inside a function.
    fn after_type(&self, i: usize) -> bool {
        i.checked_sub(1).is_some_and(|k| self.is_name(k) && !BEFORE_CALL.contains(&self.at(k)) || self.at(k) == ">" && self.angle_open(k).is_some_and(|o| self.is_name(o.wrapping_sub(1))) || self.at(k) == "]" && self.back(k, 1) == "[")
    }

    /// Is this the name that a symbol of the line gives?
    fn defines(&self, i: usize, t: Tok<'a>) -> bool {
        let before = self.back(i, 1);
        if DECLARERS.contains(&before) || self.lang == Lang::Php && before == "&" && self.back(i, 2) == "function" {
            return true;
        }
        // `OPEN(1), CLOSED(2);` of an enum
        if self.lang != Lang::Php && self.constants.contains(&(t.line, t.text)) && matches!(before, "" | "," | "{" | "}" | ")") {
            return true;
        }
        if !self.defined.contains(&(t.line, t.text)) || matches!(before, "new" | "return" | "@" | "=" | "(" | ",") || self.lang == Lang::Php {
            return self.lang == Lang::Php && self.defined.contains(&(t.line, t.text)) && matches!(before, "const" | "case");
        }
        let mut k = i;
        let mut word = false;
        while let Some(b) = k.checked_sub(1).and_then(|k| self.t.get(k)).filter(|b| b.line == t.line) {
            if b.text == t.text || matches!(b.text, "=" | "{") && self.lang == Lang::Kt {
                return false;
            }
            word |= matches!(b.text, "fun" | "val" | "var");
            k -= 1;
        }
        // `x.close()` on the line where `close` is given
        word || before != "."
    }

    /// What stands in front of the sign at `sign`, with its type when that is written in the file.
    fn receiver(&self, sign: usize, i: usize) -> String {
        let mut parts: Vec<&str> = Vec::new();
        let mut k = sign;
        loop {
            while matches!(self.back(k, 1), "?" | "!") {
                k -= 1;
            }
            let Some(p) = k.checked_sub(1) else { break };
            let text = self.at(p);
            if matches!(text, ")" | "}") && parts.is_empty() {
                return self.made(p).map_or_else(|| self.chain(p).unwrap_or_else(|| "?".to_owned()), |of| format!("<{of}>"));
            }
            if matches!(text, "\"" | "'") && parts.is_empty() {
                return "<String>".to_owned();
            }
            if text == ">" && parts.is_empty() {
                // `List<Order>::new`
                match self.angle_open(p) {
                    Some(open) => k = open,
                    None => return "?".to_owned(),
                }
                continue;
            }
            if !self.t.get(p).is_some_and(Tok::is_word) {
                return "?".to_owned();
            }
            parts.push(text.trim_start_matches('$'));
            k = p;
            match self.back(k, 1) {
                "." if self.back(k, 2) != "." => k -= 1,
                "\\" => {
                    k -= 1;
                    if !self.is_name(k.wrapping_sub(1)) || self.back(k, 1) == "return" {
                        break;
                    }
                }
                ">" if self.lang == Lang::Php && self.back(k, 2) == "-" => k -= 2,
                ":" if self.back(k, 2) == ":" => return "?".to_owned(),
                _ => break,
            }
            if parts.len() > 6 {
                return "?".to_owned();
            }
        }
        // `Order.class.getName()`
        if parts.first() == Some(&"class") {
            return "<Class>".to_owned();
        }
        parts.reverse();
        let unnamed = self.unnamed_at(i);
        if let (["this" | "super" | "self" | "static" | "parent"], Some(of)) = (parts.as_slice(), unnamed) {
            return format!("<{of}>^");
        }
        let whole = parts.join(".");
        let of = match parts.as_slice() {
            ["this" | "super" | "self" | "static" | "parent"] => None,
            ["this", field] => self.type_of(field, i, unnamed.is_none()),
            [name] => self.type_of(name, i, false),
            _ => None,
        };
        match of {
            Some(Value::Type(of)) => format!("<{of}>{whole}"),
            Some(Value::Call(end)) if self.steps.get() < MAX_STEPS => {
                self.steps.set(self.steps.get() + 1);
                let given = self.chain(end);
                self.steps.set(self.steps.get() - 1);
                given.map_or(whole.clone(), |given| format!("{given}#{whole}"))
            }
            _ => whole,
        }
    }

    /// `order.lines()` for the call that ends at `end`: what it gives is known by the function.
    fn chain(&self, end: usize) -> Option<String> {
        let open = *self.open.get(&end).filter(|_| self.at(end) == ")")?;
        let mut k = open.checked_sub(1)?;
        if self.at(k) == ">" {
            k = self.angle_open(k)?.checked_sub(1)?;
        }
        let name = (self.is_name(k) && !is_keyword(self.lang, self.at(k))).then(|| self.at(k))?;
        let arrow = self.lang == Lang::Php && self.back(k, 1) == ">" && self.back(k, 2) == "-";
        let sign = if arrow || self.back(k, 1) == ":" && self.back(k, 2) == ":" { k - 2 } else { k.wrapping_sub(1) };
        let front = if sign == k - 2 || self.at(sign) == "." && self.lang != Lang::Php {
            // each step of a long chain makes one more row in the index, and asks for all steps before it
            if self.links.get() >= MAX_CHAIN {
                return None;
            }
            self.links.set(self.links.get() + 1);
            let front = self.receiver(sign, k);
            self.links.set(self.links.get() - 1);
            front
        } else {
            return Some(format!("{name}()"));
        };
        let front = front.split('#').next().unwrap_or("");
        (front != "?" && front.matches("()").count() < MAX_CHAIN && front.len() < 100).then(|| format!("{front}.{name}()"))
    }

    /// The type of `new Order(…)`, or of `Order(…)` in Kotlin, that ends at `end`.
    fn made(&self, end: usize) -> Option<&'a str> {
        let mut open = *self.open.get(&end)?;
        // `(new Order(…))->pay()`
        if self.at(open) == "(" && self.back(end, 1) == ")" && self.at(open + 1) == "new" {
            open = *self.open.get(&(end - 1))?;
        }
        let mut k = open.checked_sub(1)?;
        if self.at(k) == ">" {
            k = self.angle_open(k)?.checked_sub(1)?;
        }
        let made = self.is_name(k) && (self.made_with_new(k) || self.lang == Lang::Kt && self.back(k, 1) != ".");
        known(self.at(k)).filter(|_| made)
    }
}

fn is_type(kind: &str) -> bool {
    matches!(kind, "class" | "interface" | "enum" | "record" | "trait")
}

/// `Order` of `?Order`, `Order|null`, `Collection<Order>`; nothing for more than one type.
fn documented_type(text: &str) -> Option<&str> {
    let text = text.strip_prefix("null|").unwrap_or(text).trim_start_matches('?');
    let text = text.strip_suffix("|null").unwrap_or(text);
    let name = text.split('<').next().unwrap_or("");
    if name.ends_with("[]") {
        return Some("array");
    }
    let last = name.rsplit('\\').next().unwrap_or("");
    (name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '\\')) && known(last).is_some() && !is_template(name)).then_some(name)
}

/// `TModel` of `@template TModel`: a type parameter in the comments of PHP.
pub fn is_template(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next() == Some('T') && letters.next().is_some_and(|c| c.is_ascii_uppercase()) && letters.next().is_some_and(|c| c.is_ascii_lowercase())
}

/// A name that can be a type of the project or the language, and no type parameter.
fn known(name: &str) -> Option<&str> {
    let upper = name.starts_with(|c: char| c.is_ascii_uppercase()) && !(name.len() <= 2 && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    (upper || PLAIN_TYPES.contains(&name) || name == "self").then_some(name)
}
