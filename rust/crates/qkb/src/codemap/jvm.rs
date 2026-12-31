//! Declarations of a Java or Kotlin file: types, their members, and the package level. Bodies and values are skipped, so
//! that a class or function inside a function is not listed.
//!
//! Where a Kotlin statement ends at a line end follows the rules of the scanner of tree-sitter-kotlin.

use super::calls::Import;
use super::scan::{Cursor, Tok};
use super::templates::{self, Kind};
use super::util::sl;
use super::{Sym, clean_sig};

const JAVA_MODIFIERS: [&str; 12] = [
    "public", "protected", "private", "static", "final", "abstract", "native", "synchronized", "transient", "volatile", "strictfp", "default",
];
const KOTLIN_MODIFIERS: [&str; 28] = [
    "public", "private", "protected", "internal", "open", "abstract", "final", "sealed", "data", "inner", "value", "inline", "infix", "operator",
    "suspend", "tailrec", "external", "override", "lateinit", "const", "enum", "annotation", "companion", "expect", "actual", "noinline",
    "crossinline", "vararg",
];

/// What a scan of a file gives.
pub struct Scanned {
    pub syms: Vec<Sym>,
    pub partial: bool,
    pub imports: Vec<Import>,
}

struct Scan<'a> {
    c: Cursor<'a>,
    source: &'a str,
    kotlin: bool,
    syms: Vec<Sym>,
    imports: Vec<Import>,
    depth: usize,
}

/// Types inside types, deeper than this, are skipped.
const MAX_DEPTH: usize = 60;

/// The heading of a class with a long constructor: what stands after it, the classes above, must not be cut off.
fn without_parameters(sig: &str) -> String {
    let long = sig.split_whitespace().map(|w| w.len() + 1).sum::<usize>() > 190;
    match (long, sig.find('('), sig.rfind(") :").or_else(|| sig.rfind("):"))) {
        (true, Some(open), Some(close)) if open < close => format!("{}(…{}", sl(sig, 0, open), sl(sig, close, sig.len())),
        _ => sig.to_owned(),
    }
}

/// The type whose body is read.
struct Owner<'a> {
    name: &'a str,
    /// Its last part.
    short: &'a str,
    interface: bool,
}

pub fn scan(text: &str, kotlin: bool) -> Scanned {
    let code = templates::blank(text, if kotlin { Kind::Kotlin } else { Kind::Java });
    let c = Cursor::with_signs(&code, "$");
    let mut s = Scan { c, source: text, kotlin, syms: Vec::new(), imports: Vec::new(), depth: 0 };
    let file = Owner { name: "", short: "", interface: false };
    while !s.c.at_end() {
        s.members(&file);
        if s.c.eat("}") {
            s.c.partial = true;
        }
    }
    Scanned { syms: s.syms, partial: s.c.partial, imports: s.imports }
}

impl<'a> Scan<'a> {
    /// The members of a type, up to its `}`.
    fn members(&mut self, owner: &Owner<'_>) {
        while !self.c.at_end() && !self.c.is("}") {
            let start = self.c.i;
            if self.kotlin { self.kotlin_member(owner) } else { self.java_member(owner) }
            if self.c.i == start {
                self.c.skip();
            }
        }
    }

    fn body(&mut self, owner: &Owner<'_>) {
        if self.depth >= MAX_DEPTH {
            self.c.partial = true;
            return self.c.skip_group();
        }
        self.depth += 1;
        self.c.i += 1;
        self.members(owner);
        if !self.c.eat("}") {
            self.c.partial = true;
        }
        self.depth -= 1;
    }

    fn add(&mut self, owner: &str, name: Tok<'a>, kind: &'static str, first: Tok<'a>, sig: &str) -> usize {
        self.add_named(owner, &self.written(name), kind, (name.line, first.line), sig)
    }

    fn add_named(&mut self, owner: &str, name: &str, kind: &'static str, (line, begin): (usize, usize), sig: &str) -> usize {
        let full = if owner.is_empty() { name.to_owned() } else { format!("{owner}.{name}") };
        let end = self.c.before().line.max(line);
        self.syms.push(Sym::new(&full, kind, line, begin, end, clean_sig(sig)));
        self.syms.len() - 1
    }

    /// The name as it stands in the source: `` `it is empty` `` is one word in the code that is read here.
    fn written(&self, name: Tok<'a>) -> String {
        let from = name.at + usize::from(name.text.starts_with('_') && self.source.get(name.at..).is_some_and(|t| t.starts_with('`')));
        let own = sl(self.source, from, name.end());
        if own.contains(['.', ':']) { name.text.to_owned() } else { own.to_owned() }
    }

