//! Call sites and imports of a source file, read from its words without types: who names which function, and how it is
//! written there. Nothing is resolved here; `crate::code` compares the names with the symbols of the project.

use super::scan::{Cursor, Style, Tok};
use super::locals::{self, Locals};
use super::templates::Kind;
use super::{Lang, Sym, blank, facts, golang, objects, parse_file, scan, templates};
use qlib::re::{StaticRe, flags::M};
use qlib::re_static;
use std::collections::{HashMap, HashSet};

re_static!(pub GO_ALIAS, r#"^[ \t]*(?:import[ \t]+)?([\w.]+)[ \t]+"([^"\n]+)""#, M);
re_static!(
    pub JS_FROM,
    r#"^[ \t]*(?:import|export)\s+(?:type\s+)?([^'";()]*?)\s*\bfrom\s*['"]([^'"\n]+)['"]"#,
    M
);
re_static!(
    pub JS_REQUIRED,
    r#"\b(?:const|let|var)\s+(\{[^}=]*\}|[\w$]+)\s*=\s*(?:await\s+)?(?:require|import)\(\s*['"]([^'"\n]+)['"]"#
);
re_static!(pub JS_DEFAULT, r"^[ \t]*(?:export\s+default\s+(?:(?:async\s+|abstract\s+)?(?:function\b\s*\*?|class\b|interface\b|enum\b)\s*(?!extends\b|implements\b)([A-Za-z_$][\w$]*)|(?:(?:React\.)?(?:memo|forwardRef)|observer|withRouter)\(\s*([A-Za-z_$][\w$]*)\s*\)[ \t]*;?[ \t]*$|([A-Za-z_$][\w$]*)[ \t]*;?[ \t]*$)|module\.exports\s*=\s*([A-Za-z_$][\w$]*)[ \t]*;?[ \t]*$|export\s*\{[^}]*?\b([\w$]+)\s+as\s+default\b)", M);
re_static!(pub PS_DOT, r#"^[ \t]*\.[ \t]+['"]?(?:\$PSScriptRoot|\.|\$\w+)?[\\/]*([\w.\\/-]+\.ps1)"#, M);
re_static!(pub PS_COMMAND, r"(?:^|[|;{(&=]|\breturn\b)[ \t]*(?:&[ \t]*)?([A-Za-z][\w-]*)", M);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 6] {
    [&GO_ALIAS, &JS_FROM, &JS_REQUIRED, &JS_DEFAULT, &PS_DOT, &PS_COMMAND]
}

/// How a name is written at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Form {
    /// `f(…)`
    Free,
    /// `A::f(…)`
    Path,
    /// `x.f(…)`, `x->f(…)`
    Member,
    /// `new T(…)`, `<T …>`
    New,
    /// `f!(…)`
    Macro,
    /// `f` handed on as a value.
    Value,
    /// `A::f` handed on as a value.
    PathValue,
    /// `x.f` handed on as a value.
    MemberValue,
}

impl Form {
    pub fn key(self) -> &'static str {
        match self {
            Form::Free => "f",
            Form::Path => "p",
            Form::Member => "m",
            Form::New => "n",
            Form::Macro => "x",
            Form::Value => "v",
            Form::PathValue => "w",
            Form::MemberValue => "u",
        }
    }

    pub fn of_key(key: &str) -> Form {
        let all = [Form::Path, Form::Member, Form::New, Form::Macro, Form::Value, Form::PathValue, Form::MemberValue];
        all.into_iter().find(|f| f.key() == key).unwrap_or(Form::Free)
    }
}

/// The same name written the same way inside one symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The symbol around it, by its number in `syms`.
    pub source: Option<usize>,
    pub name: String,
    /// What stands in front: `a::B` of `a::B::f`, `x.y` of `x.y.f`, `?` = an expression, empty = nothing, `~` = nothing,
    /// but a value of the function around it has the same name.
    pub qual: String,
    pub form: Form,
    /// The first place.
    pub line: usize,
    pub count: usize,
}

/// `use module::name as alias`. `name`: empty = the module itself, `*` = all it holds.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Import {
    pub alias: String,
    pub module: String,
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct FileCode {
    pub syms: Vec<Sym>,
    /// Not understood to the end.
    pub partial: bool,
    pub calls: Vec<Call>,
    pub imports: Vec<Import>,
}

/// Words that stand in front of a `(` without being a function.
const KEYWORDS: [&str; 74] = [
    "if", "elif", "while", "for", "foreach", "match", "return", "fn", "loop", "let", "in", "as", "move", "switch", "case", "catch",
    "sizeof", "alignof", "typeof", "func", "function", "def", "class", "new", "delete", "throw", "raise", "await", "yield", "lambda",
    "and", "or", "not", "is", "assert", "del", "with", "using", "lock", "nameof", "default", "super", "self", "this", "true", "false",
    "None", "nil", "null", "Some", "Ok", "Err", "defer", "go", "range", "select", "chan", "struct", "interface", "decltype", "noexcept",
    "else", "do", "try", "except", "finally", "async", "import", "require", "from", "pub", "crate", "base", "operator",
];

/// Words that define the name after them.
const DEFINERS: [&str; 16] = [
    "fn", "func", "function", "def", "class", "struct", "enum", "trait", "interface", "type", "mod", "macro_rules", "namespace", "let",
    "union", "impl",
];

/// Words that may stand in front of a call in C, C++ and C#; another word there is a type, and the name is declared.
const BEFORE_CALL: [&str; 22] = [
    "return", "else", "do", "throw", "case", "co_return", "co_await", "co_yield", "await", "in", "is", "as", "and", "or", "not", "new", "delete",
    "when", "yield", "emit", "ref", "out",
];

pub fn is_callable(kind: &str) -> bool {
    matches!(kind, "func" | "method" | "ctor" | "dtor" | "decl" | "macro" | "operator" | "signal" | "slot" | "property")
}

pub fn read(text: &str, lang: Lang) -> FileCode {
    let (syms, partial) = parse_file(text, lang);
    let code = match lang {
        Lang::Rust => scan::blank(text, Style::Rust),
        Lang::Go => scan::blank(text, Style::Go),
        Lang::Py => blank::python(text),
        Lang::Js => blank::js_with_code(text).unwrap_or_default(),
        Lang::Cs => blank::cs(text),
        Lang::Cpp => blank::cpp(text),
        Lang::Ps1 => blank::powershell(text),
        Lang::Java => templates::blank(text, Kind::Java),
        Lang::Kt => templates::blank(text, Kind::Kotlin),
        Lang::Php => templates::blank(text, Kind::Php),
    };
    let cursor = Cursor::with_signs(&code, if matches!(lang, Lang::Js | Lang::Java | Lang::Kt | Lang::Php) { "$" } else { "" });
    let toks = cursor.tokens();
    let mut imports = imports(text, toks, lang);
    imports.sort();
    imports.dedup();
    let mut out = Found { inside: around(&syms, text), at: HashMap::new(), calls: Vec::new() };
    match lang {
        Lang::Ps1 => commands(&code, &syms, &mut out),
        Lang::Java | Lang::Kt | Lang::Php => {
            let owner = out.inside.clone();
            objects::Reader::new(text, toks, lang, &syms, &owner).run(&mut out);
        }
        _ => Reader::new(toks, lang, &syms, &imports).run(&mut out),
    }
    FileCode { calls: out.calls, syms, partial, imports }
}

/// The innermost symbol of every line.
fn around(syms: &[Sym], text: &str) -> Vec<Option<usize>> {
    let mut lines = vec![None; text.matches('\n').count() + 2];
    let mut order: Vec<usize> = (0..syms.len()).collect();
    order.sort_by_key(|i| syms.get(*i).map(|s| (s.begin, std::cmp::Reverse(s.end), s.line)));
    for i in order {
        let Some(s) = syms.get(i) else { continue };
        // a field or constant on the line of a function does not own the line
        for slot in lines.iter_mut().take(s.end + 1).skip(s.begin) {
            *slot = Some(i);
        }
    }
    lines
}