    fn end_at_present(&mut self, k: usize) {
        let end = self.c.before().line;
        if let Some(s) = self.syms.get_mut(k) {
            s.end = s.end.max(end);
        }
    }

    /// `<…>`, with the lists inside it. `->` closes nothing.
    fn angles(&mut self) {
        let mut depth = 0_usize;
        while !self.c.at_end() {
            match self.c.peek(0).text {
                "<" => depth += 1,
                ">" if self.c.before().text != "-" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        self.c.i += 1;
                        return;
                    }
                }
                "{" | "}" | ";" | ")" => return,
                "(" | "[" => {
                    self.c.skip_group();
                    continue;
                }
                _ => {}
            }
            self.c.i += 1;
        }
    }

    /// `a.b.C`
    fn dotted(&mut self) -> String {
        let mut out = String::new();
        while self.c.peek(0).is_name() && (out.is_empty() || out.ends_with('.')) {
            out.push_str(self.c.next().text);
            if self.c.is(".") && (self.c.peek(1).is_name() || self.c.peek(1).text == "*") {
                self.c.i += 1;
                out.push('.');
            }
        }
        out
    }

    /// `package a.b`, `import a.b.C`, `import static a.b.C.f`, `import a.b.*`, `import a.b.C as D`
    fn head_line(&mut self) {
        let word = self.c.next();
        if word.text == "import" && !self.kotlin {
            self.c.eat("static");
            self.c.eat("module");
        }
        let path = self.dotted();
        let add = |alias: &str, module: &str, name: &str| Import { alias: alias.to_owned(), module: module.to_owned(), name: name.to_owned() };
        if word.text == "package" {
            self.imports.push(add("", &path, ""));
            return;
        }
        if self.c.eat("*") {
            self.imports.push(add("", path.trim_end_matches('.'), "*"));
        } else if let Some((module, name)) = path.rsplit_once('.') {
            let local = if self.c.eat("as") { self.c.next().text } else { name };
            self.imports.push(add(local, module, name));
        }
    }

    /// `@Name`, `@a.b.Name(…)`, `@get:Name`, `@[A B]`
    fn annotation(&mut self) {
        self.c.i += 1;
        if self.c.is("[") {
            return self.c.skip_group();
        }
        self.dotted();
        if self.kotlin && self.c.eat(":") {
            if self.c.is("[") {
                return self.c.skip_group();
            }
            self.dotted();
        }
        if self.kotlin && self.c.is("<") {
            self.angles();
        }
        // in Kotlin a bracket after a space belongs to the next thing
        if self.c.is("(") && (!self.kotlin || self.c.before().end() == self.c.peek(0).at) {
            self.c.skip_group();
        }
    }

    // ------------------------------------------------------------ Java

    fn java_member(&mut self, owner: &Owner<'_>) {
        if self.c.eat(";") {
            return;
        }
        let first = self.c.peek(0);
        if owner.name.is_empty() && matches!(first.text, "package" | "import") {
            return self.head_line();
        }
        let mut start = first.at;
        let mut constant = owner.interface;
        loop {
            let t = self.c.peek(0);
            if t.text == "@" && self.c.peek(1).text != "interface" {
                self.annotation();
                if self.c.before().at >= start {
                    start = self.c.peek(0).at;
                }
            } else if JAVA_MODIFIERS.contains(&t.text) || t.text == "sealed" && self.c.peek(1).is_name() {
                constant |= t.text == "final" && self.c.before().text == "static" || t.text == "static" && self.c.before().text == "final";
                self.c.i += 1;
            } else if t.text == "non" && self.c.peek(1).text == "-" {
                self.c.i += 3;
            } else {
                break;
            }
        }
        if self.c.is("{") {
            return self.c.skip_group();
        }
        let (a, b) = (self.c.peek(0), self.c.peek(1));
        let kind = match a.text {
            "class" => "class",
            "interface" => "interface",
            "enum" => "enum",
            "@" => "interface",
            "record" if b.is_name() && matches!(self.c.peek(2).text, "(" | "<") => "record",
            // `module a.b { … }`
            "module" | "open" if owner.name.is_empty() && b.is_name() => {
                while !self.c.at_end() && !self.c.is("{") {
                    self.c.i += 1;
                }
                return self.c.skip_group();
            }
            _ => return self.java_function(owner, first, start, constant),
        };
        self.c.i += 1 + usize::from(a.text == "@");
        self.java_type(owner, first, start, kind);
    }

    fn java_type(&mut self, owner: &Owner<'_>, first: Tok<'a>, start: usize, kind: &'static str) {
        if !self.c.peek(0).is_name() {
            self.c.partial = true;
            return;
        }
        let name = self.c.next();
        while !self.c.at_end() && !matches!(self.c.peek(0).text, "{" | ";" | "}") {
            if self.c.is("<") { self.angles() } else { self.c.skip() }
        }
        let sig = self.c.text_from(start);
        let k = self.add(owner.name, name, kind, first, sig);
        if !self.c.is("{") {
            self.c.partial = true;
            return;
        }
        let full = self.syms.get(k).map(|s| s.name.clone()).unwrap_or_default();
        let own = Owner { name: &full, short: name.text, interface: kind == "interface" };
        if kind == "enum" {
            self.c.i += 1;
            self.constants(&own);
            self.c.i -= 1;
        }
        self.body(&own);
        self.end_at_present(k);
    }

    /// `A(1), B { … }, C;` at the start of the body of an enum.
    fn constants(&mut self, owner: &Owner<'_>) {
        while !self.c.at_end() {
            let first = self.c.peek(0);
            while self.c.is("@") {
                self.annotation();
            }
            let next = self.c.peek(1).text;
            let ends = matches!(next, "," | "(" | "{" | ";" | "}") || self.kotlin && self.c.peek(1).line > self.c.peek(0).line;
            if !self.c.peek(0).is_name() || !ends {
                break;
            }
            let name = self.c.next();
            while matches!(self.c.peek(0).text, "(" | "{") {
                self.c.skip_group();
            }
            let sig = sl(self.c.code, name.at, self.c.before().end()).split('{').next().unwrap_or("");
            self.add(owner.name, name, "const", first, sig);
            if !self.c.eat(",") {
                break;
            }
        }
        self.c.eat(";");
    }

    /// A method, constructor or field, from its type on.
    fn java_function(&mut self, owner: &Owner<'_>, first: Tok<'a>, start: usize, constant: bool) {
        if self.c.is("<") {
            self.angles();
        }
        let from = self.c.i;
        loop {
            match self.c.peek(0).text {
                "(" if self.c.before().is_name() && self.c.i > from => break,
                // the short constructor of a record: `Point { … }`
                "{" if self.c.i == from + 1 && self.c.before().text == owner.short => break,
                "=" | ";" => {
                    let name = self.c.before();
                    let simple = self.c.i > from + 1 && name.is_name();
                    let sig = self.c.text_from(start);
                    while !self.c.at_end() && !matches!(self.c.peek(0).text, ";" | "}") {
                        self.c.skip();
                    }
                    if simple && constant {
                        self.add(owner.name, name, "const", first, sig);
                    }
                    return;
                }
                "}" | "" => {
                    self.c.partial = true;
                    return;
                }
                "<" => self.angles(),
                "@" => self.annotation(),
                "{" => {
                    self.c.partial = true;
                    return self.c.skip_group();
                }
                _ => self.c.i += 1,
            }
        }
        let name = self.c.before();
        let ctor = self.c.i == from + 1;
        if self.c.is("(") {
            self.c.skip_group();
        }
        while !self.c.at_end() && !matches!(self.c.peek(0).text, "{" | ";" | "}") {
            self.c.skip();
        }
        let sig = self.c.text_from(start);
        let body = self.c.is("{");
        if body {
            self.c.skip_group();
        } else {
            self.c.eat(";");
        }
        let kind = if ctor { "ctor" } else if !body { "decl" } else if owner.name.is_empty() { "func" } else { "method" };
        self.add(owner.name, name, kind, first, sig);
    }

    // ------------------------------------------------------------ Kotlin

    /// Does the statement end in front of the present token?
    fn ends(&self) -> bool {
        let (before, now) = (self.c.before(), self.c.peek(0));
        if self.c.at_end() || matches!(now.text, ";" | "}" | ")" | "]") {
            return true;
        }
        if now.line <= before.line {
            return false;
        }
        let next = self.c.peek(1).text;
        let goes_on = match now.text {
            "," | "." | ":" | "*" | "%" | ">" | "<" | "=" | "{" | "[" | "|" | "&" | "/" => true,
            "?" => matches!(next, "." | ":"),
            "!" => next == "=",
            "-" => next == ">",
            "else" | "as" | "by" | "where" => true,
            _ => false,
        };
        let open = matches!(
            before.text,
            "," | "." | ":" | "=" | "+" | "-" | "*" | "/" | "%" | "&" | "|" | "<" | "(" | "[" | "else" | "by" | "in" | "is" | "as" | "where" | "return" | "throw" | "to"
        ) || before.text == ">" && self.c.back(2).text == "-";
        !(goes_on || open)
    }

    /// Go to the end of the statement; the bodies of `if (…)` and `for (…)` may stand on the next line.
    fn seek_end(&mut self) {
        let mut head = false;
        while head || !self.ends() {
            if self.c.at_end() || matches!(self.c.peek(0).text, "}" | ")" | "]") {
                return;
            }
            let control = matches!(self.c.peek(0).text, "if" | "for" | "while") && self.c.peek(1).text == "(";
            self.c.i += usize::from(control);
            self.c.skip();
            head = control;
        }
    }

    fn kotlin_member(&mut self, owner: &Owner<'_>) {
        if self.c.eat(";") {
            return;
        }
        let first = self.c.peek(0);
        if owner.name.is_empty() && matches!(first.text, "package" | "import") && self.c.peek(1).is_name() {
            return self.head_line();
        }
        let mut start = first.at;
        let (mut constant, mut kind, mut companion) = (false, "class", false);
        loop {
            let t = self.c.peek(0);
            if t.text == "@" {
                self.annotation();
                // `@file:JvmName("Orders")` stands in front of the package
                if owner.name.is_empty() && matches!(self.c.peek(0).text, "package" | "import") && self.c.peek(1).is_name() {
                    return self.head_line();
                }
                start = self.c.peek(0).at;
                continue;
            }
            // `context(Log)` in front of a function
            if t.text == "context" && self.c.peek(1).text == "(" {
                self.c.i += 1;
                self.c.skip_group();
                continue;
            }
            // a modifier is followed by another word: `data = 1` is a name
            if !KOTLIN_MODIFIERS.contains(&t.text) || !(self.c.peek(1).is_name() || self.c.peek(1).text == "@") {
                break;
            }
            match t.text {
                "const" => constant = true,
                "enum" => kind = "enum",
                "companion" => companion = true,
                _ => {}
            }
            self.c.i += 1;
        }
        let word = self.c.peek(0);
        match word.text {
            "class" | "interface" | "object" => {
                if word.text == "interface" {
                    kind = "interface";
                }
                self.c.i += 1;
                self.kotlin_type(owner, first, start, kind, companion);
            }
            "fun" if self.c.peek(1).text == "interface" => {
                self.c.i += 2;
                self.kotlin_type(owner, first, start, "interface", false);
            }
            "fun" => {
                self.c.i += 1;
                self.kotlin_function(owner, first, start);
            }
            "val" | "var" => {
                self.c.i += 1;
                self.property(owner, first, start, constant, word.text);
            }
            "typealias" => {
                self.c.i += 1;
                let name = self.c.next();
                self.seek_end();
                self.add(owner.name, name, "type", first, self.c.text_from(start));
            }
            "init" if self.c.peek(1).text == "{" => {
                self.c.i += 1;
                self.c.skip_group();
            }
            "constructor" if !owner.name.is_empty() && self.c.peek(1).text == "(" => {
                self.c.i += 1;
                self.c.skip_group();
                while !self.ends() && !self.c.is("{") {
                    self.c.skip();
                }
                let sig = self.c.text_from(start);
                if self.c.is("{") {
                    self.c.skip_group();
                }
                self.add_named(owner.name, owner.short, "ctor", (word.line, first.line), sig);
            }
            // a statement of a script, or something that is not understood
            _ => self.c.skip(),
        }
    }

    /// `internal constructor(…)` or `@Inject constructor(…)` on the line after the name of the class.
    fn constructor_follows(&mut self) -> bool {
        let here = self.c.i;
        while self.c.is("@") || KOTLIN_MODIFIERS.contains(&self.c.peek(0).text) {
            if self.c.is("@") { self.annotation() } else { self.c.i += 1 }
        }
        let found = self.c.is("constructor");
        self.c.i = here;
        found
    }

    fn kotlin_type(&mut self, owner: &Owner<'_>, first: Tok<'a>, start: usize, kind: &'static str, companion: bool) {
        let named = self.c.peek(0).is_name() && !(companion && self.c.peek(0).line > self.c.before().line);
        // `companion object { … }`: its members are used through the class
        let name = if named {
            Some(self.c.next())
        } else if companion {
            None
        } else {
            self.c.partial = true;
            return;
        };
        while !self.c.is("{") && (!self.ends() || self.c.is("(") && self.c.i > 0 && name.is_some_and(|n| n.at == self.c.before().at) || self.constructor_follows()) {
            if self.c.is("<") { self.angles() } else { self.c.skip() }
        }
        let sig = without_parameters(self.c.text_from(start));
        let Some(name) = name else {
            if self.c.is("{") {
                self.body(owner);
            }
            return;
        };
        let k = self.add(owner.name, name, kind, first, &sig);
        if self.c.is("{") {
            let full = self.syms.get(k).map(|s| s.name.clone()).unwrap_or_default();
            let own = Owner { name: &full, short: name.text, interface: kind == "interface" };
            if kind == "enum" {
                self.c.i += 1;
                self.constants(&own);
                self.c.i -= 1;
            }
            self.body(&own);
            self.end_at_present(k);
        }
    }

    /// `<T> Receiver<T>.name(…): Type`, then a body, a value or nothing.
    fn kotlin_function(&mut self, owner: &Owner<'_>, first: Tok<'a>, start: usize) {
        if self.c.is("<") {
            self.angles();
        }
        let (mut receiver, mut last) = ("", "");
        loop {
            match self.c.peek(0).text {
                "(" if self.c.before().is_name() && !matches!(self.c.before().text, "fun" | "suspend") => break,
                "(" => self.c.skip_group(),
                "<" => self.angles(),
                "." => {
                    receiver = last;
                    self.c.i += 1;
                }
                "?" => self.c.i += 1,
                "@" => self.annotation(),
                _ if self.c.peek(0).is_name() => last = self.c.next().text,
                _ => {
                    self.c.partial = true;
                    return;
                }
            }
        }
        let name = self.c.before();
        self.c.skip_group();
        while !self.ends() && !matches!(self.c.peek(0).text, "{" | "=") {
            if self.c.is("<") { self.angles() } else { self.c.skip() }
        }
        let sig = self.c.text_from(start);
        let body = match self.c.peek(0).text {
            "{" => {
                self.c.skip_group();
                true
            }
            "=" => {
                self.c.i += 1;
                self.seek_end();
                true
            }
            _ => false,
        };
        // a function added to a type is used like one of its methods
        let home = if owner.name.is_empty() { receiver } else { owner.name };
        let kind = if !body { "decl" } else if home.is_empty() { "func" } else { "method" };
        self.add(home, name, kind, first, sig);
    }

    fn property(&mut self, owner: &Owner<'_>, first: Tok<'a>, start: usize, constant: bool, word: &str) {
        if self.c.is("<") {
            self.angles();
        }
        let mut name = None;
        while !self.ends() && !matches!(self.c.peek(0).text, ":" | "=" | "by" | "{") {
            let t = self.c.peek(0);
            if t.is_name() {
                name = Some(t);
            }
            if t.text == "<" { self.angles() } else { self.c.skip() }
        }
        let mut computed = self.c.is("by");
        while !self.ends() && !matches!(self.c.peek(0).text, "=" | "by") {
            if self.c.is("<") { self.angles() } else { self.c.skip() }
        }
        computed |= self.c.is("by");
        let sig = self.c.text_from(start);
        self.seek_end();
        // `get() = …`, `private set`
        loop {
            let here = self.c.i;
            while self.c.is("@") || KOTLIN_MODIFIERS.contains(&self.c.peek(0).text) {
                if self.c.is("@") { self.annotation() } else { self.c.i += 1 }
            }
            let accessor = matches!(self.c.peek(0).text, "get" | "set");
            if !accessor || !(self.c.peek(1).text == "(" || self.c.peek(1).line > self.c.peek(0).line) {
                self.c.i = here;
                break;
            }
            self.c.i += 1;
            if self.c.is("(") {
                computed = true;
                self.c.skip_group();
                self.seek_end();
            }
        }
        let Some(name) = name else { return };
        let kind = match (constant, computed, owner.name.is_empty(), word) {
            (true, ..) => "const",
            (_, true, ..) => "property",
            (_, _, true, "val") => "const",
            (_, _, true, _) => "var",
            _ => return,
        };
        self.add(owner.name, name, kind, first, sig);
    }
}