pub struct Found {
    inside: Vec<Option<usize>>,
    at: HashMap<(Option<usize>, String, String, Form), usize>,
    calls: Vec<Call>,
}

impl Found {
    pub fn add(&mut self, name: &str, qual: &str, form: Form, line: usize) {
        let source = self.inside.get(line).copied().flatten();
        let key = (source, name.to_owned(), qual.to_owned(), form);
        if let Some(c) = self.at.get(&key).and_then(|i| self.calls.get_mut(*i)) {
            c.count += 1;
            return;
        }
        self.at.insert(key, self.calls.len());
        self.calls.push(Call { source, name: name.to_owned(), qual: qual.to_owned(), form, line, count: 1 });
    }
}

/// The last part of a qualified name.
pub fn short(name: &str) -> &str {
    super::index::last_part(name)
}

struct Reader<'a> {
    t: &'a [Tok<'a>],
    lang: Lang,
    /// Closing place of every bracket.
    close: HashMap<usize, usize>,
    /// `(line, name)` of the symbols of this file.
    defined: HashSet<(usize, &'a str)>,
    /// Names that can be handed on as a value: functions of this file, and imported ones.
    values: HashSet<&'a str>,
    locals: Locals<'a>,
}

impl<'a> Reader<'a> {
    fn new(t: &'a [Tok<'a>], lang: Lang, syms: &'a [Sym], imports: &'a [Import]) -> Reader<'a> {
        let (mut close, mut open) = (HashMap::new(), Vec::new());
        for (i, tok) in t.iter().enumerate() {
            match tok.text {
                "(" | "[" | "{" => open.push(i),
                ")" | "]" | "}" => {
                    if let Some(from) = open.pop() {
                        close.insert(from, i);
                    }
                }
                _ => {}
            }
        }
        let functions = syms.iter().filter(|s| matches!(&*s.kind, "func" | "macro")).map(|s| short(&s.name));
        let imported = imports.iter().filter(|i| !matches!(i.name.as_str(), "" | "*")).map(|i| i.alias.as_str());
        let defined = syms.iter().map(|s| (s.line, short(&s.name))).collect();
        let values: HashSet<&str> = functions.chain(imported).collect();
        let locals = locals::find(t, lang, syms, &close, &values, &defined);
        Reader { t, lang, close, defined, values, locals }
    }

    /// The text `k` places from `i`; empty outside.
    fn at(&self, i: usize, k: isize) -> &'a str {
        i.checked_add_signed(k).and_then(|i| self.t.get(i)).map_or("", |t| t.text)
    }

    fn c_like(&self) -> bool {
        matches!(self.lang, Lang::Cpp | Lang::Cs)
    }

    /// The place of the `(` of a call whose name stands at `i`, past type arguments.
    fn open(&self, i: usize) -> Option<usize> {
        let mut k = i + 1;
        if self.lang == Lang::Rust && self.at(k, 0) == ":" && self.at(k, 1) == ":" && self.at(k, 2) == "<" {
            k += 2;
        }
        if self.at(k, 0) == "<" && matches!(self.lang, Lang::Rust | Lang::Cpp | Lang::Cs | Lang::Js) {
            k = self.past_types(k)?;
        }
        (self.at(k, 0) == "(").then_some(k)
    }

    /// The place after the `>` that belongs to the `<` at `k`; `None` when this is no list of types.
    fn past_types(&self, mut k: usize) -> Option<usize> {
        let (start, mut depth) = (k, 0usize);
        while k < start + 60 {
            let t = self.t.get(k)?;
            match t.text {
                "<" => depth += 1,
                ">" if matches!(self.at(k, -1), "-" | "=") => {}
                ">" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k + 1);
                    }
                }
                "," | "." | ":" | "[" | "]" | "?" | "*" | "&" | "|" | "'" | "(" | ")" | "-" | "=" => {}
                _ if t.is_word() => {}
                _ => return None,
            }
            k += 1;
        }
        None
    }

    fn run(&self, out: &mut Found) {
        let mut i = 0;
        while let Some(t) = self.t.get(i) {
            // attributes of Rust hold no calls
            if t.text == "#" && self.lang == Lang::Rust {
                let open = i + 1 + usize::from(self.at(i, 1) == "!");
                if self.at(open, 0) == "[" {
                    i = self.close.get(&open).map_or(i + 1, |c| c + 1);
                    continue;
                }
            }
            if t.is_name() {
                self.name(i, *t, out);
            }
            i += 1;
        }
    }

    fn name(&self, i: usize, t: Tok<'a>, out: &mut Found) {
        let before = self.at(i, -1);
        if self.defined.contains(&(t.line, t.text)) && !matches!(before, "." | "(" | "=" | ",") && self.defines(i) {
            return;
        }
        if DEFINERS.contains(&before) {
            return;
        }
        let path = before == ":" && self.at(i, -2) == ":";
        let arrow = before == ">" && self.at(i, -2) == "-" && self.lang == Lang::Cpp;
        let member = arrow || before == "." && self.at(i, -2) != ".";
        let call = self.open(i);
        if self.lang == Lang::Rust && self.at(i, 1) == "!" && matches!(self.at(i, 2), "(" | "[" | "{") {
            out.add(t.text, "", Form::Macro, t.line);
            return;
        }
        if member {
            if call.is_some() {
                out.add(t.text, &self.receiver(i - if arrow { 2 } else { 1 }), Form::Member, t.line);
            } else if !matches!(self.lang, Lang::Rust | Lang::Cpp) && self.handed_on(i) {
                out.add(t.text, &self.receiver(i - 1), Form::MemberValue, t.line);
            }
            return;
        }
        if path {
            let qual = self.path(i - 2);
            if call.is_some() {
                out.add(t.text, &qual, Form::Path, t.line);
            } else if self.is_value(i) && (t.text.starts_with(|c: char| c.is_lowercase()) || self.at(i, -3) == "&") {
                out.add(t.text, &qual, Form::PathValue, t.line);
            }
            return;
        }
        if KEYWORDS.contains(&t.text) {
            return;
        }
        if self.lang == Lang::Js && before == "<" && t.text.starts_with(|c: char| c.is_ascii_uppercase()) {
            let two = i.checked_sub(2).and_then(|k| self.t.get(k));
            // `<Panel …>` is an element, `Array<Panel>` names a type
            if !two.is_some_and(|x| x.text == ")" || x.is_word() && !matches!(x.text, "return" | "default")) {
                out.add(t.text, "", Form::New, t.line);
            }
            return;
        }
        let own = if self.locals.hides(t.text, i) { "~" } else { "" };
        match call {
            Some(_) if before == "new" => out.add(t.text, "", Form::New, t.line),
            Some(open) => {
                let typed = i.checked_sub(1).and_then(|k| self.t.get(k)).is_some_and(|b| b.is_name() && !BEFORE_CALL.contains(&b.text));
                let body = !matches!(self.lang, Lang::Rust | Lang::Go | Lang::Py)
                    && self.close.get(&open).is_some_and(|c| self.at(*c, 1) == "{");
                if !(self.c_like() && typed || body) {
                    out.add(t.text, own, Form::Free, t.line);
                }
            }
            None if self.values.contains(t.text) && self.is_value(i) => out.add(t.text, own, Form::Value, t.line),
            None => {}
        }
    }

    /// Is the name at `i` the one that a symbol of this line gives, not a use of it?
    fn defines(&self, i: usize) -> bool {
        // the first time on its line, outside the brackets of the line
        let Some(t) = self.t.get(i) else { return false };
        let mut k = i;
        while let Some(b) = k.checked_sub(1).and_then(|k| self.t.get(k)).filter(|b| b.line == t.line) {
            if b.text == t.text && !(self.at(k, 0) == ":" || self.at(k, 0) == "~") {
                return false;
            }
            k -= 1;
        }
        true
    }

    /// Does the name at `i` stand alone, as an argument or a value?
    fn is_value(&self, i: usize) -> bool {
        let mut k = i;
        while k >= 3 && self.at(k, -1) == ":" && self.at(k, -2) == ":" {
            k -= 3;
        }
        matches!(self.at(k, -1), "(" | "," | "=" | ":" | "[" | "{" | "&" | "|" | ">" | "?" | "return")
            && matches!(self.at(i, 1), ")" | "," | ";" | "]" | "}" | "." | "")
            || self.lang == Lang::Py && matches!(self.at(i, -1), "=" | "@" | "return") && self.ends_line(i)
            || self.lang == Lang::Js && matches!(self.at(i, -1), "=" | "return") && self.ends_line(i)
    }

    /// Is `a.b.f`, with `f` at `i`, an argument or the value of an assignment: a handler, a callback?
    fn handed_on(&self, i: usize) -> bool {
        let mut k = i;
        while k >= 2 && self.at(k, -1) == "." && self.t.get(k - 2).is_some_and(Tok::is_word) {
            k -= 2;
        }
        let ends = matches!(self.at(i, 1), ")" | "," | ";" | "]" | "}") || matches!(self.lang, Lang::Py | Lang::Js | Lang::Go) && self.ends_line(i);
        let starts = matches!(self.at(k, -1), "(" | "," | "[" | "{" | ":" | "return") || self.at(k, -1) == "=" && !matches!(self.at(k, -2), "=" | "!" | "<" | ">");
        // the type of a field or parameter in Go, `x: T` in the other ones
        k < i && starts && ends
    }

    fn ends_line(&self, i: usize) -> bool {
        match (self.t.get(i), self.t.get(i + 1)) {
            (Some(a), Some(b)) => b.line > a.line,
            _ => true,
        }
    }

    /// What stands in front of the `.` or `->` at `dot`: names joined with `.`, or `?`.
    fn receiver(&self, dot: usize) -> String {
        let mut parts: Vec<&str> = Vec::new();
        let mut k = dot; // the place of the sign
        loop {
            let mut p = k;
            while p > 0 && matches!(self.at(p, -1), "?" | "!") {
                p -= 1;
            }
            let Some(t) = p.checked_sub(1).and_then(|i| self.t.get(i)) else { break };
            if !t.is_word() {
                return "?".into();
            }
            parts.push(t.text);
            p -= 1;
            match self.at(p, -1) {
                "." if self.at(p, -2) != "." => k = p - 1,
                ">" if self.lang == Lang::Cpp && self.at(p, -2) == "-" => k = p - 2,
                ":" if self.at(p, -2) == ":" => return "?".into(),
                _ => break,
            }
            if parts.len() > 5 {
                return "?".into();
            }
        }
        parts.reverse();
        parts.join(".")
    }

    /// The path in front of the `::` at `sign`: `a::B`, type arguments left out; `?` for `<T as U>::f`.
    fn path(&self, sign: usize) -> String {
        let mut parts: Vec<&str> = Vec::new();
        let mut k = sign;
        loop {
            if self.at(k, -1) == ">" {
                let (mut depth, mut p) = (0usize, k);
                while p > 0 {
                    p -= 1;
                    match self.at(p, 0) {
                        ">" if !matches!(self.at(p, -1), "-" | "=") => depth += 1,
                        "<" => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    if depth == 0 || k - p > 60 {
                        break;
                    }
                }
                k = p;
                if self.at(k, -1) == ":" && self.at(k, -2) == ":" {
                    k -= 2;
                }
            }
            let Some(t) = k.checked_sub(1).and_then(|i| self.t.get(i)).filter(|t| t.is_word()) else { break };
            parts.push(t.text);
            k -= 1;
            if !(self.at(k, -1) == ":" && self.at(k, -2) == ":") {
                break;
            }
            k -= 2;
        }
        if parts.is_empty() {
            return "?".into();
        }
        parts.reverse();
        parts.join("::")
    }
}

/// PowerShell calls a function by its bare name at the start of a command.
fn commands(code: &str, syms: &[Sym], out: &mut Found) {
    let defined: HashSet<(usize, &str)> = syms.iter().map(|s| (s.line, s.name.as_str())).collect();
    let Some(re) = PS_COMMAND.get() else { return };
    let (mut line, mut at) = (1, 0);
    for m in re.find_iter(code) {
        let Some((start, _)) = m.group_span(1) else { continue };
        line += code.get(at..start).unwrap_or("").matches('\n').count();
        at = start;
        let name = m.group_str(1);
        let word = name.to_lowercase();
        if KEYWORDS.contains(&word.as_str()) || matches!(word.as_str(), "param" | "filter" | "elseif" | "begin" | "process" | "end") {
            continue;
        }
        if !defined.contains(&(line, name)) {
            out.add(name, "", Form::Free, line);
        }
    }
}

// ---------------------------------------------------------------- imports

fn import(local: &str, module: &str, name: &str) -> Import {
    Import { alias: local.to_owned(), module: module.to_owned(), name: name.to_owned() }
}

fn imports(text: &str, toks: &[Tok<'_>], lang: Lang) -> Vec<Import> {
    let mut out = Vec::new();
    match lang {
        Lang::Rust => rust_uses(toks, &mut out),
        Lang::Py => python_imports(toks, &mut out),
        Lang::Js => js_imports(text, &mut out),
        Lang::Go => {
            let alias: HashMap<&str, &str> = GO_ALIAS.get().map_or_else(HashMap::new, |r| {
                r.find_iter(text).iter().map(|m| (m.group(2).unwrap_or(""), m.group(1).unwrap_or(""))).collect()
            });
            for path in golang::imports(text) {
                let last = |p: &str| p.rsplit('/').next().unwrap_or("").to_owned();
                let plain = last(&path);
                // `example.com/app/v2` is package `app`
                let version = plain.strip_prefix('v').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
                let plain = if version { path.rsplit('/').nth(1).unwrap_or("").to_owned() } else { plain };
                let local = alias.get(path.as_str()).filter(|a| **a != "import").map_or(plain, |a| (*a).to_owned());
                out.push(if local == "." { import("", &path, "*") } else { import(&local, &path, "") });
            }
        }
        Lang::Cpp | Lang::Cs => out.extend(facts::extract(text, lang).imports.iter().map(|m| import("", m, "*"))),
        Lang::Java | Lang::Kt | Lang::Php => out = objects::scan(text, lang).imports,
        Lang::Ps1 => {
            out.extend(facts::extract(text, lang).imports.iter().map(|m| import("", m, "*")));
            if let Some(r) = PS_DOT.get() {
                out.extend(r.find_iter(text).iter().map(|m| import("", &m.group_str(1).replace('\\', "/"), "*")));
            }
        }
    }
    out
}

fn rust_uses(t: &[Tok<'_>], out: &mut Vec<Import>) {
    let mut i = 0;
    while let Some(tok) = t.get(i) {
        let before = i.checked_sub(1).and_then(|k| t.get(k)).map_or("", |b| b.text);
        i += 1;
        if tok.text == "use" && matches!(before, "" | ";" | "}" | "{" | "]" | "pub" | ")") {
            rust_tree(t, &mut i, "", out);
        }
    }
}

fn rust_tree(t: &[Tok<'_>], i: &mut usize, prefix: &str, out: &mut Vec<Import>) {
    let mut parts: Vec<&str> = prefix.split("::").filter(|p| !p.is_empty()).collect();
    let mut local = None;
    while let Some(tok) = t.get(*i) {
        *i += 1;
        match tok.text {
            ":" => {}
            "{" => {
                let base = parts.join("::");
                while t.get(*i).is_some_and(|x| !matches!(x.text, "}" | ";")) {
                    rust_tree(t, i, &base, out);
                    if t.get(*i).is_some_and(|x| x.text == ",") {
                        *i += 1;
                    }
                }
                *i += 1;
                return;
            }
            "as" => {
                local = t.get(*i).map(|x| x.text);
                *i += 1;
            }
            "," | "}" | ";" => {
                *i -= 1;
                break;
            }
            "r" | "#" => {}
            word => parts.push(word),
        }
    }
    let Some(last) = parts.pop() else { return };
    let module = parts.join("::");
    match last {
        "self" if !module.is_empty() => {
            let own = parts.pop().unwrap_or("");
            out.push(import(local.unwrap_or(own), &parts.join("::"), own));
        }
        "*" => out.push(import("", &module, "*")),
        name => out.push(import(local.unwrap_or(name), &module, name)),
    }
}

fn python_imports(t: &[Tok<'_>], out: &mut Vec<Import>) {
    let mut i = 0;
    let starts = |i: usize| i == 0 || t.get(i - 1).zip(t.get(i)).is_some_and(|(a, b)| a.line < b.line || matches!(a.text, ";" | ":"));
    let text = |i: usize| t.get(i).map_or("", |x| x.text);
    while let Some(tok) = t.get(i) {
        let first = starts(i);
        i += 1;
        if !first || !matches!(tok.text, "import" | "from") {
            continue;
        }
        let dotted = |i: &mut usize| {
            let mut name = String::new();
            while t.get(*i).is_some_and(|x| x.text == "." || x.is_word() && !matches!(x.text, "import" | "as")) {
                // two words side by side belong to different things
                if text(*i) != "." && name.ends_with(|c: char| c != '.') {
                    break;
                }
                name.push_str(text(*i));
                *i += 1;
            }
            name
        };
        if tok.text == "import" {
            loop {
                let module = dotted(&mut i);
                if module.is_empty() {
                    break;
                }
                if text(i) == "as" {
                    out.push(import(text(i + 1), &module, ""));
                    i += 2;
                } else {
                    out.push(import(&module, &module, ""));
                }
                if text(i) != "," {
                    break;
                }
                i += 1;
            }
            continue;
        }
        let module = dotted(&mut i);
        if text(i) != "import" {
            continue;
        }
        i += 1;
        let bracket = text(i) == "(";
        i += usize::from(bracket);
        let line = t.get(i).map_or(0, |x| x.line);
        while let Some(name) = t.get(i).filter(|x| (x.is_word() || x.text == "*") && (bracket || x.line == line)) {
            i += 1;
            let mut local = name.text;
            if text(i) == "as" {
                local = text(i + 1);
                i += 2;
            }
            out.push(import(if name.text == "*" { "" } else { local }, &module, name.text));
            if text(i) != "," {
                break;
            }
            i += 1;
        }
    }
}

fn js_imports(text: &str, out: &mut Vec<Import>) {
    let mut clause = |names: &str, module: &str, required: bool| {
        let (plain, braces) = match names.split_once('{') {
            Some((p, b)) => (p, b.split('}').next().unwrap_or("")),
            None => (names, ""),
        };
        for part in plain.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            match part.strip_prefix('*') {
                Some(rest) => out.push(import(rest.trim().strip_prefix("as").unwrap_or("").trim(), module, "")),
                None => out.push(import(part, module, if required { "" } else { "default" })),
            }
        }
        for part in braces.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let part = part.strip_prefix("type ").unwrap_or(part);
            let (name, local) = part.split_once(" as ").or_else(|| part.split_once(':')).unwrap_or((part, part));
            out.push(import(local.trim(), module, name.trim()));
        }
    };
    for (re, required) in [(&JS_FROM, false), (&JS_REQUIRED, true)] {
        for m in re.get().map_or_else(Vec::new, |r| r.find_iter(text)) {
            clause(m.group_str(1), m.group_str(2), required);
        }
    }
    // the default of the file, when it is given by its name
    for m in JS_DEFAULT.get().map_or_else(Vec::new, |r| r.find_iter(text)) {
        let name = [1, 2, 3, 4, 5].iter().find_map(|g| m.group(*g)).unwrap_or("");
        out.push(import("default", "", name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `caller>qual|name form line` of every call.
    fn calls(text: &str, lang: Lang) -> Vec<String> {
        let code = read(text, lang);
        let mut out: Vec<(usize, String)> = code
            .calls
            .iter()
            .map(|c| {
                let from = c.source.and_then(|i| code.syms.get(i)).map_or("", |s| s.name.as_str());
                (c.line, format!("{from}>{}|{} {} {}", c.qual, c.name, c.form.key(), c.line))
            })
            .collect();
        out.sort();
        out.into_iter().map(|x| x.1).collect()
    }

    fn imports(text: &str, lang: Lang) -> Vec<(String, String, String)> {
        read(text, lang).imports.into_iter().map(|i| (i.alias, i.module, i.name)).collect()
    }

    fn import(local: &str, module: &str, name: &str) -> (String, String, String) {
        (local.to_owned(), module.to_owned(), name.to_owned())
    }

    #[test]
    fn text_and_comments_hold_no_calls() {
        assert_eq!(calls("fn a() {\n    // b()\n    let x = \"c()\"; d();\n}\n", Lang::Rust), ["a>|d f 3"]);
        assert_eq!(calls("def a():\n    # b()\n    x = 'c()'\n    d()\n", Lang::Py), ["a>|d f 4"]);
        assert_eq!(calls("function a() {\n  // b()\n  const x = `c()`;\n  d();\n}\n", Lang::Js), ["a>|d f 4"]);
    }

    #[test]
    fn the_way_a_name_is_written_is_kept() {
        let text = "fn a() {\n    x::Y::f(1);\n    s.g();\n    h!(2);\n    list.map(k);\n    list.map(T::k);\n}\n";
        let got = calls(text, Lang::Rust);
        for want in ["a>x::Y|f p 2", "a>s|g m 3", "a>|h x 4", "a>T|k w 6"] {
            assert!(got.iter().any(|g| g == want), "{want}: {got:?}");
        }
    }

    #[test]
    fn the_same_call_twice_is_one_row_with_its_count() {
        let code = read("func a() {\n\tb.C()\n\tb.C()\n}\n", Lang::Go);
        let row = code.calls.iter().find(|c| c.name == "C").unwrap();
        assert_eq!((row.count, row.line, row.qual.as_str()), (2, 2, "b"));
    }

    #[test]
    fn imports_of_each_language() {
        assert_eq!(imports("use a::{self, B, c::D as E};\n", Lang::Rust), [import("B", "a", "B"), import("E", "a::c", "D"), import("a", "", "a")]);
        let py = imports("import os.path as p\nfrom ..x import y as z, w\n", Lang::Py);
        assert!(py.contains(&import("z", "..x", "y")) && py.contains(&import("w", "..x", "w")), "{py:?}");
        let js = imports("import A, { b as c } from './m';\nimport * as n from 'n';\n", Lang::Js);
        assert!(js.contains(&import("c", "./m", "b")) && js.contains(&import("A", "./m", "default")), "{js:?}");
        let go = imports("package m\n\nimport (\n\tx \"example.com/a/b\"\n\t\"example.com/c\"\n)\n", Lang::Go);
        assert!(go.contains(&import("x", "example.com/a/b", "")) && go.contains(&import("c", "example.com/c", "")), "{go:?}");
        assert_eq!(imports("#include \"a/b.h\"\n", Lang::Cpp).first().map(|i| i.1.clone()), Some("a/b.h".to_owned()));
    }

    #[test]
    fn a_name_with_a_dollar_is_one_name() {
        assert_eq!(calls("function a() {\n  $b(1);\n}\n", Lang::Js), ["a>|$b f 2"]);
    }
}
